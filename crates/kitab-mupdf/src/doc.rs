// SPDX-License-Identifier: AGPL-3.0-or-later

//! Document work that runs on a worker thread: open, render, links, text.
//! Nothing here may run on the UI thread (AGENTS.md rule 2), and nothing here
//! trusts the file (rule 8): every MuPDF error becomes a value.

use std::collections::HashSet;
use std::io::Read;
use std::path::Path;

use kitab_core::{
    Bitmap, BookLayout, DocInfo, Format, Link, LinkTarget, OpenError, OutlineItem, RectPt,
    RenderRequest, SizePt,
};
use mupdf::pdf::{PdfDocument, PdfObject};
use mupdf::{
    Colorspace, DestinationKind, Device, Document, IRect, Matrix, MetadataName, Pixmap, Quad, Rect,
    TextPageFlags,
};
use unicode_normalization::UnicodeNormalization;

use crate::ffi;
use crate::find::{PageText, SourceChar};

/// More pages than this is treated as a hostile file, not a book.
pub const MAX_PAGES: u32 = 500_000;
/// Longest side of one rendered bitmap, in device pixels.
pub const MAX_SIDE_PX: u32 = 32_768;
/// Most pixels in one rendered bitmap: 64 Mpx, 256 MB of BGRA. Ask for tiles beyond that.
pub const MAX_PIXELS: u64 = 64 * 1024 * 1024;
/// Outline entries kept, and how deep the tree may go.
const MAX_OUTLINE_ITEMS: usize = 100_000;
const MAX_OUTLINE_DEPTH: usize = 64;
/// Size used for a page whose own box cannot be read: US Letter.
const FALLBACK_SIZE: SizePt = SizePt { w: 612.0, h: 792.0 };

/// MuPDF's user style sheet lives in the style context every worker shares,
/// and a book takes it when it is opened and first laid out (a later layout
/// keeps the styles it was parsed with). Set it and open under this lock.
static STYLE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The layout books open with until the reader knows its window
/// ([`BookLayout::DEFAULT`]; the fixture oracle counts pages at it).
pub const REFLOW_W: f32 = BookLayout::DEFAULT.width;
pub const REFLOW_H: f32 = BookLayout::DEFAULT.height;
pub const REFLOW_EM: f32 = BookLayout::DEFAULT.em;

/// A PDF keeps its PDF handle (passwords, permissions, repair state); every
/// other format is a plain MuPDF document.
pub(crate) enum Handle {
    Pdf(PdfDocument),
    Other(Document),
}

impl std::ops::Deref for Handle {
    type Target = Document;
    fn deref(&self) -> &Document {
        match self {
            Handle::Pdf(p) => p,
            Handle::Other(d) => d,
        }
    }
}

/// An open document, owned by one worker thread.
pub(crate) struct OpenDoc {
    pub pdf: Handle,
    pub page_count: u32,
    pub format: Format,
    /// Laid out by Kitab (a book), not paged by the file.
    pub reflowable: bool,
    /// A book's page colour (the theme's), instead of white.
    pub paper: Option<[u8; 3]>,
    pub right_to_left: bool,
    /// A comic in RAR or 7z, or a DjVu file, that Kitab reads itself (its
    /// pages draw through MuPDF; a DjVu text layer is read from here).
    pub source: Option<std::sync::Arc<crate::source::Source>>,
}

fn failed(e: impl std::fmt::Display) -> OpenError {
    OpenError::Failed(e.to_string())
}

/// Whether the file starts like a PDF (`%PDF-` in its first KiB, as readers accept).
fn sniff_pdf(path: &Path) -> bool {
    let mut head = [0u8; 1024];
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    let n = f.read(&mut head).unwrap_or(0);
    head[..n].windows(5).any(|w| w == b"%PDF-")
}

/// Open `path` and describe it fully. Runs on a worker.
pub(crate) fn open(
    path: &Path,
    password: Option<&str>,
    layout: BookLayout,
) -> Result<(OpenDoc, DocInfo), OpenError> {
    let doc = open_doc(path, password, layout)?;
    let mut info = describe(&doc.pdf, doc.format, doc.page_count, doc.reflowable);
    info.right_to_left = doc.right_to_left;
    if let Some(crate::source::Source::Djvu(d)) = doc.source.as_deref() {
        info.outline = crate::djvu::outline(d, doc.page_count);
    }
    Ok((doc, info))
}

/// Open a document without describing it (no page sizes, outline or
/// metadata): what a render helper needs, since the reader already has
/// the description from the first open.
pub(crate) fn open_doc(
    path: &Path,
    password: Option<&str>,
    layout: BookLayout,
) -> Result<OpenDoc, OpenError> {
    if !layout.is_valid() {
        return Err(failed("bad book layout"));
    }
    match std::fs::metadata(path) {
        Ok(m) if m.is_file() => {}
        Ok(_) => return Err(OpenError::Unsupported),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(OpenError::NotFound),
        Err(e) => return Err(failed(e)),
    }
    let looks_like_pdf = sniff_pdf(path);
    let by_name = path
        .extension()
        .and_then(|e| e.to_str())
        .and_then(Format::from_extension);
    // Kindle KF8 (.azw3): MuPDF reads only the older MOBI records, which in a
    // KF8-only book is just the cover. Refuse rather than show one page.
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    if ext.eq_ignore_ascii_case("azw3") {
        return Err(OpenError::Unsupported);
    }
    // Kitab reads documents, not image files (Markdown and AsciiDoc have
    // their own reader).
    // Kitab's own print layout of a Markdown document (kitab-md's print
    // module writes it as kitab-print-*.html): laid out like a text file.
    // Other HTML files stay unsupported.
    let printable = ext.eq_ignore_ascii_case("html")
        && path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("kitab-print-"));
    let format = match by_name {
        _ if looks_like_pdf => Format::Pdf,
        _ if printable => Format::Txt,
        Some(Format::Image | Format::Markdown | Format::AsciiDoc | Format::Code) | None => {
            return Err(OpenError::Unsupported);
        }
        Some(f) => f,
    };
    // MuPDF takes UTF-8 paths; on Windows it converts them back to UTF-16.
    let file = path
        .to_str()
        .ok_or_else(|| failed("path is not valid Unicode"))?;
    // What MuPDF doesn't read from an EPUB's package document.
    let meta = (format == Format::Epub)
        .then(|| crate::epub::read(path))
        .flatten();
    // Flowing books take the reader's typography; fixed-layout books, comics,
    // XPS and PDF keep their own. The lock is held through the first layout.
    let flows = matches!(
        format,
        Format::Epub | Format::Mobi | Format::Fb2 | Format::Txt
    ) && !meta.as_ref().is_some_and(|m| m.fixed_layout);
    let _style = if flows {
        let guard = STYLE.lock().unwrap_or_else(|p| p.into_inner());
        mupdf::Context::get()
            .set_user_css(&layout.style.css())
            .map_err(failed)?;
        Some(guard)
    } else {
        None
    };
    // Comics in RAR and 7z (whatever the extension says), ZIP comics with
    // WebP pages (MuPDF's reader skips those, GitHub #18) and DjVu draw
    // through Kitab's own page source; other ZIP and TAR comics stay with MuPDF's.
    let own_source = match format {
        Format::Djvu => Some(true),
        Format::Cbz | Format::Cbr | Format::Cb7 => match crate::comic::sniff_file(path) {
            crate::comic::Kind::Rar | crate::comic::Kind::SevenZ => Some(false),
            crate::comic::Kind::Mupdf if crate::comic::zip_file_needs_kitab(path) => Some(false),
            crate::comic::Kind::Mupdf => None,
            crate::comic::Kind::Unknown => return Err(OpenError::Unsupported),
        },
        _ => None,
    };
    let mut source = None;
    let mut doc = match own_source {
        Some(djvu) => match crate::source::open(path, djvu) {
            Ok((doc, s)) => {
                source = Some(s);
                doc
            }
            Err(e) => return Err(failed(e)),
        },
        None => match Document::open(file) {
            Ok(doc) => doc,
            Err(_) if format != Format::Pdf => return Err(OpenError::Unsupported),
            Err(e) => return Err(failed(e)),
        },
    };

    let mut reflowable = false;
    let mut right_to_left = false;
    let handle = if doc.is_pdf() {
        let mut pdf = PdfDocument::try_from(doc).map_err(|_| OpenError::Unsupported)?;
        if pdf.needs_password().map_err(failed)? {
            let Some(password) = password else {
                return Err(OpenError::NeedsPassword);
            };
            if !authenticate(&mut pdf, password) {
                return Err(OpenError::WrongPassword);
            }
        }
        Handle::Pdf(pdf)
    } else {
        right_to_left = meta.as_ref().is_some_and(|m| m.right_to_left);
        match meta.filter(|m| m.fixed_layout) {
            // Fixed layout: pages at the book's own viewport, like a PDF.
            Some(m) => fit_fixed_layout(&mut doc, &m, layout.em).map_err(failed)?,
            // Books flow onto pages; comics and XPS have their own.
            None if doc.is_reflowable().unwrap_or(false) => {
                doc.layout(layout.width, layout.height, layout.em)
                    .map_err(failed)?;
                reflowable = true;
            }
            None => {}
        }
        Handle::Other(doc)
    };

    let count = handle.page_count().map_err(failed)?;
    let page_count = u32::try_from(count).map_err(|_| failed("negative page count"))?;
    if page_count > MAX_PAGES {
        return Err(failed(format!("{page_count} pages is over the limit")));
    }
    if page_count == 0 {
        return Err(failed("the document has no pages"));
    }
    let format = if matches!(handle, Handle::Pdf(_)) {
        Format::Pdf
    } else {
        format
    };
    Ok(OpenDoc {
        pdf: handle,
        page_count,
        format,
        reflowable,
        right_to_left,
        paper: if flows { layout.style.paper } else { None },
        source,
    })
}

/// Try the password as typed, then its NFC and NFKC forms. MuPDF applies
/// SASLprep itself for AES-256; the extra forms help older handlers when the
/// text was pasted in a different normalisation.
fn authenticate(pdf: &mut PdfDocument, password: &str) -> bool {
    let mut tried = Vec::with_capacity(3);
    for candidate in [
        password.to_string(),
        password.nfc().collect::<String>(),
        password.nfkc().collect::<String>(),
    ] {
        if tried.contains(&candidate) {
            continue;
        }
        if pdf.authenticate(&candidate).unwrap_or(false) {
            return true;
        }
        tried.push(candidate);
    }
    false
}

fn non_empty(s: Result<String, mupdf::Error>) -> Option<String> {
    let s = s.ok()?;
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_string())
}

/// Whether the owner lets the form be filled in (an owner password
/// unlock allows everything). Allowed when it can't be told.
pub(crate) fn can_fill_forms(pdf: &PdfDocument) -> bool {
    ffi::permissions(pdf).is_none_or(|p| p.fill_forms)
}

/// Call it straight after the page count was taken at the document's current
/// layout (`book_outline` reads MuPDF's per-chapter counts).
fn describe(handle: &Handle, format: Format, page_count: u32, reflowable: bool) -> DocInfo {
    let page_sizes = match handle {
        // A PDF's sizes come from its page tree; loading every page (with its
        // annotations and resources) only to measure it made opening a long
        // PDF slow and left every page's objects parsed in memory.
        Handle::Pdf(pdf) => (0..page_count)
            .map(|i| pdf_page_size(pdf, i).unwrap_or_else(|| page_size(handle, i)))
            .collect(),
        // Every page of a book MuPDF lays out (EPUB, fixed layout too, FB2,
        // MOBI, TXT) is the size it was laid out at. Measuring each one cost
        // far more than it says: MuPDF finds an EPUB's page n by counting the
        // pages of every chapter before it, walking its chapter list from the
        // start for each, so a 7,500-chapter EPUB took hours to open.
        Handle::Other(doc) if doc.is_reflowable().unwrap_or(false) => {
            vec![page_size(doc, 0); page_count as usize]
        }
        Handle::Other(doc) => (0..page_count).map(|i| page_size(doc, i)).collect(),
    };
    let (outline, permissions, encryption, repaired) = match handle {
        Handle::Pdf(pdf) => (
            load_outline(pdf, page_count),
            ffi::permissions(pdf).unwrap_or_default(),
            non_empty(pdf.metadata(MetadataName::Encryption)).filter(|e| e != "None"),
            ffi::was_repaired(pdf).unwrap_or(false),
        ),
        Handle::Other(doc) => {
            let items = book_outline(doc);
            let mut budget = MAX_OUTLINE_ITEMS;
            (
                convert_outline(items, &[], page_count, 0, &mut budget),
                Default::default(),
                None,
                false,
            )
        }
    };
    DocInfo {
        format,
        // Legacy-font (Bijoy) titles read as gibberish, and "untitled" or
        // "anonymous" say nothing: drop them.
        title: non_empty(handle.metadata(MetadataName::Title))
            .filter(|t| kitab_core::meaningful(t).is_some()),
        author: non_empty(handle.metadata(MetadataName::Author))
            .filter(|a| kitab_core::meaningful(a).is_some()),
        page_count,
        page_sizes,
        outline,
        permissions,
        encryption,
        repaired,
        reflowable,
        right_to_left: false,
        page_labels: match handle {
            Handle::Pdf(pdf) => crate::page_labels::page_labels(pdf, page_count),
            Handle::Other(_) => None,
        },
    }
}

/// Lay a fixed-layout EPUB out at its viewport. MuPDF adds its own page
/// margins, so a viewport-sized page spills onto a second one: grow the page
/// until each spine document fits on one (at most half again as tall).
fn fit_fixed_layout(
    doc: &mut Document,
    meta: &crate::epub::EpubMeta,
    em: f32,
) -> Result<(), mupdf::Error> {
    let (w, h) = meta.viewport.unwrap_or((600.0, 800.0));
    let target = i32::try_from(meta.spine_items.max(1)).unwrap_or(i32::MAX);
    for step in 0..=10 {
        let grow = 1.0 + 0.05 * step as f32;
        doc.layout(w + 40.0, h * grow + 40.0, em)?;
        if doc.page_count()? <= target {
            break;
        }
    }
    Ok(())
}

/// Lay a book out again and describe it anew. Runs on the document's worker.
pub(crate) fn relayout(doc: &mut OpenDoc, layout: BookLayout) -> Result<DocInfo, String> {
    if !doc.reflowable || !layout.is_valid() {
        return Err("only a book can be laid out again, at a valid layout".into());
    }
    let Handle::Other(d) = &mut doc.pdf else {
        return Err("only a book can be laid out again".into());
    };
    d.layout(layout.width, layout.height, layout.em)
        .map_err(|e| e.to_string())?;
    let count = doc.pdf.page_count().map_err(|e| e.to_string())?;
    let page_count = u32::try_from(count).map_err(|e| e.to_string())?;
    if page_count == 0 || page_count > MAX_PAGES {
        return Err(format!("{page_count} pages after layout"));
    }
    doc.page_count = page_count;
    let mut info = describe(&doc.pdf, doc.format, page_count, true);
    info.right_to_left = doc.right_to_left;
    Ok(info)
}

/// A PDF page's size read from the page tree, as MuPDF's page bounds work
/// it out (`pdf_page_obj_transform_box`) without loading the page: the
/// MediaBox (US Letter when missing), cut to the CropBox, times UserUnit,
/// turned by /Rotate. `None` when the page tree can't say; the caller then
/// loads the page.
pub(crate) fn pdf_page_size(pdf: &PdfDocument, index: u32) -> Option<SizePt> {
    let page = pdf.find_page(i32::try_from(index).ok()?).ok()?;
    let rect = |key: &str| -> Option<[f32; 4]> {
        let a = page.get_dict_inheritable(key).ok()??;
        if !a.is_array().ok()? || a.len().ok()? < 4 {
            return None;
        }
        let mut v = [0.0f32; 4];
        for (k, slot) in v.iter_mut().enumerate() {
            *slot = a.get_array(k as i32).ok()??.as_float().ok()?;
        }
        if !v.iter().all(|x| x.is_finite()) {
            return None;
        }
        Some([
            v[0].min(v[2]),
            v[1].min(v[3]),
            v[0].max(v[2]),
            v[1].max(v[3]),
        ])
    };
    let mut media = rect("MediaBox").unwrap_or([0.0, 0.0, 612.0, 792.0]);
    if media[2] - media[0] < 1.0 || media[3] - media[1] < 1.0 {
        // MuPDF falls back to the unit square, then to Letter at load:
        // leave such pages to the slow path, which agrees with it.
        return None;
    }
    if let Some(crop) = rect("CropBox") {
        let cut = [
            media[0].max(crop[0]),
            media[1].max(crop[1]),
            media[2].min(crop[2]),
            media[3].min(crop[3]),
        ];
        if cut[2] > cut[0] && cut[3] > cut[1] {
            media = cut;
        } else {
            return None;
        }
    }
    let unit = page
        .get_dict("UserUnit")
        .ok()
        .flatten()
        .and_then(|u| u.as_float().ok())
        .filter(|u| u.is_finite() && *u > 0.0)
        .unwrap_or(1.0);
    let rotate = page
        .get_dict_inheritable("Rotate")
        .ok()
        .flatten()
        .and_then(|r| r.as_int().ok())
        .unwrap_or(0);
    // MuPDF rounds /Rotate to the nearest quarter turn.
    let quarter = ((rotate.rem_euclid(360) + 45) / 90) % 4;
    let (w, h) = ((media[2] - media[0]) * unit, (media[3] - media[1]) * unit);
    let (w, h) = if quarter % 2 == 1 { (h, w) } else { (w, h) };
    (w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0).then_some(SizePt { w, h })
}

/// A page's own size with its /Rotate applied (MuPDF's page bounds).
fn page_size(doc: &Document, index: u32) -> SizePt {
    let bounds = i32::try_from(index)
        .ok()
        .and_then(|i| doc.load_page(i).ok())
        .and_then(|p| p.bounds().ok());
    match bounds {
        Some(r) => {
            let (w, h) = (r.x1 - r.x0, r.y1 - r.y0);
            if w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 {
                SizePt { w, h }
            } else {
                FALLBACK_SIZE
            }
        }
        None => FALLBACK_SIZE,
    }
}

/// Open state of one outline node, read from the PDF's /Count, in the same
/// order MuPDF walks /First and /Next.
struct OpenNode {
    open: bool,
    children: Vec<OpenNode>,
}

fn outline_open_flags(pdf: &PdfDocument) -> Vec<OpenNode> {
    let first = pdf
        .catalog()
        .ok()
        .and_then(|c| c.get_dict("Outlines").ok().flatten())
        .and_then(|o| o.get_dict("First").ok().flatten());
    let mut seen = HashSet::new();
    let mut budget = MAX_OUTLINE_ITEMS;
    match first {
        Some(first) => walk_open_flags(first, 0, &mut seen, &mut budget),
        None => Vec::new(),
    }
}

fn walk_open_flags(
    first: PdfObject,
    depth: usize,
    seen: &mut HashSet<i32>,
    budget: &mut usize,
) -> Vec<OpenNode> {
    let mut out = Vec::new();
    let mut node = Some(first);
    while let Some(obj) = node.take() {
        if *budget == 0 || !obj.is_dict().unwrap_or(false) {
            break;
        }
        let num = obj.as_indirect().unwrap_or(0);
        if num > 0 && !seen.insert(num) {
            break; // a cycle
        }
        *budget -= 1;
        let count = obj
            .get_dict("Count")
            .ok()
            .flatten()
            .and_then(|c| c.as_int().ok())
            .unwrap_or(0);
        let children = match obj.get_dict("First").ok().flatten() {
            Some(child) if depth < MAX_OUTLINE_DEPTH => {
                walk_open_flags(child, depth + 1, seen, budget)
            }
            _ => Vec::new(),
        };
        out.push(OpenNode {
            open: count > 0,
            children,
        });
        node = obj.get_dict("Next").ok().flatten();
    }
    out
}

fn load_outline(pdf: &PdfDocument, page_count: u32) -> Vec<OutlineItem> {
    // A damaged outline is not a reason to refuse the document.
    let items = pdf.outlines().unwrap_or_default();
    let flags = outline_open_flags(pdf);
    let mut budget = MAX_OUTLINE_ITEMS;
    convert_outline(items, &flags, page_count, 0, &mut budget)
}

/// The outline of a document that isn't a PDF, each entry's page worked out
/// from a table of where each chapter starts. Call it straight after the page
/// count, as `ffi::chapter_pages` asks. The `mupdf` crate's own walk, which
/// asks MuPDF for every entry's page (a walk over all the chapters before it,
/// each found from the start of MuPDF's chapter list), is kept for when the
/// pointers can't be read.
fn book_outline(doc: &Document) -> Vec<mupdf::Outline> {
    let starts: Option<Vec<u32>> = ffi::chapter_pages(doc).map(|pages| {
        pages
            .iter()
            .scan(0u32, |next, &n| {
                let start = *next;
                *next = next.saturating_add(n);
                Some(start)
            })
            .collect()
    });
    starts
        .and_then(|starts| {
            let page_of = |chapter: u32, page: u32| starts.get(chapter as usize)?.checked_add(page);
            ffi::outline(doc, &page_of, MAX_OUTLINE_ITEMS, MAX_OUTLINE_DEPTH)
        })
        .unwrap_or_else(|| doc.outlines().unwrap_or_default())
}

fn convert_outline(
    items: Vec<mupdf::Outline>,
    flags: &[OpenNode],
    page_count: u32,
    depth: usize,
    budget: &mut usize,
) -> Vec<OutlineItem> {
    let mut out = Vec::with_capacity(items.len().min(*budget));
    for (i, item) in items.into_iter().enumerate() {
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        let flag = flags.get(i);
        let dest = item.dest.filter(|d| d.loc.page_number < page_count);
        let page = dest.as_ref().map(|d| d.loc.page_number);
        let y = dest.and_then(|d| dest_y(d.kind));
        let uri = match page {
            Some(_) => None,
            None => item.uri.filter(|u| !u.is_empty() && !u.starts_with('#')),
        };
        let children = if depth < MAX_OUTLINE_DEPTH {
            let child_flags = flag.map(|f| f.children.as_slice()).unwrap_or(&[]);
            convert_outline(item.down, child_flags, page_count, depth + 1, budget)
        } else {
            Vec::new()
        };
        out.push(OutlineItem {
            title: item.title,
            page,
            y,
            uri,
            open: flag.is_some_and(|f| f.open),
            children,
        });
    }
    out
}

fn page_index(doc: &OpenDoc, page: u32) -> Result<i32, String> {
    if page >= doc.page_count {
        return Err(format!("page {page} is out of range"));
    }
    i32::try_from(page).map_err(|e| e.to_string())
}

/// Render one page, or one tile of it, to BGRA on white paper. Runs on a worker.
/// `cookie`: lets another thread stop the page part-way (`abort.rs`).
pub(crate) fn render(
    doc: &OpenDoc,
    req: &RenderRequest,
    cookie: Option<&mupdf::Cookie>,
) -> Result<Bitmap, String> {
    if !(req.scale.is_finite() && req.scale > 0.0) {
        return Err(format!("bad scale {}", req.scale));
    }
    if !req.rotation.is_multiple_of(90) {
        return Err(format!("rotation {} is not a multiple of 90", req.rotation));
    }
    let page = doc
        .pdf
        .load_page(page_index(doc, req.page)?)
        .map_err(|e| e.to_string())?;
    let bounds = page.bounds().map_err(|e| e.to_string())?;

    let mut ctm = Matrix::new_scale(req.scale, req.scale);
    ctm.concat(Matrix::new_rotate(f32::from(req.rotation % 360)));
    let placed = bounds.transform(&ctm);
    ctm.concat(Matrix::new_translate(-placed.x0, -placed.y0));
    let full = Rect::new(0.0, 0.0, placed.x1 - placed.x0, placed.y1 - placed.y0).round();

    let area = match req.tile {
        None => full,
        Some(t) => {
            let x0 = i32::try_from(t.x).map_err(|e| e.to_string())?;
            let y0 = i32::try_from(t.y).map_err(|e| e.to_string())?;
            let x1 = x0.saturating_add(i32::try_from(t.w).map_err(|e| e.to_string())?);
            let y1 = y0.saturating_add(i32::try_from(t.h).map_err(|e| e.to_string())?);
            IRect::new(x0, y0, x1, y1).intersect(&full)
        }
    };
    let (w, h) = (area.width(), area.height());
    if w <= 0 || h <= 0 {
        return Err("the requested area is empty".to_string());
    }
    let (wu, hu) = (w.unsigned_abs(), h.unsigned_abs());
    if wu > MAX_SIDE_PX || hu > MAX_SIDE_PX || u64::from(wu) * u64::from(hu) > MAX_PIXELS {
        return Err(format!(
            "{wu} x {hu} px is over the bitmap limit; render tiles"
        ));
    }

    // Draw straight onto white paper: no alpha, so no compositing afterwards,
    // and blend modes and soft masks behave as they would on a printed page.
    let mut pixmap = Pixmap::new(&Colorspace::device_rgb(), area.x0, area.y0, w, h, false)
        .map_err(|e| e.to_string())?;
    match doc.paper.filter(|_| doc.reflowable) {
        Some(rgb) => {
            for px in pixmap.samples_mut().as_chunks_mut::<3>().0 {
                px.copy_from_slice(&rgb);
            }
        }
        None => pixmap.clear_with(255).map_err(|e| e.to_string())?,
    }
    {
        let device = Device::from_pixmap(&pixmap).map_err(|e| e.to_string())?;
        match cookie {
            Some(c) => page.run_with_cookie(&device, &ctm, c),
            None => page.run(&device, &ctm),
        }
        .map_err(|e| e.to_string())?;
        // Dropping the device closes it and flushes pending drawing.
    }
    to_bgra(&pixmap)
}

/// Convert an RGB pixmap (n = 3, no alpha) to opaque BGRA, top-down.
fn to_bgra(pixmap: &Pixmap) -> Result<Bitmap, String> {
    let (w, h, n) = (pixmap.width(), pixmap.height(), usize::from(pixmap.n()));
    if n != 3 || pixmap.alpha() {
        return Err(format!("expected an RGB pixmap, got {n} channels"));
    }
    let stride = usize::try_from(pixmap.stride()).map_err(|e| e.to_string())?;
    let row_bytes = w as usize * 3;
    let samples = pixmap.samples();
    let mut bgra = Vec::with_capacity(w as usize * h as usize * 4);
    for row in 0..h as usize {
        let line = samples
            .get(row * stride..row * stride + row_bytes)
            .ok_or("pixmap shorter than its size")?;
        for px in line.as_chunks::<3>().0 {
            bgra.extend_from_slice(&[px[2], px[1], px[0], 255]);
        }
    }
    Ok(Bitmap {
        width: w,
        height: h,
        bgra,
    })
}

fn rect_of(r: Rect) -> RectPt {
    RectPt {
        x: r.x0,
        y: r.y0,
        w: r.x1 - r.x0,
        h: r.y1 - r.y0,
    }
}

fn dest_y(kind: DestinationKind) -> Option<f32> {
    match kind {
        DestinationKind::XYZ { top, .. }
        | DestinationKind::FitH { top }
        | DestinationKind::FitBH { top } => top,
        DestinationKind::FitR { top, .. } => Some(top),
        _ => None,
    }
    .filter(|y| y.is_finite())
}

/// Kinds that aren't markup: links, form fields and the popups notes open.
const NOT_MARKUP: [&str; 3] = ["Link", "Widget", "Popup"];
/// The most annotations listed for one document.
const MAX_ANNOTS: usize = 10_000;

/// The annotations in a PDF, page by page (none for other formats). Runs on a worker.
pub(crate) fn annotations(doc: &OpenDoc) -> Result<Vec<kitab_core::FileAnnot>, String> {
    let Handle::Pdf(pdf) = &doc.pdf else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for index in 0..doc.page_count {
        let i = i32::try_from(index).map_err(|e| e.to_string())?;
        // A damaged page doesn't hide the others' annotations.
        let Ok(page) = pdf.load_pdf_page(i) else {
            continue;
        };
        for (n, a) in page.annotations().enumerate() {
            let Ok(kind) = a.r#type() else { continue };
            let kind = format!("{kind:?}");
            if NOT_MARKUP.contains(&kind.as_str()) {
                continue;
            }
            let rect = a.bounds().map(rect_of).unwrap_or_default();
            let text = a
                .contents()
                .ok()
                .flatten()
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty());
            let color = match a.color() {
                Ok(Some(mupdf::color::AnnotationColor::Rgb { red, green, blue })) => {
                    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                    Some(kitab_core::Rgb8 {
                        r: q(red),
                        g: q(green),
                        b: q(blue),
                    })
                }
                _ => None,
            };
            out.push(kitab_core::FileAnnot {
                page: index,
                index: u32::try_from(n).unwrap_or(u32::MAX),
                kind,
                text,
                rect,
                color,
            });
            if out.len() >= MAX_ANNOTS {
                return Ok(out);
            }
        }
    }
    Ok(out)
}

/// The page's links, in page points. Runs on a worker.
pub(crate) fn links(doc: &OpenDoc, page: u32) -> Result<Vec<Link>, String> {
    if let Some(crate::source::Source::Djvu(d)) = doc.source.as_deref() {
        page_index(doc, page)?;
        return Ok(crate::djvu::page_links(d, page as usize, doc.page_count));
    }
    let page = doc
        .pdf
        .load_page(page_index(doc, page)?)
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for link in page.links().map_err(|e| e.to_string())? {
        // A link to another file: MuPDF reads `other.pdf#page=3` as page 3
        // of this document, so its path is looked at first. Only in PDFs:
        // a book's links between its own chapters are relative paths too.
        let file = (doc.format == Format::Pdf && !link.uri.starts_with('#'))
            .then(|| kitab_core::file_link(&link.uri))
            .flatten();
        if let Some((path, page)) = file {
            out.push(Link {
                rect: rect_of(link.bounds),
                target: LinkTarget::File { path, page },
            });
            continue;
        }
        let target = match link.dest {
            Some(d) if d.loc.page_number < doc.page_count => LinkTarget::Page {
                page: d.loc.page_number,
                y: dest_y(d.kind),
            },
            Some(_) => continue,
            None if !link.uri.is_empty() && !link.uri.starts_with('#') => LinkTarget::Uri(link.uri),
            None => continue,
        };
        out.push(Link {
            rect: rect_of(link.bounds),
            target,
        });
    }
    Ok(out)
}

fn quad_rect(q: &Quad) -> RectPt {
    let xs = [q.ul.x, q.ur.x, q.ll.x, q.lr.x];
    let ys = [q.ul.y, q.ur.y, q.ll.y, q.lr.y];
    let x0 = xs.iter().copied().fold(f32::INFINITY, f32::min);
    let x1 = xs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let y0 = ys.iter().copied().fold(f32::INFINITY, f32::min);
    let y1 = ys.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    RectPt {
        x: x0,
        y: y0,
        w: x1 - x0,
        h: y1 - y0,
    }
}

/// The page's text in reading order, with a box per character. Runs on a worker.
pub(crate) fn page_text(doc: &OpenDoc, page: u32) -> Result<PageText, String> {
    if let Some(crate::source::Source::Djvu(d)) = doc.source.as_deref() {
        page_index(doc, page)?;
        return Ok(crate::djvu::page_text(d, page as usize));
    }
    let page = doc
        .pdf
        .load_page(page_index(doc, page)?)
        .map_err(|e| e.to_string())?;
    let stext = page
        .to_text_page(TextPageFlags::empty())
        .map_err(|e| e.to_string())?;
    let mut text = PageText::default();
    for block in stext.blocks() {
        for line in block.lines() {
            let index = text.lines.len();
            let mut line_text = String::new();
            for ch in line.chars() {
                let Some(c) = ch.char() else { continue };
                line_text.push(c);
                text.chars.push(SourceChar {
                    ch: c,
                    rect: quad_rect(&ch.quad()),
                    line: index,
                });
            }
            text.lines.push(line_text);
        }
    }
    Ok(text)
}

/// The resolution a scanned page was scanned at, in dots per inch: the
/// pixels per inch of the picture covering most of the page, when one
/// covers at least half of it. `None` for a page that isn't a scan (or a
/// DjVu page, which keeps no pictures to measure). Runs on a worker.
pub(crate) fn page_scan_dpi(doc: &OpenDoc, page: u32) -> Result<Option<f32>, String> {
    if let Some(crate::source::Source::Djvu(_)) = doc.source.as_deref() {
        return Ok(None);
    }
    let page = doc
        .pdf
        .load_page(page_index(doc, page)?)
        .map_err(|e| e.to_string())?;
    let bounds = page.bounds().map_err(|e| e.to_string())?;
    let page_area = (bounds.width() * bounds.height()).max(1.0);
    let stext = page
        .to_text_page(TextPageFlags::PRESERVE_IMAGES)
        .map_err(|e| e.to_string())?;
    let mut best: Option<(f32, f32)> = None; // (area, dpi)
    for block in stext.blocks() {
        if block.r#type() != mupdf::text_page::TextBlockType::Image {
            continue;
        }
        let Some(image) = block.image() else { continue };
        let b = block.bounds();
        let (bw, bh) = (b.width().abs(), b.height().abs());
        let area = bw * bh;
        if area < page_area * 0.5 || bw < 1.0 || bh < 1.0 {
            continue;
        }
        // A picture may be drawn turned: match its long side to the box's.
        let pixels = image.width().max(image.height()) as f32;
        let dpi = pixels / (bw.max(bh) / 72.0);
        if best.is_none_or(|(a, _)| area > a) {
            best = Some((area, dpi));
        }
    }
    Ok(best
        .map(|(_, dpi)| dpi.round())
        .filter(|d| d.is_finite() && *d >= 1.0))
}

/// A picture covering this much of its page is the page itself (a scan,
/// a comic page): Save page as image has it already.
const WHOLE_PAGE_PICTURE: f32 = 0.85;
/// Smaller pictures than this on a side (in pixels) are rules and dots.
const MIN_PICTURE_PX: u32 = 24;

/// Calls `f` with each picture on `page` worth showing on its own (not
/// tiny, not the whole page) and its box in page points, in order, until
/// `f` returns `Some`. DjVu pages keep no pictures.
fn each_picture<R>(
    doc: &OpenDoc,
    page: u32,
    mut f: impl FnMut(usize, RectPt, &mupdf::Image) -> Option<R>,
) -> Result<Option<R>, String> {
    if let Some(crate::source::Source::Djvu(_)) = doc.source.as_deref() {
        return Ok(None);
    }
    let page = doc
        .pdf
        .load_page(page_index(doc, page)?)
        .map_err(|e| e.to_string())?;
    let bounds = page.bounds().map_err(|e| e.to_string())?;
    let page_area = (bounds.width() * bounds.height()).max(1.0);
    let stext = page
        .to_text_page(TextPageFlags::PRESERVE_IMAGES)
        .map_err(|e| e.to_string())?;
    let mut n = 0;
    for block in stext.blocks() {
        if block.r#type() != mupdf::text_page::TextBlockType::Image {
            continue;
        }
        let Some(image) = block.image() else { continue };
        let r = rect_of(block.bounds());
        let (w, h) = (r.w.abs(), r.h.abs());
        if w * h >= page_area * WHOLE_PAGE_PICTURE
            || image.width() < MIN_PICTURE_PX
            || image.height() < MIN_PICTURE_PX
        {
            continue;
        }
        if let Some(out) = f(n, r, &image) {
            return Ok(Some(out));
        }
        n += 1;
    }
    Ok(None)
}

/// The boxes of the pictures on `page` a right-click can open on their own
/// (GitHub #81), in page points. Runs on a worker.
pub(crate) fn page_pictures(doc: &OpenDoc, page: u32) -> Result<Vec<RectPt>, String> {
    let mut out = Vec::new();
    each_picture(doc, page, |_, r, _| {
        out.push(r);
        None::<()>
    })?;
    Ok(out)
}

/// Picture `index` of [`page_pictures`] as PNG at its own resolution, with
/// its width and height in pixels. Runs on a worker.
pub(crate) fn page_picture(
    doc: &OpenDoc,
    page: u32,
    index: usize,
) -> Result<Option<(Vec<u8>, u32, u32)>, String> {
    each_picture(doc, page, |n, _, image| {
        (n == index).then(|| {
            crate::export::picture_png(image).map(|png| (png, image.width(), image.height()))
        })
    })
    .map(Option::flatten)
}

/// How each character of [`page_text`] is set (its size and font kind), one
/// for one with its characters (Copy as Markdown). Empty for a DjVu page,
/// whose text has no fonts.
pub(crate) fn page_styles(
    doc: &OpenDoc,
    page: u32,
) -> Result<Vec<kitab_core::md_copy::CharStyle>, String> {
    if let Some(crate::source::Source::Djvu(_)) = doc.source.as_deref() {
        return Ok(Vec::new());
    }
    let page = doc
        .pdf
        .load_page(page_index(doc, page)?)
        .map_err(|e| e.to_string())?;
    let stext = page
        .to_text_page(TextPageFlags::empty())
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    // Fonts repeat from character to character: their kind is read once.
    let mut last: Option<(String, (bool, bool, bool))> = None;
    for block in stext.blocks() {
        for line in block.lines() {
            for ch in line.chars() {
                if ch.char().is_none() {
                    continue;
                }
                let kind = match ch.font() {
                    Some(font) => {
                        let name = font.name().to_string();
                        match &last {
                            Some((n, k)) if *n == name => *k,
                            _ => {
                                let k = font_kind(&font, &name);
                                last = Some((name, k));
                                k
                            }
                        }
                    }
                    None => (false, false, false),
                };
                out.push(kitab_core::md_copy::CharStyle {
                    size: ch.size(),
                    bold: kind.0,
                    italic: kind.1,
                    mono: kind.2,
                });
            }
        }
    }
    Ok(out)
}

/// Bold, italic and monospaced, from the font's flags or, when a PDF's
/// font doesn't set them, its name ("ABCDEF+Arial-BoldItalicMT").
fn font_kind(font: &mupdf::Font, name: &str) -> (bool, bool, bool) {
    let n = name.rsplit('+').next().unwrap_or(name).to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
    (
        font.is_bold() || has(&["bold", "black", "heavy", "semibold", "demi"]),
        font.is_italic() || has(&["italic", "oblique"]),
        font.is_monospaced() || has(&["mono", "courier", "consolas", "menlo", "code"]),
    )
}

/// The file's own details beyond title and author, as (label, value), for
/// Document info: subject, keywords, the app that made it and the one that
/// wrote it, when it was made and changed, and the PDF version. Only the
/// ones the file has.
pub(crate) fn details(doc: &OpenDoc) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (label, name) in [
        ("Subject", MetadataName::Subject),
        ("Keywords", MetadataName::Keywords),
        ("Made with", MetadataName::Creator),
        ("Written by", MetadataName::Producer),
        ("Created", MetadataName::CreationDate),
        ("Changed", MetadataName::ModDate),
        ("Format", MetadataName::Format),
    ] {
        let Some(value) = non_empty(doc.pdf.metadata(name)) else {
            continue;
        };
        let value = match label {
            "Created" | "Changed" => pdf_date(&value).unwrap_or(value),
            // "PDF 1.7"; other formats' names are in Document info already.
            "Format" if value.starts_with("PDF") => value,
            "Format" => continue,
            _ => value,
        };
        let label = if label == "Format" { "Version" } else { label };
        out.push((label.to_string(), value));
    }
    out
}

/// A PDF date ("D:20240315093000+01'00'") as "2024-03-15 09:30".
fn pdf_date(s: &str) -> Option<String> {
    let d: String = s
        .trim()
        .trim_start_matches("D:")
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    if d.len() < 8 {
        return None;
    }
    let mut out = format!("{}-{}-{}", &d[0..4], &d[4..6], &d[6..8]);
    if d.len() >= 12 {
        out.push_str(&format!(" {}:{}", &d[8..10], &d[10..12]));
    }
    Some(out)
}

#[cfg(test)]
mod date_tests {
    #[test]
    fn pdf_dates_read_plainly() {
        assert_eq!(
            super::pdf_date("D:20240315093000+01'00'").as_deref(),
            Some("2024-03-15 09:30")
        );
        assert_eq!(super::pdf_date("D:20240315").as_deref(), Some("2024-03-15"));
        assert_eq!(super::pdf_date("yesterday"), None);
    }
}

/// The share of pixels (0.0..=1.0) that are not paper white. A rendered page
/// with text or images has some; a blank render has none.
pub fn ink_ratio(bitmap: &Bitmap) -> f64 {
    let total = bitmap.bgra.len() / 4;
    if total == 0 {
        return 0.0;
    }
    let inked = bitmap
        .bgra
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] < 250 || p[1] < 250 || p[2] < 250)
        .count();
    inked as f64 / total as f64
}

/// Write `pages` of an open document (any format, as laid out now) to a new
/// PDF at `out`, as vector pages with their annotations: what CUPS prints on
/// macOS and Linux. Returns how many pages were written.
pub(crate) fn write_pdf(doc: &OpenDoc, pages: &[u32], out: &Path) -> Result<u32, String> {
    if pages.is_empty() {
        return Err("no pages to print".into());
    }
    if pages.iter().any(|&p| p >= doc.page_count) {
        return Err("a page the document doesn't have".into());
    }
    let name = out.to_str().ok_or("the file name is not valid Unicode")?;
    let mut writer = mupdf::DocumentWriter::new(name, "pdf", "")
        .map_err(|e| format!("could not start the PDF: {e}"))?;
    for &p in pages {
        let i = i32::try_from(p).map_err(|e| e.to_string())?;
        let page = doc.pdf.load_page(i).map_err(|e| e.to_string())?;
        let bounds = page.bounds().map_err(|e| e.to_string())?;
        let device = writer.begin_page(bounds).map_err(|e| e.to_string())?;
        page.run(&device, &mupdf::Matrix::IDENTITY)
            .map_err(|e| format!("page {}: {e}", p + 1))?;
        writer.end_page(device).map_err(|e| e.to_string())?;
    }
    // Dropping the writer closes the file.
    drop(writer);
    u32::try_from(pages.len()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod size_tests {
    use super::{page_size, pdf_page_size};
    use mupdf::pdf::PdfDocument;

    /// Sizes read from the page tree match MuPDF's own page bounds on every
    /// test PDF (mixed sizes, rotated pages, crop boxes, broken files).
    #[test]
    fn page_tree_sizes_match_loaded_pages() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/pdf");
        // KITAB_SIZE_DIR adds a folder of other PDFs to compare (read only).
        let extra = std::env::var_os("KITAB_SIZE_DIR").map(std::path::PathBuf::from);
        let mut checked = 0;
        let entries = std::fs::read_dir(&dir).unwrap().chain(
            extra
                .iter()
                .flat_map(|d| std::fs::read_dir(d).into_iter().flatten()),
        );
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("pdf") {
                continue;
            }
            let Ok(pdf) = PdfDocument::open(path.to_str().unwrap()) else {
                continue;
            };
            if pdf.needs_password().unwrap_or(true) {
                continue;
            }
            let count = pdf.page_count().unwrap_or(0).max(0) as u32;
            for i in 0..count {
                if let Some(fast) = pdf_page_size(&pdf, i) {
                    let slow = page_size(&pdf, i);
                    assert!(
                        (fast.w - slow.w).abs() < 0.01 && (fast.h - slow.h).abs() < 0.01,
                        "{} page {i}: page tree {fast:?}, loaded {slow:?}",
                        path.display()
                    );
                    checked += 1;
                }
            }
        }
        assert!(checked > 50, "only {checked} pages compared");
    }
}
