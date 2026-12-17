// SPDX-License-Identifier: AGPL-3.0-or-later

//! One open document: true-size page sheets in a virtualised list (only visible
//! pages render), zoom modes, rotation, keyboard navigation, the password prompt
//! and the error placeholders (PLAN.md Phase 1, DESIGN.md § Page sheets).

mod book;
mod bookmarks;
mod dock;
mod tiles;
pub(crate) mod tint;
pub(crate) use dock::note_toggle as note_dock_toggle;
pub(crate) use dock::set_menu_open;
mod code_menu;
mod code_tools;
mod editor;
pub use code_menu::EditorMenuState;
mod find;
mod folding;
mod footnote;
mod form;
pub mod kinds;
mod minimap;
mod recover;
pub use bookmarks::BookmarkRow;
pub use dock::TOP_INSET;
pub use info::human_size;
pub use marks_list::{MarkRow, MarkSource};
mod geom;
mod info;
mod layer;
mod link_preview;
mod live;
mod markdown;
mod marks_list;
mod markup;
mod math_view;
mod md_select;
mod vault;

/// A code block's scroll bar thumb being dragged: which block, where the
/// pointer and the scroll were when it was grabbed.
#[derive(Clone, Copy)]
pub(crate) struct HDrag {
    key: u64,
    from_x: f32,
    from_offset: f32,
}

/// The line between the editor and the preview being dragged: where the
/// pointer was and the editor's share of the width then.
#[derive(Clone, Copy)]
pub(crate) struct SplitDrag {
    from_x: f32,
    from: f32,
}

/// A Markdown table's column edge being dragged: which table and column,
/// where the pointer was, and every column's width then (window pixels).
#[derive(Clone)]
pub(crate) struct ColDrag {
    key: u64,
    col: usize,
    from_x: f32,
    from: Vec<f32>,
}
mod diagram_view;
mod mermaid;
pub(crate) use diagram_view::MenuTarget;
/// Whether a click on this link opens it (http, https, mailto).
pub(crate) fn opens_uri(uri: &str) -> bool {
    layer::safe_uri(uri)
}
pub(crate) use mermaid::draw as draw_mermaid;
pub(crate) use mermaid::{Colours, export_theme, png as diagram_png, svg_text as diagram_svg};

/// The scale a saved PNG of a `w` × `h` diagram is drawn at when `want` is
/// asked for: less for a huge diagram, so the picture stays a size apps open.
pub(crate) fn diagram_save_scale(w: f32, h: f32, want: f32) -> f32 {
    mermaid::capped_scale(w, h, want, mermaid::MAX_SAVE_SIDE, mermaid::MAX_SAVE_AREA)
}
mod pages;
mod park;
mod place_sig;
mod present;
mod scrollbar;
mod select;
mod signatures;
mod speech;
mod spreads;
pub mod tools;
pub(crate) use signatures::check_words;
pub(crate) use speech::{load_voices, preview as preview_voice, voices};

use crate::actions::*;
use crate::cache::{PageCache, PageKey, scale_key};
use crate::engine::{DocEngine, DocHandle};
use crate::icons::icon;
use crate::library::Library;
use crate::motion;
use crate::settings::{DockAt, PageNav};
use crate::style::Style;
use crate::tooltip::Tip;
use gpui::{
    AnyElement, App, AppContext, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, ImageSource, InteractiveElement, IntoElement, KeyDownEvent, ListAlignment,
    ListOffset, ListState, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement, Pixels,
    Point, Render, RenderImage, ScrollWheelEvent, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Window, canvas, div, img, list, prelude::FluentBuilder, px, svg,
};
use image::{Frame, RgbaImage};
use kitab_core::{
    DocInfo, Locator, OpenError, OutlineItem, ReadingState, RenderRequest, SizePt, ZoomMode,
};
use std::cell::Cell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// Points to logical pixels at 100 %: 1 pt = 1/72 in, 1 px = 1/96 in.
const PX_PER_PT_AT_100: f32 = 96.0 / 72.0;
/// Gap between page sheets and around them (DESIGN.md: 22 px).
const GAP: f32 = crate::layout::PAGE_GAP;

/// Each page's row lead, and which pages are two-page spreads (`spreads.rs`).
type Rows = (Rc<[u32]>, Rc<[bool]>);
/// What [`Rows`] were worked out for: view mode, rotation, page count and
/// the page sizes' address.
type RowsKey = (Spread, u16, usize, usize);
const ZOOM_STEPS: &[f32] = &[
    0.1, 0.25, 0.33, 0.5, 0.67, 0.75, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0, 5.0, 6.4,
];
/// Rendered pages kept per tab (bytes), at least.
// The floor of the rendered-page cache. It always grows to hold the pages
// on screen and the next three (see the budget in `layout`), so this only
// decides how many pages further away are kept: 32 MB is a few at a typical
// size. 96 MB kept up to ~16 pages that were drawn again in 20 ms anyway,
// each costing RAM for its pixels as well as GPU memory.
const CACHE_BUDGET: usize = 32 * 1024 * 1024;
/// A page with nothing to show yet first gets a quick render at this share of
/// its sharp scale, so fast scrolling shows the page (soft) instead of paper.
const PREVIEW_SCALE: f32 = 0.25;
/// Pages kept wanted either side of the visible ones; queued renders further
/// away are skipped when their turn comes.
const WANTED_MARGIN: u32 = 2;

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Opening,
    NeedsPassword { wrong: bool },
    Failed(OpenError),
    Open,
}

/// Events the shell listens to (tab title, outline).
pub enum ReaderEvent {
    Opened,
    /// The page scrolled, or a link's card opened: the workspace's Look up
    /// card closes (only one floating card at a time).
    CloseLookup,
    PageChanged,
    /// Right click on the page area, at this window position.
    ContextMenu(Point<Pixels>),
    /// The dock's ⋯ button, at this window position.
    MoreMenu(Point<Pixels>),
    /// Markdown's typography panel (typeface and text size), at the dock's button.
    TypeMenu(Point<Pixels>),
    /// Read aloud's panel (controls, speed, tone, voice), at the dock's speaker.
    SpeechMenu(Point<Pixels>),
    /// The "can't open" screen's buttons: close this tab, take the file off
    /// Home, or find where it went.
    CloseMe,
    Forget,
    Locate,
    /// A link in a Markdown document points at another file: open it in a tab.
    OpenPath(PathBuf),
    /// A link in a PDF points at another file: open it in a tab, at
    /// `page` (0-based) when the link names one.
    OpenLinked {
        path: PathBuf,
        page: Option<u32>,
    },
    /// Zoom in a book changed the text size (points), for every book.
    BookText(f32),
    /// Presentation mode started or ended (the workspace goes full screen).
    Presenting(bool),
    /// The pointer came onto (true) or left the dock's Sidebar button: the
    /// sidebar may peek over the page (GitHub #62).
    SidebarHover(bool),
    /// The dock's Print button.
    Print,
    /// A text or data file's text size, a step bigger (1) or smaller (-1):
    /// Ctrl+wheel, Ctrl+= and Ctrl+-. Kept for all such files.
    TextSize(f32),
    /// The dock's hide arrow, or its handle while hidden. Sent to the
    /// workspace directly: dispatched as an action from the focus, it was
    /// lost when the editor of a data file had it.
    ToggleDock,
    /// The dock's Password button.
    Password,
    /// The signatures were verified (or verified again).
    Signatures,
    /// Out of sight, it let go of rendered pages: the workspace frees
    /// their GPU memory (`Reader::take_released`).
    Released,
    /// A Mermaid diagram's Save button: the workspace's Save diagram dialog.
    SaveDiagram {
        src: String,
        title: String,
    },
    /// A page picture's Save button (GitHub #81): the workspace's Save dialog.
    SavePicture {
        page: u32,
        index: usize,
    },
    /// The status bar's signature badge: show the Signatures pane.
    ShowSignatures,
    /// Sign…: the page and box (page points from the top-left) the user
    /// clicked, or `None` when placing was cancelled.
    SignaturePlaced(Option<(u32, [f32; 4])>),
    /// Something went wrong that the reader should hear about (a toast).
    Message(String),
    /// Ctrl+G in the editor: the workspace's Go to line dialog.
    GoToLine,
    /// Something to know, not an error (a toast that goes by).
    Note(String),
    /// Asked to go on with the end of the document in view: the workspace
    /// offers the next book in the folder (GitHub #9).
    PastEnd,
    /// The wheel pushed on firmly with the end in view: the next chapter of
    /// a comic series opens (GitHub #60), and nothing else does.
    PushedPastEnd,
}

/// What "Save page as…" writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageExport {
    Image,
    Text,
    Pdf,
}

impl PageExport {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Image => "png",
            Self::Text => "txt",
            Self::Pdf => "pdf",
        }
    }
}

/// Resolution of pages copied or saved as images.
pub const EXPORT_DPI: f32 = 150.0;

/// How many pages across (View › Single page / Two pages / Book view).
pub use kitab_core::Spread;

/// Jumps remembered for Alt+Left / Alt+Right.
const HISTORY_MAX: usize = 100;

impl EventEmitter<ReaderEvent> for Reader {}

pub struct Reader {
    pub path: PathBuf,
    engine: Arc<dyn DocEngine>,
    library: Arc<dyn Library>,
    doc: Option<DocHandle>,
    pub info: Option<DocInfo>,
    pub status: Status,
    zoom: ZoomMode,
    rotation: u16,
    list: ListState,
    cache: PageCache,
    /// Pages painted from pixels in memory during the last frame: their
    /// textures are on the GPU now, so the copies in memory can go.
    painted: Rc<std::cell::RefCell<Vec<PageKey>>>,
    /// `gpui::kitab_image_misses` when this tab last looked.
    seen_misses: usize,
    pending: HashSet<PageKey>,
    generation: u64,
    focus: FocusHandle,
    password: String,
    viewport: (f32, f32),
    last_page: usize,
    /// A save is scheduled (debounced: at most one write per 2 s).
    save_scheduled: bool,
    /// The tab has closed: its document is handed back and never reopened.
    pub(crate) closing: bool,
    /// The page colour the cached pages were drawn in.
    drawn_look: tint::Look,
    /// Deep zoom's sharp tiles over pages too large to draw whole.
    tiles: tiles::Tiles,
    /// One page across, two, or two after a cover alone (Ctrl+6/7/8).
    spread: Spread,
    /// Pages run right to left (the second of a pair goes on the left);
    /// noted each frame for the geometry, which has no `App`.
    spread_rtl: bool,
    /// Where to go once the first layout has a viewport (restored reading state).
    restore: Option<ReadingState>,
    /// The page field (Ctrl+G or a click on the page number).
    page_focus: FocusHandle,
    /// The password prompt's field; focused when the prompt appears.
    password_focus: FocusHandle,
    focus_password: bool,
    /// The field's text while it is being edited.
    page_edit: Option<String>,
    /// The scrubber track's bounds from the last frame, for clicks and drags.
    track: Rc<Cell<Option<Bounds<Pixels>>>>,
    dragging: bool,
    /// The scroll bar's bounds from the last frame.
    bar: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// Dragging the scroll bar: where the pointer holds the thumb (pixels
    /// from its top).
    bar_grab: Option<f32>,
    /// The scroll bar that fades when the pages stop (Settings › Reading).
    bar_fade: scrollbar::BarFade,
    /// Each Markdown block's estimated share of the height (the scroll bar).
    md_weights: scrollbar::BlockWeights,
    /// How far the pages are moved sideways, in pixels (more shows more of
    /// their right side), when zoomed wider than the window (issue #14).
    /// Each row keeps it within its own overhang, so a narrower page stays
    /// centred.
    pan_x: f32,
    /// The hand tool (the dock's hand, or Ctrl+K): dragging moves the page
    /// instead of selecting text.
    hand: bool,
    /// Space is held: the hand works until it's let go. `true` once it was
    /// used, so letting go doesn't also move down a screen.
    space_hand: Option<bool>,
    /// Dragging with the hand: where the pointer was last.
    hand_drag: Option<Point<Pixels>>,
    /// Middle-click scrolling, and which run of it is current.
    autoscroll: Option<crate::autoscroll::AutoScroll>,
    back: Vec<usize>,
    forward: Vec<usize>,
    _subs: Vec<Subscription>,
    /// First and last page on screen last frame (packed hi << 32 | lo), read by
    /// render workers to skip pages that scrolled away.
    visible: Arc<std::sync::atomic::AtomicU64>,
    /// `KITAB_TRACE_RENDER=1`: log render times and blank pages to stderr.
    trace: bool,
    /// With `trace`: time spent building Markdown blocks this frame, and how many.
    md_frame_build: (Duration, u32),
    blank_since: std::collections::HashMap<u32, std::time::Instant>,
    /// Average render time (ms) of quick previews and of sharp pages. On
    /// scanned books decoding the page image dominates and a preview is no
    /// faster, so previews stop once that shows.
    quick_ms: Option<f32>,
    sharp_ms: Option<f32>,
    /// +1 scrolling down, -1 up: which neighbour to render ahead.
    scroll_dir: i8,
    last_top: usize,
    /// The reader has scrolled since opening: from then on the next page is
    /// rendered ahead. Opening renders only what shows (memory, CPU).
    scrolled: bool,
    /// Smooth scrolling under way: how far is left to go.
    glide: Option<Glide>,
    /// The glide's next step is booked (`glide_next_frame`).
    glide_tick: bool,
    /// A pinch is under way until then: pages stretch to the new size and
    /// are drawn sharp once it settles, not at every step of the pinch.
    pinch_until: Option<std::time::Instant>,
    pinch_serial: u64,
    /// When the scale last changed (pinch, Ctrl+wheel, a zoom step).
    zoomed_at: Option<std::time::Instant>,
    /// Each page's last sharp render time (ms): slow pages wait out a zoom.
    page_ms: std::collections::HashMap<u32, f32>,
    /// A wake-up is booked for when slow pages may render sharp again.
    settle_wake: bool,
    /// Unsaved work from a crash, put back once the document has opened.
    pending_recovery: Option<crate::recovery::Unsaved>,
    last_frame: Option<std::time::Instant>,
    /// The password that opened this document, if it needed one (memory only).
    unlock: Option<String>,
    find: find::FindState,
    layers: layer::Layers,
    select: select::SelectState,
    /// Text selection in Markdown (md_select.rs).
    md_sel: md_select::MdSelect,
    /// A code block's sideways scroll bar being dragged.
    md_hdrag: Option<HDrag>,
    /// A Mermaid diagram open larger, over the reader (`diagram_view.rs`).
    diagram_box: Option<diagram_view::DiagBox>,
    diagram_serial: u64,
    /// A diagram being moved with the pointer.
    diagram_drag: Option<diagram_view::Drag>,
    /// What a right-click landed on (a diagram, an image), for its menu.
    menu_target: Option<diagram_view::MenuTarget>,
    /// A Markdown table's column edge being dragged.
    md_coldrag: Option<ColDrag>,
    /// The line between the editor and the preview being dragged.
    split_drag: Option<SplitDrag>,
    /// The editor and preview's width together, as last drawn (pixels).
    split_w: Rc<Cell<f32>>,
    /// Markdown's text scale when the file has no zoom of its own
    /// (Settings › Reading › Markdown text size); followed each frame.
    md_base: f32,
    dock: dock::DockState,
    /// Room kept free above the first page (sidebar tabs: the window buttons).
    top_inset: f32,
    /// Space between one page and the next: `GAP`, or for a comic the gap
    /// chosen in Settings › Reading › Comics. The margins round the pages
    /// stay `GAP`.
    page_gap: f32,
    /// Settings › Reading › Fit page fills the window (GitHub #80), as
    /// last laid out.
    fit_page_fills: bool,
    /// Between the two pages of a spread (Two pages, Book view, and
    /// presenting): Settings › Reading, none by default, so they meet at
    /// the spine like an open book (GitHub #26, #67).
    spread_gap: f32,
    /// Space between the pages and the window's edges: `GAP`, or for a
    /// book Settings › Reading › Books (GitHub #71).
    edge: f32,
    /// How far the wheel has pushed on down with the end in view, and when
    /// it last did: a pause starts the push over (`PushedPastEnd`).
    end_push: (f32, Option<std::time::Instant>),
    /// Each page's row lead in Two pages and Book view, worked out from the
    /// page sizes (a wide spread stands alone, `spreads.rs`), and what it
    /// was worked out for: view mode, rotation, page count and sizes.
    row_leads: std::cell::RefCell<Option<(RowsKey, Rows)>>,
    /// A Markdown document: its blocks are the list's items instead of pages.
    md: Option<markdown::MdState>,
    /// A text file showing as a book is to open in the editor instead, this
    /// far through (0 to 1): where it was being read.
    as_text: Option<f32>,
    /// Ctrl+wheel's movement not yet a whole text-size step (data files).
    text_zoom_acc: f32,
    /// A touchpad's movement over the page track not yet a whole step.
    track_wheel_acc: f32,
    /// A touchpad's fine steps over the dock's zoom buttons, adding up to one.
    dock_zoom_acc: f32,
    /// A run of wheel notches over the page without a pause: when it began,
    /// the last notch and its way (Settings › Reading › Speed up on long
    /// scrolls).
    wheel_run: Option<(std::time::Instant, std::time::Instant, bool)>,
    /// Where the last turn of the wheel over the page track (or over the
    /// pages, when the wheel turns whole pages) sent it, and when: the next
    /// turn goes on from there, not from the page still on its way into view.
    track_wheel_to: Option<(usize, std::time::Instant)>,
    /// Where a plain click on the pages went down, when Settings › Reading
    /// › Click the page edges applies, and whether it came through to the
    /// page area (a field or button on the way would have kept it): let go
    /// there, it turns the page (GitHub #72).
    zone_click: Option<(Point<Pixels>, bool)>,
    /// A book's layout (EPUB, MOBI, FB2, TXT); `None` for files with pages.
    book: Option<book::BookState>,
    /// Drawing and markup on the pages.
    markup: markup::MarkupState,
    /// The PDF's form, as it is being filled in.
    form: form::FormState,
    /// The file's size in bytes, for the info chip (read off the UI thread).
    file_size: Option<u64>,
    /// The PDF's signatures, verified off the UI thread after opening.
    signatures: Option<Vec<kitab_core::SignatureCheck>>,
    /// Sign…: the next click on a page places the signature.
    placing: bool,
    /// A page to show once the document is laid out (a library search hit).
    pending_page: Option<u32>,
    /// The book style the document was opened in.
    opened_style: kitab_core::BookStyle,
    /// The anchor page's scale (×1000) and rotation at the last relayout:
    /// when they haven't changed, renders in flight are still right.
    layout_sig: Option<(i64, u16)>,
    /// The annotations already in the file, once the Marks panel asked.
    file_annots: Option<Vec<kitab_core::FileAnnot>>,
    /// Bookmarked pages (Ctrl+D), in page order.
    bookmark_rows: Vec<bookmarks::BookmarkRow>,
    /// The sidebar's Pages pane (thumbnails).
    pages: pages::PagesState,
    /// Presentation mode (F5), when on.
    present: Option<present::Present>,
    /// Start presenting once open (`present_when_open`).
    present_pending: bool,
    /// How far the magnifier zooms while presenting (GitHub #8): kept from
    /// one presentation to the next.
    magnify_zoom: f32,
    /// This is the tab showing (Markdown live reload looks at its file).
    watched: bool,
    /// A footnote shown beside its mark.
    note: Option<footnote::NotePop>,
    /// A right-clicked link's destination, shown without going (#36).
    link_preview: Option<link_preview::LinkPreview>,
    /// Back, floating for a while after a link jumped away.
    back_hint: Option<link_preview::BackHint>,
    preview_serial: u64,
    /// Previews' pictures let go of: their GPU memory is freed next frame.
    preview_released: Vec<Arc<RenderImage>>,
    /// The link under the pointer (page, link), for Ctrl+hover.
    hover_link: Option<(usize, kitab_core::Link)>,
    /// Bumped by any key, wheel or other modifier: a Ctrl peek waiting to
    /// open checks it hasn't changed (`link_preview::arm_peek`).
    peek_serial: u64,
    /// Bumped when form fields or annotations to take out change: with the
    /// editor's own count, it tells crash recovery whether to look again.
    work_serial: u64,
    /// This frame's settings, taken once as it starts: each page and
    /// Markdown block drawn in it shares them rather than copying them all
    /// (a dozen strings and two themes) for itself.
    frame_style: Option<std::rc::Rc<Style>>,
    /// The link a Ctrl peek is waiting to open (its page and place).
    peek_armed: Option<(usize, kitab_core::RectPt)>,
    /// Bumped to end a live-reload loop.
    watch_gen: u64,
    /// Out of sight (another tab shows): it keeps only what it showed, and
    /// renders still arriving are let go (see `park`).
    parked: bool,
    /// Smaller stand-ins of its pages are being made (`park`).
    shrinking: bool,
    /// The window's scale factor at the last frame.
    scale_factor: f32,
    /// Read aloud.
    speech: speech::SpeechState,
}

/// Smooth scrolling under way.
struct Glide {
    /// Pixels still to scroll (down is positive).
    left: f32,
    /// How fast the pages move now, px a second (down is positive): a
    /// notch of the wheel adds to `left` and leaves this as it is, so the
    /// pages speed up smoothly instead of jumping ([`spring_step`]).
    speed: f32,
    /// When the last step was taken; `None` until the first.
    at: Option<std::time::Instant>,
}

/// The screen's frame period, learned from the glide's own frames (GPUI
/// doesn't say what it is on Windows), so each step covers whole frames
/// of it rather than the time since the last frame was built. That time
/// wanders a millisecond or two either side of the screen's beat while the
/// frames are shown on it, so steps of it made the motion shake (most
/// visible on text). A first step is one frame: it used to count one
/// 60 Hz frame, and on a faster screen jumped three times too far.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GlidePace {
    /// Seconds.
    period: f32,
    /// The last few frame intervals (seconds), oldest first: the period is
    /// their median, so it settles within a frame or two and a frame built
    /// early or late doesn't move it.
    recent: [f32; GlidePace::KEEP],
    n: usize,
}

impl Default for GlidePace {
    fn default() -> Self {
        GlidePace {
            period: 1.0 / 60.0,
            recent: [0.0; GlidePace::KEEP],
            n: 0,
        }
    }
}

/// What every tab's glide and middle-click scrolling have learned.
static GLIDE_PACE: std::sync::Mutex<Option<GlidePace>> = std::sync::Mutex::new(None);

impl GlidePace {
    const KEEP: usize = 9;

    /// What the tabs have learned so far.
    pub(crate) fn shared() -> Self {
        GLIDE_PACE.lock().ok().and_then(|g| *g).unwrap_or_default()
    }

    pub(crate) fn share(self) {
        if let Ok(mut g) = GLIDE_PACE.lock() {
            *g = Some(self);
        }
    }

    /// The time a step covers when `raw` seconds have gone by since the last
    /// one (`None`: the first step).
    pub(crate) fn step_time(&mut self, raw: Option<f32>) -> f32 {
        let Some(raw) = raw.filter(|r| (0.002..0.1).contains(r)) else {
            return self.period;
        };
        // A frame or more went by: one frame's share of it is a sample.
        let frames = (raw / self.period).round().max(1.0);
        if self.n == Self::KEEP {
            self.recent.copy_within(1.., 0);
            self.n -= 1;
        }
        self.recent[self.n] = raw / frames;
        self.n += 1;
        let mut sorted = self.recent;
        let sorted = &mut sorted[..self.n];
        sorted.sort_by(f32::total_cmp);
        self.period = sorted[self.n / 2].clamp(1.0 / 360.0, 1.0 / 24.0);
        ((raw / self.period).round().max(1.0) * self.period).min(0.05)
    }
}

/// A pinch counts as over when the fingers have been still this long.
/// Renders a pinch makes stale stop part-way (kitab-mupdf `abort.rs`), so
/// this can be short: a page that draws fast is sharp soon after.
const PINCH_SETTLE: Duration = Duration::from_millis(60);
/// A page whose sharp render took this long or more is "slow" (a scan, a
/// map): after a zoom it keeps its stretched picture until zooming has
/// paused for [`SLOW_SETTLE`], instead of starting again at every step.
const SLOW_PAGE_MS: f32 = 250.0;
const SLOW_SETTLE: Duration = Duration::from_millis(350);

/// With Glide at 60 frames a second on, smooth scrolling steps this often.
const GLIDE_FRAME: Duration = Duration::from_micros(16_667);

/// How briskly smooth scrolling closes on where it's going (1/s): a
/// notch's glide is 95 % done in about 190 ms, as long as it always took.
const GLIDE_SPRING: f32 = 25.0;

/// One step of smooth scrolling, `dt` seconds long: a critically damped
/// spring pulling the pages the `left` px still to go, at `speed` px/s now.
/// Gives (px moved, px left, new speed). It never passes where it's going.
///
/// The speed carries over from step to step, so another notch of the wheel
/// mid-glide speeds the pages up smoothly. (Moving a share of what was left
/// each frame jumped the speed back up at every notch: 7, then 20 px a
/// frame, a lurch a fast run of the wheel turned into a stutter.)
fn spring_step(left: f32, speed: f32, dt: f32) -> (f32, f32, f32) {
    let w = GLIDE_SPRING;
    // Where the pages are against where they're going, and how fast.
    let x0 = -left;
    let c = speed + w * x0;
    let e = (-w * dt).exp();
    let mut x = (x0 + c * dt) * e;
    let mut v = (speed - w * c * dt) * e;
    if x != 0.0 && x.signum() != x0.signum() {
        // It would go past: stop there instead of coming back.
        x = 0.0;
        v = 0.0;
    }
    (x - x0, -x, v)
}

/// A touchpad's movement over the page track that makes one step.
const TRACK_WHEEL_STEP: f32 = 50.0;

/// Pages a notch of the wheel moves over the page track: one, or about 1 %
/// of a long document (a 600-page book, six), so the track moves further
/// than the page does.
fn track_notch_pages(pages: usize) -> usize {
    (pages / 100).max(1)
}

/// A pause longer than this between wheel notches ends a run.
const WHEEL_RUN_GAP: Duration = Duration::from_millis(400);

/// How much further a notch goes `secs` into a run of the wheel: as far as
/// usual for the first two seconds, then more, up to three times by five.
fn wheel_run_factor(secs: f32) -> f32 {
    1.0 + ((secs - 2.0) / 3.0).clamp(0.0, 1.0) * 2.0
}

/// What a page render is for: the reading view (a quick preview or the sharp
/// page) or a thumbnail in the Pages pane, with its own test for whether it
/// is still wanted.
enum RenderFor {
    Page { quick: bool },
    Thumbnail(crate::engine::Wanted),
}

impl Reader {
    pub fn new(
        path: PathBuf,
        engine: Arc<dyn DocEngine>,
        library: Arc<dyn Library>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus);
        let page_focus = cx.focus_handle();
        // Clicking away from the page field cancels the edit.
        let (find_field, find_sub) = find::new_field(window, cx);
        let blur = cx.on_blur(&page_focus, window, |r, _, cx| {
            r.page_edit = None;
            cx.notify();
        });
        let mut this = Self {
            path,
            engine,
            library,
            doc: None,
            info: None,
            status: Status::Opening,
            zoom: ZoomMode::FitWidth,
            rotation: 0,
            list: ListState::new(0, ListAlignment::Top, px(800.0)),
            cache: PageCache::new(CACHE_BUDGET),
            painted: Rc::default(),
            seen_misses: gpui::kitab_image_misses(),
            pending: HashSet::new(),
            generation: 1,
            focus,
            password: String::new(),
            viewport: (0.0, 0.0),
            last_page: 0,
            save_scheduled: false,
            closing: false,
            drawn_look: tint::Look::default(),
            tiles: Default::default(),
            spread: Spread::Single,
            spread_rtl: false,
            restore: None,
            page_focus,
            password_focus: cx.focus_handle(),
            focus_password: false,
            page_edit: None,
            track: Rc::new(Cell::new(None)),
            dragging: false,
            bar: Rc::new(Cell::new(None)),
            bar_grab: None,
            bar_fade: Default::default(),
            md_weights: Default::default(),
            pan_x: 0.0,
            hand: false,
            space_hand: None,
            hand_drag: None,
            autoscroll: None,
            back: Vec::new(),
            forward: Vec::new(),
            _subs: vec![blur, find_sub],
            visible: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            trace: std::env::var_os("KITAB_TRACE_RENDER").is_some(),
            md_frame_build: Default::default(),
            blank_since: std::collections::HashMap::new(),
            quick_ms: None,
            sharp_ms: None,
            scroll_dir: 1,
            last_top: 0,
            scrolled: false,
            glide: None,
            glide_tick: false,
            pinch_until: None,
            pinch_serial: 0,
            zoomed_at: None,
            page_ms: std::collections::HashMap::new(),
            settle_wake: false,
            pending_recovery: None,
            last_frame: None,
            unlock: None,
            find: find::FindState::new(find_field),
            layers: layer::Layers::default(),
            select: select::SelectState::default(),
            md_sel: md_select::MdSelect::default(),
            md_hdrag: None,
            diagram_box: None,
            diagram_serial: 0,
            diagram_drag: None,
            menu_target: None,
            md_coldrag: None,
            split_drag: None,
            split_w: Rc::new(Cell::new(0.0)),
            md_base: f32::from(Style::get(cx).md_text) / 100.0,
            dock: dock::DockState::default(),
            top_inset: 0.0,
            page_gap: GAP,
            fit_page_fills: false,
            spread_gap: 0.0,
            edge: GAP,
            end_push: (0.0, None),
            row_leads: std::cell::RefCell::new(None),
            md: None,
            as_text: None,
            text_zoom_acc: 0.0,
            track_wheel_acc: 0.0,
            dock_zoom_acc: 0.0,
            wheel_run: None,
            track_wheel_to: None,
            zone_click: None,
            book: None,
            markup: markup::MarkupState::default(),
            form: form::FormState::default(),
            file_size: None,
            signatures: None,
            placing: false,
            pending_page: None,
            opened_style: kitab_core::BookStyle::DEFAULT,
            layout_sig: None,
            file_annots: None,
            bookmark_rows: Vec::new(),
            pages: pages::PagesState::default(),
            present: None,
            present_pending: false,
            magnify_zoom: present::MAGNIFY_DEFAULT,
            watched: false,
            note: None,
            link_preview: None,
            back_hint: None,
            preview_serial: 0,
            preview_released: Vec::new(),
            hover_link: None,
            peek_serial: 0,
            work_serial: 0,
            frame_style: None,
            peek_armed: None,
            watch_gen: 0,
            parked: false,
            shrinking: false,
            scale_factor: window.scale_factor(),
            speech: Default::default(),
        };
        this.load_file_size(cx);
        this.open(None, cx);
        this
    }

    /// The file name without its extension (the tab icon shows the type):
    /// what tabs, the window title and dialogs call the document. The embedded title is often missing, stale ("Microsoft
    /// Word - draft3.doc") or typed in a legacy font, so it only shows as
    /// [`Self::doc_title`].
    /// A data file (JSON, a log, `.env`…) keeps its extension, as a code
    /// editor shows it: `settings.ini` and `settings.json` are both open
    /// often, and `.env` has nothing but.
    pub fn title(&self) -> SharedString {
        let name = if code_lang(&self.path).is_some() || self.is_code() {
            self.path.file_name()
        } else {
            self.path.file_stem()
        };
        SharedString::from(
            name.map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
        )
    }

    /// The document's own title, when it has a readable one that says more
    /// than the file name.
    pub fn doc_title(&self) -> Option<String> {
        let t = self.info.as_ref()?.title.as_deref()?;
        let t = kitab_core::meaningful(t)?;
        let stem = self.path.file_stem().map(|s| s.to_string_lossy());
        (stem.as_deref() != Some(t)).then(|| t.to_string())
    }

    pub fn author(&self) -> Option<String> {
        self.info
            .as_ref()
            .and_then(|i| i.author.clone())
            .filter(|a| kitab_core::meaningful(a).is_some())
    }

    pub fn outline(&self) -> &[OutlineItem] {
        self.info.as_ref().map_or(&[], |i| i.outline.as_slice())
    }

    pub fn page_count(&self) -> usize {
        self.info.as_ref().map_or(0, |i| i.page_count as usize)
    }

    /// The page you are reading: the one taking up most of the view, or the
    /// last page once the scroll reaches the end (it may never fill the view).
    /// Not the page whose top is in view: a thin strip of the previous page
    /// at the top would otherwise count.
    /// The end of the document is in view: scrolled as far as it goes,
    /// nothing still gliding. Going on from here means the next book.
    pub(crate) fn at_end(&self) -> bool {
        self.glide.is_none() && self.at_bottom()
    }

    /// Scrolled as far down as it goes, gliding or not: each wheel notch
    /// starts a glide, even with nowhere to go, so a push on the wheel at
    /// the end is never without one.
    fn at_bottom(&self) -> bool {
        if self.status != Status::Open || self.page_count() == 0 {
            return false;
        }
        let max = self.list.max_offset_for_scrollbar().height;
        let at = -self.list.scroll_px_offset_for_scrollbar().y;
        max <= px(1.0) || at >= max - px(1.0)
    }

    /// The document's page labels, when Settings › Reading › Page numbers
    /// uses them and the file has any.
    pub(crate) fn labels(&self, st: &Style) -> Option<&[String]> {
        if !st.page_labels || self.md.is_some() {
            return None;
        }
        self.info.as_ref()?.page_labels.as_deref()
    }

    /// A page (0-based) as shown: its label, or its number.
    pub(crate) fn page_label(&self, page: usize, st: &Style) -> String {
        self.labels(st)
            .and_then(|l| l.get(page))
            .filter(|l| !l.trim().is_empty())
            .cloned()
            .unwrap_or_else(|| (page + 1).to_string())
    }

    pub fn current_page(&self) -> usize {
        let last = self.page_count().saturating_sub(1);
        let top = self.list.logical_scroll_top().item_ix.min(last);
        let view = self.list.viewport_bounds();
        if view.size.height <= px(0.0) {
            return top;
        }
        let (lo, hi) = (view.top() + px(self.top_inset), view.bottom());
        let whole = |ix: usize| {
            self.list
                .bounds_for_item(ix)
                .is_some_and(|b| b.top() >= lo - px(1.0) && b.bottom() <= hi + px(1.0))
        };
        // Scrolled to the end with the whole last page in view (and not the
        // whole page before it too, or Previous could never leave it).
        let max = self.list.max_offset_for_scrollbar().height;
        let at = -self.list.scroll_px_offset_for_scrollbar().y;
        if last > 0 && max > px(1.0) && at >= max - px(1.0) && whole(last) && !whole(last - 1) {
            return last;
        }
        let mut best = (top, px(0.0));
        for ix in top..=last {
            let Some(b) = self.list.bounds_for_item(ix) else {
                break;
            };
            if b.top() >= hi {
                break;
            }
            let seen = b.bottom().min(hi) - b.top().max(lo);
            if seen > best.1 {
                best = (ix, seen);
            }
        }
        best.0
    }

    /// Where the contents list should say you are. A page for paged
    /// documents ([`Self::current_page`]). In Markdown, the top block in
    /// view: a heading clicked in the contents lands at the top, and the
    /// block filling most of the view is usually a long paragraph or a
    /// picture a few headings further on, so the list lit a later title.
    /// Scrolled to the end, the last block in view (a heading near the end
    /// can't reach the top).
    pub fn contents_position(&self) -> usize {
        if !self.is_markdown() {
            return self.current_page();
        }
        let last = self.page_count().saturating_sub(1);
        let top = self.list.logical_scroll_top().item_ix.min(last);
        let view = self.list.viewport_bounds();
        if view.size.height <= px(0.0) {
            return top;
        }
        let (lo, hi) = (view.top() + px(self.top_inset), view.bottom());
        let max = self.list.max_offset_for_scrollbar().height;
        let at = -self.list.scroll_px_offset_for_scrollbar().y;
        let at_end = max > px(1.0) && at >= max - px(1.0);
        let mut found = top;
        for ix in top..=last {
            let Some(b) = self.list.bounds_for_item(ix) else {
                break;
            };
            if b.top() >= hi {
                break;
            }
            // A block all but scrolled away above doesn't count.
            if !at_end && b.bottom() > lo + px(8.0) {
                return ix;
            }
            found = ix;
        }
        found
    }

    /// The zoom shown in the header, as a percentage of actual size, for the current page.
    pub fn zoom_percent(&self) -> u32 {
        let ppt = self.px_per_pt(self.current_page());
        (ppt / PX_PER_PT_AT_100 * 100.0).round() as u32
    }

    pub fn zoom_mode(&self) -> ZoomMode {
        self.zoom
    }

    fn open(&mut self, password: Option<String>, cx: &mut Context<Self>) {
        self.status = Status::Opening;
        if let Some(place) = self.as_text {
            self.open_code(kitab_md::code::Lang::Plain, place, true, cx);
            return;
        }
        if let Some(lang) = code_lang(&self.path) {
            self.open_code(lang, 0.0, false, cx);
            return;
        }
        if is_markdown_path(&self.path) {
            self.open_markdown(cx);
            return;
        }
        let engine = self.engine.clone();
        let library = self.library.clone();
        let style = Self::book_style(cx);
        self.opened_style = style;
        let path = self.path.clone();
        let tried = password.clone();
        cx.spawn(async move |this, cx| {
            let (result, saved, text) = cx
                .background_spawn(async move {
                    kitab_os::trace::mark("reader: open");
                    let result = engine.open_styled(&path, password.as_deref(), style);
                    kitab_os::trace::mark("reader: opened");
                    // Per-file memory (PLAN.md Phase 1): ask the library while still off the UI thread.
                    let saved = result
                        .as_ref()
                        .ok()
                        .and_then(|(_, info)| library.opened(&path, info));
                    // GitHub #88: a file of a kind Kitab doesn't know
                    // (`.prefs`, `.prod`, no extension) that is text inside
                    // opens in the editor.
                    let text =
                        matches!(result, Err(OpenError::Unsupported)) && sniffs_as_text(&path);
                    (result, saved, text)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if text {
                    this.open_code(kitab_md::code::Lang::Plain, 0.0, false, cx);
                    return;
                }
                this.restore = saved;
                if result.is_ok() {
                    // Kept in memory only, for tools that reopen the file
                    // (extract, merge); never saved or logged (AGENTS.md rule 13).
                    this.unlock = tried;
                }
                this.on_opened(result, cx)
            });
        })
        .detach();
    }

    /// Open a data or text file straight into the editor, off the UI thread
    /// for the reading. Not kept in the library: a `.env` file's secrets
    /// never show on Home. `place`: how far through to put the caret (0 to
    /// 1); `from_book`: a `.txt` that was showing as a book.
    fn open_code(
        &mut self,
        lang: kitab_md::code::Lang,
        place: f32,
        from_book: bool,
        cx: &mut Context<Self>,
    ) {
        let path = self.path.clone();
        cx.spawn(async move |this, cx| {
            let loaded = cx
                .background_spawn(async move {
                    const MAX_BYTES: u64 = 64 << 20;
                    let meta = std::fs::metadata(&path).map_err(|_| OpenError::NotFound)?;
                    if meta.len() > MAX_BYTES {
                        return Err(OpenError::Unsupported);
                    }
                    let mtime = meta.modified().ok();
                    let bytes = std::fs::read(&path).map_err(|_| OpenError::NotFound)?;
                    // CRLF files edit as LF lines (the editor's own).
                    let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
                    let doc = markdown::code_doc(lang, &text);
                    let info = DocInfo {
                        format: kitab_core::Format::Code,
                        title: None,
                        author: None,
                        page_count: 1,
                        page_sizes: Vec::new(),
                        outline: Vec::new(),
                        permissions: Default::default(),
                        encryption: None,
                        repaired: false,
                        reflowable: false,
                        right_to_left: false,
                        page_labels: None,
                    };
                    Ok((doc, info, text, mtime))
                })
                .await;
            let _ = this.update(cx, |this, cx| match loaded {
                Ok((doc, info, source, mtime)) => {
                    let dir = this
                        .path
                        .parent()
                        .map(|p| p.to_path_buf())
                        .unwrap_or_default();
                    this.md_sel.reset();
                    let mut editor = editor::Editor::for_code(source.clone(), lang, cx);
                    let last = editor.buf.line_count().saturating_sub(1);
                    let line = ((place.clamp(0.0, 1.0) * last as f32).round() as usize).min(last);
                    if line > 0 {
                        let at = editor.buf.offset_at(line, 0);
                        editor.buf.click(at, false);
                        editor.scroll_to_line(line);
                    }
                    this.md = Some(markdown::MdState {
                        block_lines: doc.block_lines.clone(),
                        doc: Arc::new(doc),
                        dir,
                        open_details: Default::default(),
                        source: source.into(),
                        edit: Some(editor),
                        mtime,
                        diagrams: Default::default(),
                        expanded: Default::default(),
                        code_scroll: Default::default(),
                        col_widths: Default::default(),
                        col_seen: Default::default(),
                        hbars: Default::default(),
                        pinned_hbar: Default::default(),
                        from_book,
                    });
                    this.start_watch(cx);
                    this.list.reset(1);
                    this.info = Some(info);
                    this.status = Status::Open;
                    this.take_recovery(cx);
                    cx.emit(ReaderEvent::Opened);
                    cx.notify();
                }
                Err(e) => {
                    this.status = Status::Failed(e);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Whether a data or text file is open in the editor (no preview).
    pub fn is_code(&self) -> bool {
        self.md
            .as_ref()
            .and_then(|m| m.edit.as_ref())
            .is_some_and(|e| e.lang.is_some())
    }

    /// A `.txt` file showing as a book (typing turns it into text to edit).
    pub fn is_text_book(&self) -> bool {
        self.md.is_none()
            && self.status == Status::Open
            && self.doc.is_some()
            && self
                .info
                .as_ref()
                .is_some_and(|i| i.format == kitab_core::Format::Txt)
            && self
                .path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("txt"))
    }

    /// Whether Edit (Ctrl+E) has something to do: Markdown, AsciiDoc or a
    /// text book.
    pub fn can_edit(&self) -> bool {
        (self.md.is_some() && !self.is_code()) || self.is_text_book()
    }

    /// The text book becomes its text in the editor, at about the place
    /// being read. Its place as a book is saved first, and comes back with
    /// Back to book.
    pub(super) fn start_text_edit(&mut self, cx: &mut Context<Self>) {
        if !self.is_text_book() {
            return;
        }
        let progress = self.reading_state().map_or(0.0, |s| s.progress);
        self.save_now(cx);
        self.close_book_for_reopen(cx);
        self.as_text = Some(progress.clamp(0.0, 1.0));
        self.open(None, cx);
    }

    /// Back to book: the text file shows as a book again (with any saved
    /// edits), where it was being read.
    pub(super) fn back_to_book(&mut self, cx: &mut Context<Self>) {
        self.md = None;
        self.as_text = None;
        self.info = None;
        self.generation += 1;
        self.watch_gen += 1;
        self.open(None, cx);
        cx.notify();
    }

    /// The book's document handed back, its pages and caches dropped, ready
    /// to open again as something else.
    fn close_book_for_reopen(&mut self, cx: &mut Context<Self>) {
        if let Some(doc) = self.doc.take() {
            let engine = self.engine.clone();
            cx.background_spawn(async move { engine.close(doc) })
                .detach();
        }
        self.form.fields.clear();
        self.form.typing = None;
        self.form.choosing = None;
        self.file_annots = None;
        self.cache.clear();
        self.layers = layer::Layers::default();
        self.generation += 1;
        self.watch_gen += 1;
        // Hits were in the book's pages: none in the text yet.
        self.find.generation += 1;
        self.find.hits.clear();
        self.find.total = 0;
        self.find.current = None;
    }

    /// A click on a fold arrow (JSON).
    pub(super) fn toggle_fold_at(&mut self, line: usize, cx: &mut Context<Self>) {
        if let Some(e) = self.md.as_mut().and_then(|m| m.edit.as_mut()) {
            e.toggle_fold(line);
            cx.notify();
        }
    }

    /// Read and parse a Markdown (or AsciiDoc) file off the UI thread.
    fn open_markdown(&mut self, cx: &mut Context<Self>) {
        let (library, path) = (self.library.clone(), self.path.clone());
        let syntax = kitab_md::Syntax::from_path(&path);
        cx.spawn(async move |this, cx| {
            let loaded = cx
                .background_spawn(async move {
                    // Large enough for any real document, small enough to refuse a disk image.
                    const MAX_BYTES: u64 = 64 << 20;
                    let meta = std::fs::metadata(&path).map_err(|_| OpenError::NotFound)?;
                    if meta.len() > MAX_BYTES {
                        return Err(OpenError::Unsupported);
                    }
                    let mtime = meta.modified().ok();
                    let bytes = std::fs::read(&path).map_err(|_| OpenError::NotFound)?;
                    let text = String::from_utf8_lossy(&bytes);
                    let mut doc = syntax.parse(&text);
                    if let Some(dir) = path.parent() {
                        vault::resolve(&mut doc, dir);
                    }
                    let info = DocInfo {
                        format: match syntax {
                            kitab_md::Syntax::Markdown | kitab_md::Syntax::Mdx => {
                                kitab_core::Format::Markdown
                            }
                            kitab_md::Syntax::AsciiDoc => kitab_core::Format::AsciiDoc,
                        },
                        title: doc.title.clone(),
                        author: doc.author.clone(),
                        page_count: doc.blocks.len().max(1) as u32,
                        page_sizes: Vec::new(),
                        outline: markdown::outline(&doc),
                        permissions: Default::default(),
                        encryption: None,
                        repaired: false,
                        reflowable: false,
                        right_to_left: false,
                        page_labels: None,
                    };
                    let saved = library.opened(&path, &info);
                    Ok((doc, info, saved, text.into_owned(), mtime))
                })
                .await;
            let _ = this.update(cx, |this, cx| match loaded {
                Ok((doc, info, saved, source, mtime)) => {
                    this.restore = saved;
                    let dir = this
                        .path
                        .parent()
                        .map(|p| p.to_path_buf())
                        .unwrap_or_default();
                    this.md_sel.reset();
                    this.md = Some(markdown::MdState {
                        block_lines: doc.block_lines.clone(),
                        doc: Arc::new(doc),
                        dir,
                        open_details: Default::default(),
                        source: source.into(),
                        edit: None,
                        mtime,
                        diagrams: Default::default(),
                        expanded: Default::default(),
                        code_scroll: Default::default(),
                        col_widths: Default::default(),
                        col_seen: Default::default(),
                        hbars: Default::default(),
                        pinned_hbar: Default::default(),
                        from_book: false,
                    });
                    this.start_watch(cx);
                    if let Some(state) = this.restore {
                        this.zoom = state.zoom;
                    }
                    this.list.reset(info.page_count as usize);
                    this.info = Some(info);
                    this.status = Status::Open;
                    this.take_recovery(cx);
                    this.index_text_later(cx);
                    cx.emit(ReaderEvent::Opened);
                    cx.notify();
                }
                Err(e) => {
                    this.status = Status::Failed(e);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn on_opened(
        &mut self,
        result: Result<(DocHandle, DocInfo), OpenError>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok((doc, info)) => {
                // Pages across as last read here, or as Settings › Reading
                // says for a document new to Kitab (GitHub #68). Taken
                // before a book takes its saved place.
                self.spread = self
                    .restore
                    .and_then(|s| s.spread)
                    .unwrap_or_else(|| Style::get(cx).open_spread.spread());
                // Books keep their saved place as a fraction (see book.rs).
                self.start_book(&info);
                if let Some(state) = self.restore {
                    self.zoom = state.zoom;
                    self.rotation = state.rotation;
                } else if matches!(
                    info.format,
                    kitab_core::Format::Pdf
                        | kitab_core::Format::Xps
                        | kitab_core::Format::Cbz
                        | kitab_core::Format::Cbr
                        | kitab_core::Format::Cb7
                        | kitab_core::Format::Djvu
                ) {
                    // Opened for the first time: sized as Settings › Reading says.
                    self.zoom = first_zoom(
                        Style::get(cx).open_zoom,
                        info.format,
                        info.page_sizes.first().copied(),
                    );
                }
                self.list.reset(info.page_count as usize);
                self.doc = Some(doc);
                self.info = Some(info);
                self.status = Status::Open;
                self.password.clear();
                self.take_recovery(cx);
                self.load_marks(cx);
                self.load_bookmarks(cx);
                self.check_signatures(cx);
                self.index_text_later(cx);
                // Opened again after a save that failed: the fields as filled in.
                self.reapply_fields(cx);
                // Showing: look for the file changing on disk.
                self.watch_gen += 1;
                self.start_watch(cx);
                self.present_if_pending(cx);
                cx.emit(ReaderEvent::Opened);
            }
            Err(OpenError::NeedsPassword) => {
                self.status = Status::NeedsPassword { wrong: false };
                self.focus_password = true;
            }
            Err(OpenError::WrongPassword) => {
                self.status = Status::NeedsPassword { wrong: true };
                self.focus_password = true;
            }
            Err(e) => self.status = Status::Failed(e),
        }
        cx.notify();
    }

    /// The reading state to remember for this document.
    pub fn reading_state(&self) -> Option<ReadingState> {
        // A file in the editor keeps no place of its own (a text book's
        // place as a book was saved when typing began).
        if self.status != Status::Open || self.is_code() {
            return None;
        }
        let top = self.list.logical_scroll_top();
        let page = top.item_ix.min(self.page_count().saturating_sub(1));
        let ppt = self.px_per_pt(page).max(0.01);
        let count = self.page_count().max(1);
        Some(ReadingState {
            locator: Locator::Fixed {
                page: page as u32,
                x: 0.0,
                y: f32::from(top.offset_in_item) / ppt,
            },
            zoom: self.zoom,
            rotation: self.rotation,
            progress: if count > 1 {
                page as f32 / (count - 1) as f32
            } else {
                1.0
            },
            // Markdown has no pages to set side by side.
            spread: self.md.is_none().then_some(self.spread),
        })
    }

    /// Save now (tab closing, app quitting). Runs the store call off the UI thread.
    pub fn save_now(&mut self, cx: &mut Context<Self>) {
        if let Some(state) = self.reading_state() {
            let (library, path) = (self.library.clone(), self.path.clone());
            cx.background_spawn(async move { library.save_state(&path, state) })
                .detach();
        }
    }

    /// The tab is closing: hand the document back to the engine (its
    /// memory, helper copies and the file itself). Off the UI thread.
    pub fn release_document(&mut self, cx: &mut Context<Self>) {
        self.closing = true;
        // A save into the PDF closes the document itself (and would open
        // it again afterwards, which `closing` stops).
        if self.markup_saving() {
            self.doc = None;
            return;
        }
        if let Some(doc) = self.doc.take() {
            let engine = self.engine.clone();
            cx.background_spawn(async move { engine.close(doc) })
                .detach();
        }
    }

    /// Save in at most 2 s, once, however much the reader scrolls meanwhile.
    fn schedule_save(&mut self, cx: &mut Context<Self>) {
        if self.save_scheduled {
            return;
        }
        self.save_scheduled = true;
        let timer = cx.background_executor().timer(Duration::from_secs(2));
        cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |this, cx| {
                this.save_scheduled = false;
                this.save_now(cx);
            });
        })
        .detach();
    }

    // ── geometry ──────────────────────────────────────────────────────────

    fn page_size(&self, ix: usize) -> SizePt {
        let s = self
            .info
            .as_ref()
            .and_then(|i| i.page_sizes.get(ix).copied())
            .unwrap_or(SizePt { w: 612.0, h: 792.0 });
        if self.rotation % 180 == 90 {
            SizePt { w: s.h, h: s.w }
        } else {
            s
        }
    }

    /// Page `ix`'s size in points before the reader's rotation (the space
    /// text, links and hits are in).
    fn raw_page_size(&self, ix: usize) -> SizePt {
        self.info
            .as_ref()
            .and_then(|i| i.page_sizes.get(ix).copied())
            .unwrap_or(SizePt { w: 612.0, h: 792.0 })
    }

    /// A comic (CBZ, CBR, CB7, a zip of pictures): its pages may sit closer.
    fn is_comic(&self) -> bool {
        self.info.as_ref().is_some_and(|i| {
            matches!(
                i.format,
                kitab_core::Format::Cbz | kitab_core::Format::Cbr | kitab_core::Format::Cb7
            )
        })
    }

    /// The gap pages should have now: Settings › Reading › Comics for a
    /// comic, `GAP` for the rest.
    fn wanted_page_gap(&self, st: &Style) -> f32 {
        if self.is_comic() {
            f32::from(st.comic_gap.min(crate::settings::COMIC_GAP_MAX))
        } else {
            self.wanted_edge(st)
        }
    }

    /// The space the pages should have from the window's edges now: a
    /// book's own setting (GitHub #71), `GAP` for the rest.
    fn wanted_edge(&self, st: &Style) -> f32 {
        if self.book.is_some() {
            f32::from(st.book_edge.min(crate::settings::BOOK_EDGE_DEFAULT))
        } else {
            GAP
        }
    }

    /// Pages so close (4 px or less) that they read as one strip: no shadow
    /// or rounded corners between them.
    fn seamless(&self) -> bool {
        self.page_gap <= 4.0
    }

    /// Settings › Reading › Fit page fills the window applies now: Fit
    /// page in a document of fixed pages (not a book, which is laid out to
    /// the window already, nor Markdown). Each row is then the view's
    /// height, the page centred in it below `top_inset`, so a page turned
    /// to shows alone (GitHub #80).
    fn fills(&self) -> bool {
        self.fit_page_fills
            && self.zoom == ZoomMode::FitPage
            && self.md.is_none()
            && self.book.is_none()
    }

    /// The height a row has when [`Self::fills`]: the view's.
    fn fill_height(&self) -> f32 {
        if self.viewport.1 > 0.0 {
            self.viewport.1
        } else {
            800.0
        }
    }

    /// The height of the pages in row `ix` as drawn: the taller of the pair.
    fn row_sheet_h(&self, ix: usize) -> f32 {
        let h = |p: usize| self.page_size(p).h * self.px_per_pt(p);
        self.row_partner(ix).map_or(h(ix), |p| h(ix).max(h(p)))
    }

    /// Space above page `ix`'s sheet inside its list item.
    fn sheet_top_pad(&self, ix: usize) -> f32 {
        if self.fills() {
            let room = self.fill_height() - self.top_inset;
            return self.top_inset + ((room - self.row_sheet_h(self.row_lead(ix))) / 2.0).max(0.0);
        }
        if ix == 0 {
            self.edge + self.top_inset
        } else {
            self.page_gap / 2.0
        }
    }

    /// Space below page `ix`'s sheet inside its list item.
    fn sheet_bottom_pad(&self, ix: usize) -> f32 {
        if self.fills() {
            let lead = self.row_lead(ix);
            return (self.fill_height() - self.sheet_top_pad(lead) - self.row_sheet_h(lead))
                .max(0.0);
        }
        self.page_gap / 2.0
    }

    /// Pages side by side now: any document but Markdown. A book (EPUB,
    /// MOBI...) is laid out at half the width for it (`book.rs`).
    pub(super) fn spread_on(&self) -> bool {
        self.spread != Spread::Single && self.md.is_none() && self.info.is_some()
    }

    /// The first page of page `ix`'s row (itself in single-page view).
    pub(crate) fn row_lead(&self, ix: usize) -> usize {
        if !self.spread_on() {
            return ix;
        }
        self.leads().get(ix).map_or(ix, |&lead| lead as usize)
    }

    /// The page beside row lead `lead`, if it has one.
    fn row_partner(&self, lead: usize) -> Option<usize> {
        if !self.spread_on() {
            return None;
        }
        let next = lead + 1;
        (self.leads().get(next).copied() == Some(lead as u32)).then_some(next)
    }

    /// Each page's row lead for the view mode and pages now (`spreads.rs`),
    /// worked out again only when they change.
    fn leads(&self) -> Rc<[u32]> {
        self.rows().0
    }

    /// Page `ix` is a two-page spread standing alone in its row: it's given
    /// the row's whole width, as wide as two pages beside each other.
    fn wide_alone(&self, ix: usize) -> bool {
        self.spread_on() && self.rows().1.get(ix).copied().unwrap_or(false)
    }

    fn rows(&self) -> Rows {
        let sizes = self.info.as_ref().map(|i| &i.page_sizes);
        let key = (
            self.spread,
            self.rotation,
            self.page_count(),
            sizes.map_or(0, |s| s.as_ptr() as usize),
        );
        if let Some((k, rows)) = self.row_leads.borrow().as_ref()
            && *k == key
        {
            return rows.clone();
        }
        let aspects: Vec<f32> = (0..self.page_count())
            .map(|ix| {
                let s = self.page_size(ix);
                s.w / s.h.max(1.0)
            })
            .collect();
        let wide = spreads::wide(&aspects);
        let leads: Rc<[u32]> = spreads::leads(&wide, self.spread).into();
        let rows: Rows = (leads, wide.into());
        *self.row_leads.borrow_mut() = Some((key, rows.clone()));
        rows
    }

    /// The wheel pushes on by `by` px with the end in view: whether the
    /// push is now firm enough to go on (six notches of three lines, or as
    /// far on a touchpad). A pause starts it over. A push starts only with the pages
    /// at rest (`at_rest`), so a flick that reaches the end doesn't go on.
    /// A comic shows how far the push has got (`end_pull_view`).
    fn push_past_end(&mut self, by: f32, at_rest: bool) -> bool {
        const FIRM: f32 = PUSH_FIRM;
        const PAUSE: Duration = PUSH_PAUSE;
        let now = std::time::Instant::now();
        let (mut sum, last) = self.end_push;
        if last.is_none_or(|t| now.duration_since(t) > PAUSE) {
            if !at_rest {
                self.end_push = (0.0, None);
                return false;
            }
            sum = 0.0;
        }
        sum += by;
        if sum >= FIRM {
            self.end_push = (0.0, None);
            return true;
        }
        self.end_push = (sum, Some(now));
        false
    }

    /// How far a push past the end of a comic has got, 0 to 1, while it
    /// goes on: what `end_pull_view` shows. `None` for other files (a push
    /// opens nothing there) and once the push has paused.
    fn end_pull(&self, cx: &App) -> Option<f32> {
        let (sum, last) = self.end_push;
        let live = last.is_some_and(|t| t.elapsed() <= PUSH_PAUSE);
        (live && sum > 0.0 && self.is_comic() && Style::get(cx).next_chapter)
            .then(|| (sum / PUSH_FIRM).clamp(0.0, 1.0))
    }

    /// A pill over the foot of the pages while the wheel pushes past the end
    /// of a comic, filling as the push goes on, so the next chapter doesn't
    /// open unannounced (GitHub #85). It goes when the push pauses.
    fn end_pull_view(&self, st: &Style, cx: &App) -> Option<AnyElement> {
        let pull = self.end_pull(cx)?;
        let bar = if self.status_bar_shown(st) {
            info::BAR_H
        } else {
            0.0
        };
        let dock = st.shows_dock() && st.dock == crate::settings::DockAt::Bottom;
        let bottom = bar + if dock { 92.0 } else { 24.0 };
        Some(
            div()
                .absolute()
                .bottom(px(bottom))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    div()
                        .w(px(260.0))
                        .px(px(14.0))
                        .py(px(9.0))
                        .flex()
                        .flex_col()
                        .gap(px(7.0))
                        .rounded(px(12.0))
                        .bg(st.c(|c| c.raised))
                        .shadow(st.float())
                        .border_1()
                        .border_color(st.c(|c| c.line))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .text_size(px(13.0))
                                .text_color(st.c(|c| c.text))
                                .child(
                                    svg()
                                        .path(icon("chevron-down"))
                                        .size(px(14.0))
                                        .text_color(st.c(|c| c.accent)),
                                )
                                .child(crate::i18n::tr("Keep scrolling for the next chapter")),
                        )
                        .child(
                            div()
                                .h(px(4.0))
                                .w_full()
                                .rounded_full()
                                .bg(st.c(|c| c.hover))
                                .child(
                                    div()
                                        .h_full()
                                        .w(gpui::relative(pull))
                                        .rounded_full()
                                        .bg(st.c(|c| c.accent)),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }

    /// Which side of its spread page `ix` is on: `Some(true)` on the left,
    /// `Some(false)` on the right, `None` when it stands alone.
    fn spread_side(&self, ix: usize) -> Option<bool> {
        if self.md.is_some() {
            return None;
        }
        // Set apart (Settings › Reading): each page a sheet of its own.
        if self.spread_gap > 0.5 {
            return None;
        }
        let lead = self.row_lead(ix);
        self.row_partner(lead)?;
        Some((ix == lead) != self.spread_rtl)
    }

    /// Page `ix` is in a spread whose two pages stand the same height: they
    /// cast one shadow together, so none falls across the spine.
    fn spread_shares_shadow(&self, ix: usize) -> bool {
        if self.spread_side(ix).is_none() {
            return false;
        }
        let lead = self.row_lead(ix);
        let Some(partner) = self.row_partner(lead) else {
            return false;
        };
        let h = |p: usize| self.page_size(p).h * self.px_per_pt(p);
        (h(lead) - h(partner)).abs() < 0.5
    }

    /// Where page `ix`'s sheet was drawn last frame, in window pixels.
    fn sheet_bounds(&self, ix: usize) -> Option<Bounds<Pixels>> {
        let lead = self.row_lead(ix);
        let item = self.list.bounds_for_item(lead)?;
        let s = self.page_size(ix);
        let ppt = self.px_per_pt(ix);
        let (w, h) = (s.w * ppt, s.h * ppt);
        let y = item.origin.y + px(self.sheet_top_pad(lead));
        let x = match self.row_partner(lead) {
            None => item.origin.x + (item.size.width - px(w)) / 2.0,
            Some(partner) => {
                // Two sheets centred together, `spread_gap` apart; the lead on
                // the left (on the right when pages run right to left).
                let width = |p: usize| self.page_size(p).w * self.px_per_pt(p);
                let (lw, pw) = (width(lead), width(partner));
                let gap = self.spread_gap;
                let left = item.origin.x + (item.size.width - px(lw + gap + pw)) / 2.0;
                let first_is_left = !self.spread_rtl;
                let on_left = (ix == lead) == first_is_left;
                if on_left {
                    left
                } else {
                    left + px(if first_is_left { lw } else { pw } + gap)
                }
            }
        };
        // Moved sideways with its row (the row is drawn moved as much).
        let x = x - px(self.row_shift(lead));
        Some(Bounds::new(gpui::point(x, y), gpui::size(px(w), px(h))))
    }

    /// Row `lead`'s width: its page, or both pages of a spread and the gap.
    fn row_width(&self, lead: usize) -> f32 {
        let w = |p: usize| self.page_size(p).w * self.px_per_pt(p);
        match self.row_partner(lead) {
            None => w(lead),
            Some(p) => w(lead) + self.spread_gap + w(p),
        }
    }

    /// How far row `lead` reaches past the window on each side, with a gap
    /// left at its edges (0 when it fits, the usual case).
    fn row_overhang(&self, lead: usize) -> f32 {
        if self.md.is_some() || self.status != Status::Open {
            return 0.0;
        }
        // The noted viewport, not the list's: a row asks while the list is
        // drawing it, and the list's state is borrowed then.
        let view = self.viewport.0;
        if view <= 0.0 {
            return 0.0;
        }
        // Only a page wider than the window moves (fit width can leave it a
        // hair over its margins, which mustn't make the arrows nudge it
        // before turning the page); then a gap is left at its edges.
        let w = self.row_width(lead);
        if w <= view + 0.5 {
            return 0.0;
        }
        (w + 2.0 * self.edge - view) / 2.0
    }

    /// How far row `lead` is drawn moved left (right when negative).
    fn row_shift(&self, lead: usize) -> f32 {
        let o = self.row_overhang(lead);
        self.pan_x.clamp(-o, o)
    }

    /// Move the pages sideways by `dx` pixels (positive shows more of the
    /// right). False when the page in view can't move that way.
    fn pan_by(&mut self, dx: f32, cx: &mut Context<Self>) -> bool {
        let o = self.row_overhang(self.row_lead(self.current_page()));
        let before = self.pan_x.clamp(-o, o);
        let after = (before + dx).clamp(-o, o);
        self.pan_x = after;
        if (after - before).abs() < 0.01 {
            return false;
        }
        self.scrolled = true;
        cx.notify();
        true
    }

    /// The hand is out: the hand tool, or Space held.
    pub fn hand_on(&self) -> bool {
        (self.hand || self.space_hand.is_some()) && self.status == Status::Open
    }

    /// The dock's hand, or Ctrl+K › Hand tool.
    pub(super) fn toggle_hand(&mut self, cx: &mut Context<Self>) {
        self.hand = !self.hand;
        self.hand_drag = None;
        cx.notify();
    }

    /// The pointer's cursor over the pages while the hand is out.
    fn hand_cursor(&self) -> gpui::CursorStyle {
        if self.hand_drag.is_some() {
            gpui::CursorStyle::ClosedHand
        } else {
            gpui::CursorStyle::OpenHand
        }
    }

    /// Space or Page Down: down a screen, or on to the next file at the end.
    fn screen_down(&mut self, cx: &mut Context<Self>) {
        if self.at_end() {
            cx.emit(ReaderEvent::PastEnd);
        } else if self.fills() {
            // A screen is a page.
            self.wheel_turn(true, cx);
        } else {
            self.glide_by(self.viewport.1 * 0.9, cx)
        }
    }

    /// Page `ix`'s size in points as shown (rotation applied).
    pub fn page_size_pt(&self, ix: usize) -> SizePt {
        self.page_size(ix)
    }

    /// Logical pixels per point for page `ix` in the current zoom mode. Fit modes
    /// fit each page on its own, so mixed sizes keep their shape (PLAN.md §3.3).
    fn px_per_pt(&self, ix: usize) -> f32 {
        if self.md.is_some() {
            return self.md_scale() * PX_PER_PT_AT_100;
        }
        let s = self.page_size(ix);
        let (vw, vh) = self.viewport;
        let (vw, vh) = (
            if vw > 0.0 { vw } else { 1000.0 },
            if vh > 0.0 { vh } else { 800.0 },
        );
        // Side by side, each page gets half the width; a two-page spread
        // standing alone gets the whole of it.
        let across = if self.spread_on() && !self.wide_alone(ix) {
            2.0
        } else {
            1.0
        };
        // Filling the window, no space is kept round the pages.
        let (edge, top) = if self.fills() {
            (0.0, self.top_inset)
        } else {
            (self.edge, 0.0)
        };
        let fit_w = ((vw - 2.0 * edge - (across - 1.0) * self.spread_gap) / across).max(80.0)
            / s.w.max(1.0);
        let fit_h = ((vh - 2.0 * edge - top).max(80.0)) / s.h.max(1.0);
        match self.zoom {
            ZoomMode::FitWidth => fit_w,
            ZoomMode::FitPage => fit_w.min(fit_h),
            ZoomMode::ActualSize => PX_PER_PT_AT_100,
            ZoomMode::Custom(z) => z * PX_PER_PT_AT_100,
        }
    }

    /// Re-measure every page (zoom, rotation or viewport changed), keeping the reading position.
    fn relayout(&mut self, cx: &mut Context<Self>) {
        let top = self.list.logical_scroll_top();
        let page = self
            .row_lead(top.item_ix)
            .min(self.page_count().saturating_sub(1));
        let before = self.page_size(page).h * self.px_per_pt(page) + self.page_gap;
        // Filling the window, the page in view shows whole.
        let fraction = if before > 0.0 && !self.fills() {
            f32::from(top.offset_in_item) / before
        } else {
            0.0
        };
        // Only a new scale or rotation makes queued renders stale. A taller
        // or shorter view, or the title bar settling at start-up, keeps them
        // (each page was otherwise rendered twice or three times on open).
        let sig = (
            (self.px_per_pt(page) * 1000.0).round() as i64,
            self.rotation,
        );
        if self.layout_sig != Some(sig) {
            if self.layout_sig.is_some() {
                self.zoomed_at = Some(std::time::Instant::now());
            }
            self.layout_sig = Some(sig);
            self.generation += 1;
            if let Some(doc) = self.doc {
                let (engine, generation) = (self.engine.clone(), self.generation);
                cx.background_spawn(async move { engine.set_generation(doc, generation) })
                    .detach();
            }
            self.pending.clear();
        }
        self.list.reset(self.page_count());
        let after = self.page_size(page).h * self.px_per_pt(page) + self.page_gap;
        self.list.scroll_to(ListOffset {
            item_ix: page,
            offset_in_item: px(fraction * after),
        });
        cx.notify();
    }

    fn set_zoom(&mut self, zoom: ZoomMode, cx: &mut Context<Self>) {
        self.set_zoom_at(zoom, None, cx);
    }

    /// How tall row `ix` is drawn at the current zoom: nothing for the second
    /// page of a spread, which sits beside its lead.
    fn row_px(&self, ix: usize) -> f32 {
        if self.row_lead(ix) != ix {
            return 0.0;
        }
        if self.fills() {
            return self.sheet_top_pad(ix) + self.row_sheet_h(ix) + self.sheet_bottom_pad(ix);
        }
        self.page_size(ix).h * self.px_per_pt(ix) + self.page_gap
    }

    /// The spot `y` pixels below the top of the view: a row and how far
    /// down it (0 to 1), which stays the same spot at any zoom.
    fn spot_at(&self, y: f32) -> (usize, f32) {
        let n = self.page_count();
        if n == 0 {
            return (0, 0.0);
        }
        let top = self.list.logical_scroll_top();
        let mut ix = top.item_ix.min(n - 1);
        let mut left = f32::from(top.offset_in_item) + y.max(0.0);
        loop {
            let h = self.row_px(ix);
            if left < h {
                return (ix, left / h);
            }
            if ix + 1 == n {
                return (ix, 1.0);
            }
            left -= h;
            ix += 1;
        }
    }

    /// Scroll so that `spot` (from [`Self::spot_at`]) is `y` pixels below
    /// the top of the view.
    fn put_spot_at(&mut self, (ix, down): (usize, f32), y: f32) {
        let mut ix = ix.min(self.page_count().saturating_sub(1));
        let mut offset = down * self.row_px(ix) - y.max(0.0);
        while offset < 0.0 && ix > 0 {
            ix -= 1;
            offset += self.row_px(ix);
        }
        self.list.scroll_to(ListOffset {
            item_ix: ix,
            offset_in_item: px(offset.max(0.0)),
        });
    }

    /// Zoom, keeping the part of the page under `at` (the pointer, for
    /// Ctrl+wheel and a pinch) where it is; without one, the part in the
    /// middle of the window (GitHub #29: the pages used to slide away).
    fn set_zoom_at(&mut self, zoom: ZoomMode, at: Option<Point<Pixels>>, cx: &mut Context<Self>) {
        if self.is_book() {
            // Actual size (Ctrl+0) puts the text size back; a book page
            // otherwise always fits the width.
            if zoom == ZoomMode::ActualSize {
                cx.emit(ReaderEvent::BookText(crate::settings::BOOK_TEXT_DEFAULT));
            }
            return;
        }
        // Where the spot to keep is: across from the middle, and down from
        // the top of the view.
        let view = self.list.viewport_bounds();
        let (across, down) = match at {
            Some(p) if view.contains(&p) => (
                f32::from(p.x - view.origin.x) - f32::from(view.size.width) / 2.0,
                f32::from(p.y - view.origin.y),
            ),
            _ => (0.0, f32::from(view.size.height) / 2.0),
        };
        let spot = self.spot_at(down);
        let page = self.current_page();
        let before = self.px_per_pt(page);
        let pan = self.row_shift(self.row_lead(page));
        self.zoom = zoom;
        let after = self.px_per_pt(page);
        if before > 0.0 {
            self.pan_x = (pan + across) * (after / before) - across;
        }
        self.relayout(cx);
        self.put_spot_at(spot, down);
        self.schedule_save(cx);
    }

    /// A pinch (touch screen or touchpad): zoom by `factor`, continuously.
    /// The pages on screen stretch as the fingers move; the sharp ones are
    /// drawn once the pinch has been still for a moment.
    fn pinch_zoom(&mut self, factor: f32, at: Option<Point<Pixels>>, cx: &mut Context<Self>) {
        // A book's page always fits the window (its zoom is the text size).
        if self.is_book() || !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let current = self.px_per_pt(self.current_page()) / PX_PER_PT_AT_100;
        let next = (current * factor).clamp(ZOOM_STEPS[0], ZOOM_STEPS[ZOOM_STEPS.len() - 1]);
        if (next - current).abs() < 0.0005 {
            return;
        }
        self.pinch_until = Some(std::time::Instant::now() + PINCH_SETTLE);
        self.pinch_serial += 1;
        let serial = self.pinch_serial;
        self.set_zoom_at(ZoomMode::Custom(next), at, cx);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PINCH_SETTLE).await;
            let _ = this.update(cx, |r, cx| {
                if r.pinch_serial == serial {
                    r.pinch_until = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn step_zoom(&mut self, up: bool, at: Option<Point<Pixels>>, cx: &mut Context<Self>) {
        // A text or data file in the editor: zoom is its text size.
        if self.is_code() {
            cx.emit(ReaderEvent::TextSize(if up { 1.0 } else { -1.0 }));
            return;
        }
        // In a book, zoom is the text size: the page always fits the window.
        if self.is_book() {
            self.step_book_text(up, cx);
            return;
        }
        let current = self.px_per_pt(self.current_page()) / PX_PER_PT_AT_100;
        let next = if up {
            ZOOM_STEPS
                .iter()
                .copied()
                .find(|z| *z > current + 0.005)
                .unwrap_or(6.4)
        } else {
            ZOOM_STEPS
                .iter()
                .rev()
                .copied()
                .find(|z| *z < current - 0.005)
                .unwrap_or(0.1)
        };
        self.set_zoom_at(ZoomMode::Custom(next), at, cx);
    }

    fn go_to_page(&mut self, page: usize, cx: &mut Context<Self>) {
        let page = page.min(self.page_count().saturating_sub(1));
        self.list.scroll_to(ListOffset {
            item_ix: self.row_lead(page),
            offset_in_item: px(0.0),
        });
        cx.notify();
    }

    /// Go to `page` and remember where the reader was, for Alt+Left.
    pub fn jump(&mut self, page: usize, cx: &mut Context<Self>) {
        let page = page.min(self.page_count().saturating_sub(1));
        let here = self.current_page();
        if here != page {
            self.back.push(here);
            if self.back.len() > HISTORY_MAX {
                self.back.remove(0);
            }
            self.forward.clear();
        }
        self.go_to_page(page, cx);
    }

    pub fn jump_to(&mut self, page: u32, cx: &mut Context<Self>) {
        self.jump(page as usize, cx);
    }

    /// Show `page` now, or as soon as the document is open and laid out.
    pub fn show_page(&mut self, page: u32, cx: &mut Context<Self>) {
        if self.status == Status::Open && self.viewport.0 > 0.0 {
            self.jump(page as usize, cx);
        } else {
            self.pending_page = Some(page);
            self.restore = None;
        }
        cx.notify();
    }

    /// Keep the document's text for library search, a little after it
    /// opens and off the UI thread; skipped when the file hasn't changed
    /// since it was last read.
    fn index_text_later(&mut self, cx: &mut Context<Self>) {
        let (engine, library, path) =
            (self.engine.clone(), self.library.clone(), self.path.clone());
        let doc = self.doc;
        let pages = self.page_count().min(5_000) as u32;
        let source = self.md.as_ref().map(|m| m.source.to_string());
        cx.spawn(async move |_, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(3))
                .await;
            cx.background_spawn(async move {
                let mtime = std::fs::metadata(&path)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_millis() as i64);
                if !library.needs_text(&path, mtime) {
                    return;
                }
                let texts: Vec<String> = match (source, doc) {
                    (Some(src), _) => vec![src],
                    (None, Some(doc)) => {
                        let mut out = Vec::with_capacity(pages as usize);
                        for p in 0..pages {
                            // Pages being drawn go first: wait while there
                            // are any (a second at most, so a long scroll
                            // can't hold the index back for ever).
                            for _ in 0..40 {
                                if !engine.rendering() {
                                    break;
                                }
                                std::thread::sleep(std::time::Duration::from_millis(25));
                            }
                            match engine.page_text(doc, p) {
                                Some(t) => out.push(t),
                                // Closed while reading it (the first page
                                // no longer answers either): next time.
                                None if p > 0 && engine.page_text(doc, 0).is_none() => return,
                                // One page that can't be read keeps the
                                // rest of the book searchable.
                                None => out.push(String::new()),
                            }
                        }
                        out
                    }
                    (None, None) => return,
                };
                library.index_text(&path, mtime, texts);
            })
            .await;
        })
        .detach();
    }

    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    pub fn history(&mut self, back: bool, cx: &mut Context<Self>) {
        self.back_hint = None;
        let here = self.current_page();
        let (from, to) = if back {
            (&mut self.back, &mut self.forward)
        } else {
            (&mut self.forward, &mut self.back)
        };
        if let Some(page) = from.pop() {
            to.push(here);
            self.go_to_page(page, cx);
        }
    }

    pub fn zoom_step(&mut self, zoom_in: bool, cx: &mut Context<Self>) {
        self.step_zoom(zoom_in, None, cx);
    }

    pub fn set_zoom_mode(&mut self, mode: ZoomMode, cx: &mut Context<Self>) {
        self.set_zoom(mode, cx);
    }

    pub fn rotate(&mut self, clockwise: bool, cx: &mut Context<Self>) {
        self.rotation = (self.rotation + if clockwise { 90 } else { 270 }) % 360;
        self.cache.clear();
        self.relayout(cx);
        self.schedule_save(cx);
    }

    /// Right or left arrow: next or previous page, the other way round in a
    /// book whose pages advance right to left (MANIFEST 04).
    /// Settings › Reading › Mouse wheel turns whole pages (GitHub #72): a
    /// notch first shows the rest of a page taller than the window, then
    /// the next page (or pair) from its top; back, the same the other way.
    /// Past the last page the wheel's push on to the next chapter decides.
    fn wheel_turn(&mut self, forward: bool, cx: &mut Context<Self>) {
        let view = self.list.viewport_bounds();
        let (lo, hi) = (view.top() + px(self.top_inset), view.bottom());
        let screen = (hi - lo) * 0.9;
        // Notches close together go on from where the last one sent the
        // pages: the list hasn't been laid out there yet.
        let recent = self
            .track_wheel_to
            .filter(|(_, at)| at.elapsed() < Duration::from_millis(400))
            .map(|(p, _)| p);
        let lead = self.row_lead(recent.unwrap_or_else(|| self.current_page()));
        if recent.is_none()
            && let Some(b) = self.list.bounds_for_item(lead)
        {
            if forward && b.bottom() > hi + px(1.0) {
                self.glide_by(f32::from((b.bottom() - hi).min(screen)), cx);
                return;
            }
            if !forward && b.top() < lo - px(1.0) {
                self.glide_by(-f32::from((lo - b.top()).min(screen)), cx);
                return;
            }
        }
        let last = self.page_count().saturating_sub(1);
        let to = if forward {
            let end = self.row_partner(lead).unwrap_or(lead);
            if end >= last {
                return;
            }
            end + 1
        } else if lead == 0 {
            return;
        } else {
            self.row_lead(lead - 1)
        };
        self.track_wheel_to = Some((to, std::time::Instant::now()));
        self.go_to_page(to, cx);
    }

    /// Settings › Reading › Click the page edges (GitHub #72) applies to
    /// this document.
    fn zones_on(&self, cx: &gpui::App) -> bool {
        match Style::get(cx).page_zones {
            crate::settings::PageZones::Off => false,
            crate::settings::PageZones::Comics => self.info.as_ref().is_some_and(|i| {
                matches!(
                    i.format,
                    kitab_core::Format::Cbz | kitab_core::Format::Cbr | kitab_core::Format::Cb7
                )
            }),
            crate::settings::PageZones::All => self.md.is_none(),
        }
    }

    /// A plain click on the pages, with the page edges on: the left or
    /// right third turns the page as the arrow keys do (so right to left
    /// in manga), the middle shows or hides everything around the page.
    fn zone_turn(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let view = self.list.viewport_bounds();
        let w = f32::from(view.size.width);
        if w <= 0.0 {
            return;
        }
        let f = f32::from(at.x - view.origin.x) / w;
        if f < 1.0 / 3.0 {
            self.page_arrow(false, cx);
        } else if f > 2.0 / 3.0 {
            self.page_arrow(true, cx);
        } else {
            window.dispatch_action(Box::new(ToggleMinimal), cx);
        }
    }

    fn page_arrow(&mut self, right: bool, cx: &mut Context<Self>) {
        // A page wider than the window moves sideways first, as in other
        // readers; at its edge the arrow turns the page as usual.
        if self.pan_by(if right { 60.0 } else { -60.0 }, cx) {
            return;
        }
        if page_arrow_goes_forward(right, self.right_to_left(cx)) {
            if self.at_end() {
                cx.emit(ReaderEvent::PastEnd);
                return;
            }
            self.next_page(cx);
        } else {
            self.prev_page(cx);
        }
    }

    /// Pages advance right to left: the book says so (its package
    /// document), or it's a comic and Settings reads comics as manga.
    /// The page colour for this document: none for books and Markdown
    /// (they take the theme's colours as they lay out).
    pub(crate) fn page_tint(&self, cx: &gpui::App) -> Option<tint::Tint> {
        if self.md.is_some() || self.info.as_ref().is_some_and(|i| i.reflowable) {
            return None;
        }
        let st = Style::get(cx);
        let rgb = |c: kitab_theme::Rgba| {
            let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            [q(c.r), q(c.g), q(c.b)]
        };
        let custom = kitab_theme::markup::parse_hex(&st.page_colour_custom)
            .or_else(|| kitab_theme::markup::parse_hex(crate::settings::PAGE_COLOUR_CUSTOM))
            .map_or([255; 3], |(r, g, b)| [r, g, b]);
        tint::Tint::from_setting(
            st.page_colour,
            rgb(st.theme.colors.page),
            rgb(st.theme.colors.read),
            custom,
        )
    }

    /// What is done to this document's rendered pages: its page colour, and
    /// Settings › Reading › Sharper text for PDFs and XPS (comics, DjVu and
    /// pictures are pictures: they stay as drawn).
    pub(crate) fn page_look(&self, cx: &gpui::App) -> tint::Look {
        let text_pages = self
            .info
            .as_ref()
            .is_some_and(|i| matches!(i.format, kitab_core::Format::Pdf | kitab_core::Format::Xps));
        tint::Look {
            tint: self.page_tint(cx),
            darken: text_pages && self.md.is_none() && Style::get(cx).darker_text,
        }
    }

    /// The sheet's colour before its picture arrives: white, or what the
    /// page colour makes of white (no white flash in Dark or Soft grey).
    pub(crate) fn paper(&self, cx: &gpui::App) -> gpui::Hsla {
        self.page_tint(cx)
            .map_or_else(gpui::white, |t| t.paper().into())
    }

    /// The settings this frame started with (see `frame_style`).
    pub(super) fn shared_style(&self, cx: &gpui::App) -> std::rc::Rc<Style> {
        self.frame_style
            .clone()
            .unwrap_or_else(|| std::rc::Rc::new(Style::get(cx).clone()))
    }

    pub fn right_to_left(&self, cx: &gpui::App) -> bool {
        self.info.as_ref().is_some_and(|i| {
            i.right_to_left
                || (Style::get(cx).comic_rtl
                    && matches!(
                        i.format,
                        kitab_core::Format::Cbz | kitab_core::Format::Cbr | kitab_core::Format::Cb7
                    ))
        })
    }

    pub fn next_page(&mut self, cx: &mut Context<Self>) {
        // Side by side: the next pair.
        let lead = self.row_lead(self.current_page());
        let last = self.row_partner(lead).unwrap_or(lead);
        self.go_to_page(last + 1, cx);
    }

    pub fn prev_page(&mut self, cx: &mut Context<Self>) {
        let lead = self.row_lead(self.current_page());
        self.go_to_page(self.row_lead(lead.saturating_sub(1)), cx);
    }

    /// Ctrl+6 / Ctrl+7 / Ctrl+8: one page across, two, or a book's spreads.
    pub fn set_spread(&mut self, spread: Spread, cx: &mut Context<Self>) {
        // Markdown flows to fit the window: say so, rather than doing
        // nothing (the keys and the palette reached here silently).
        if self.status == Status::Open && !self.can_spread() {
            cx.emit(ReaderEvent::Note(
                "Markdown flows to fit the window, one page across. Two pages and book view are for PDFs, books and comics.".into(),
            ));
            return;
        }
        if self.spread == spread {
            return;
        }
        self.spread = spread;
        if self.md.is_none() && self.info.is_some() {
            // A book is laid out again at its new page width, at once.
            self.book_now();
            self.relayout(cx);
            // Kept with the document, to open this way again (GitHub #68).
            self.schedule_save(cx);
        }
    }

    pub fn spread(&self) -> Spread {
        self.spread
    }

    /// Whether pages can go side by side here (all but Markdown).
    pub fn can_spread(&self) -> bool {
        self.status == Status::Open && self.md.is_none() && self.info.is_some()
    }

    // ── page field ──

    /// Start typing a page number (Ctrl+G, or a click on the number).
    pub fn edit_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // In the editor (a text or data file, or Markdown being edited):
        // Go to line.
        if self.md.as_ref().is_some_and(|m| m.edit.is_some()) {
            cx.emit(ReaderEvent::GoToLine);
            return;
        }
        if self.status != Status::Open || self.md.is_some() {
            return;
        }
        self.page_edit = Some(String::new());
        window.focus(&self.page_focus);
        cx.notify();
    }

    fn confirm_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let labels = self.labels(Style::get(cx)).map(<[String]>::to_vec);
        if let Some(text) = self.page_edit.take()
            && let Some(n) = parse_label(&text, labels.as_deref())
                .or_else(|| parse_page(&text, self.page_count()))
        {
            self.jump(n, cx);
        }
        window.focus(&self.focus);
        cx.notify();
    }

    fn cancel_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.page_edit = None;
        window.focus(&self.focus);
        cx.notify();
    }

    fn on_key_page(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let st_labels = self.labels(Style::get(cx)).is_some();
        let Some(text) = self.page_edit.as_mut() else {
            return;
        };
        let k = &e.keystroke;
        if k.key == "backspace" {
            text.pop();
        } else if let Some(ch) = k.key_char.as_ref() {
            // With page labels, letters too ("iv", "A-3").
            let labels = st_labels;
            let ok = ch.chars().all(|c| {
                c.is_ascii_digit() || (labels && (c.is_alphanumeric() || "-. ".contains(c)))
            });
            if !k.modifiers.control && !k.modifiers.alt && ok && text.len() < 16 {
                text.push_str(ch);
            }
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// Scrubber: go to the page under window x `x`.
    /// The wheel over the page track: it turns the track like a slider, up
    /// (or right) moving on, a page a notch (a screen in Markdown, like its
    /// steppers). Not the way the page scrolls: the track is a dial, not
    /// the page, unless Settings › Reading › Wheel over the page track says
    /// Like the page (up goes back). A long document moves about 1 % of its
    /// pages a notch, so the track covers ground faster than the page
    /// does. A touchpad's fine steps add up to one; a tilting wheel or
    /// Shift+wheel counts too (right always moves on).
    /// A notch of the wheel over the page with Speed up on long scrolls
    /// on: how much further it goes for how long the wheel has been turning
    /// the same way without a pause.
    fn wheel_run_speed(&mut self, up: bool) -> f32 {
        let now = std::time::Instant::now();
        let start = match self.wheel_run {
            Some((start, last, way)) if way == up && now - last < WHEEL_RUN_GAP => start,
            _ => now,
        };
        self.wheel_run = Some((start, now, up));
        wheel_run_factor((now - start).as_secs_f32())
    }

    /// The wheel over the dock's zoom buttons: a zoom step a notch (a
    /// touchpad's fine steps add up to one), up zooming in.
    pub(super) fn wheel_dock_zoom(
        &mut self,
        e: &ScrollWheelEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        let steps = match e.delta {
            gpui::ScrollDelta::Lines(l) => {
                self.dock_zoom_acc = 0.0;
                let y = if l.y.abs() >= l.x.abs() { l.y } else { l.x };
                y.signum() as i32 * i32::from(y != 0.0)
            }
            gpui::ScrollDelta::Pixels(p) => {
                self.dock_zoom_acc += f32::from(p.y);
                let n = (self.dock_zoom_acc / TRACK_WHEEL_STEP).trunc();
                self.dock_zoom_acc -= n * TRACK_WHEEL_STEP;
                n as i32
            }
        };
        if steps == 0 {
            return;
        }
        window.focus(&self.focus);
        for _ in 0..steps.unsigned_abs() {
            if steps > 0 {
                window.dispatch_action(Box::new(ZoomIn), cx);
            } else {
                window.dispatch_action(Box::new(ZoomOut), cx);
            }
        }
    }

    fn wheel_track(&mut self, e: &ScrollWheelEvent, cx: &mut Context<Self>) {
        let flip = if Style::get(cx).track_wheel_like_page {
            -1.0
        } else {
            1.0
        };
        let steps = match e.delta {
            gpui::ScrollDelta::Lines(l) => {
                self.track_wheel_acc = 0.0;
                let y = if l.y.abs() >= l.x.abs() {
                    l.y * flip
                } else {
                    l.x
                };
                y.signum() as i32 * i32::from(y != 0.0)
            }
            gpui::ScrollDelta::Pixels(p) => {
                let (x, y) = (f32::from(p.x), f32::from(p.y));
                self.track_wheel_acc += if y.abs() >= x.abs() { y * flip } else { x };
                let n = (self.track_wheel_acc / TRACK_WHEEL_STEP).trunc();
                self.track_wheel_acc -= n * TRACK_WHEEL_STEP;
                n as i32
            }
        };
        for _ in 0..steps.unsigned_abs() {
            if self.md.is_some() {
                let screen = self.viewport.1 * 0.9;
                self.glide_by(if steps > 0 { screen } else { -screen }, cx);
            } else {
                let base = match self.track_wheel_to {
                    Some((p, at)) if at.elapsed() < Duration::from_millis(700) => p,
                    _ => self.current_page(),
                };
                // Side by side, a pair at a time (as Next page goes).
                let lead = self.row_lead(base);
                let last = self.page_count().saturating_sub(1);
                let stride = track_notch_pages(self.page_count());
                let to = if steps > 0 {
                    let end = self.row_partner(lead).unwrap_or(lead);
                    self.row_lead((end + stride).min(last))
                } else {
                    self.row_lead(lead.saturating_sub(stride))
                };
                self.track_wheel_to = Some((to, std::time::Instant::now()));
                if to != base {
                    self.go_to_page(to, cx);
                }
            }
        }
    }

    fn seek_x(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let Some(b) = self.track.get() else { return };
        let w = f32::from(b.size.width).max(1.0);
        let f = (f32::from(x - b.origin.x) / w).clamp(0.0, 1.0);
        self.scroll_to_fraction(f, cx);
    }

    /// Scroll by `dy` pixels (down is positive): gliding there over a few
    /// frames when Settings › Reading › Smooth scrolling is on, at once
    /// otherwise. More turns of the wheel while it glides add up.
    fn glide_by(&mut self, dy: f32, cx: &mut Context<Self>) {
        let st = Style::get(cx);
        if st.smooth_scroll && st.animations {
            // Its first step, on the very next frame, covers one frame.
            let glide = self.glide.get_or_insert(Glide {
                left: 0.0,
                speed: 0.0,
                at: None,
            });
            glide.left += dy;
        } else {
            self.list.scroll_by(px(dy));
        }
        self.scrolled = true;
        cx.notify();
    }

    /// One frame of smooth scrolling: cover a share of what is left that
    /// depends only on the time gone by (the same glide at 60 and 144 Hz),
    /// fast at first and easing out; about 250 ms in all. The time is
    /// counted in the screen's frames ([`GlidePace`]).
    fn glide_step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(glide) = self.glide.as_mut() else {
            return;
        };
        let now = std::time::Instant::now();
        let mut pace = GlidePace::shared();
        let dt = pace.step_time(glide.at.map(|at| (now - at).as_secs_f32()));
        pace.share();
        glide.at = Some(now);
        let (mut step, left, speed) = spring_step(glide.left, glide.speed, dt);
        glide.left = left;
        glide.speed = speed;
        // The last fraction of a pixel, once it has all but stopped.
        let done = left.abs() < 0.5 && speed.abs() < 60.0;
        if done {
            step += left;
        }
        self.list.scroll_by(px(step));
        if done {
            self.glide = None;
        } else if Style::get(cx).scroll_60hz {
            // Settings › Reading: 60 steps a second, to save CPU.
            self.glide_next_frame(cx);
        } else {
            window.request_animation_frame();
        }
    }

    /// The glide's next step, a 60 Hz frame from now (Settings › Reading ›
    /// Glide at 60 frames a second): on a 120 to 165 Hz screen that redraws
    /// the window a third as often, for a glide that covers the same distance
    /// in the same time.
    fn glide_next_frame(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.glide_tick, true) {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(GLIDE_FRAME).await;
            let _ = this.update(cx, |r, cx| {
                r.glide_tick = false;
                cx.notify();
            });
        })
        .detach();
    }

    /// Start middle-click scrolling at `at`, or end it. It moves a little
    /// at every frame the screen shows ([`Reader::autoscroll_step`]).
    fn toggle_autoscroll(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        if self.autoscroll.take().is_none() {
            self.autoscroll = Some(crate::autoscroll::AutoScroll::new(at));
        }
        cx.notify();
    }

    /// One frame of middle-click scrolling: as far as its speed covers in
    /// the screen's frames since the last one ([`GlidePace`]). It used to
    /// move on a 16 ms timer, which Windows fires at 16 or 31 ms: jumps of
    /// up to 60 px at an uneven beat, a judder on a fast screen.
    fn autoscroll_step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(a) = self.autoscroll.as_mut() else {
            return;
        };
        let now = std::time::Instant::now();
        let (speed, speed_x) = (a.step(), a.step_x());
        if speed == 0.0 && speed_x == 0.0 {
            // At the mark: still until the pointer moves (which draws a
            // frame), so no frames are drawn for nothing.
            a.last = None;
            return;
        }
        let mut pace = GlidePace::shared();
        let dt = pace.step_time(a.last.map(|at| (now - at).as_secs_f32()));
        pace.share();
        a.last = Some(now);
        let k = dt / crate::autoscroll::STEP_TIME;
        // A data or text file: its editor moves, not the page list.
        if let Some(edit) = self
            .md
            .as_ref()
            .and_then(|m| m.edit.as_ref())
            .filter(|e| e.lang.is_some())
        {
            edit.scroll_by(speed * k, speed_x * k);
        } else if speed != 0.0 {
            self.list.scroll_by(px(speed * k));
            self.scrolled = true;
        }
        if speed_x != 0.0 && !self.is_code() {
            self.pan_by(speed_x * k, cx);
        }
        if Style::get(cx).scroll_60hz {
            self.glide_next_frame(cx);
        } else {
            window.request_animation_frame();
        }
    }

    /// The open document, once it has opened (Save page as image).
    pub fn doc_handle(&self) -> Option<DocHandle> {
        self.doc
    }

    /// The password that opened the document, for tools that reopen the file.
    pub fn unlock(&self) -> Option<String> {
        self.unlock.clone()
    }

    /// A Markdown document (blocks, not pages).
    /// Scroll the Pages pane to the current page next time it shows.
    pub fn reveal_in_pages(&mut self) {
        self.pages.reveal = true;
    }

    /// What printing needs: the open document and its page sizes, or why
    /// this tab can't print.
    pub fn print_source(&self) -> Result<(DocHandle, Vec<SizePt>), &'static str> {
        if self.md.is_some() {
            // Laid out on paper first (Workspace::prepare_md_print).
            return Err("Markdown is laid out for paper before it prints.");
        }
        let (Some(doc), Some(info)) = (self.doc, self.info.as_ref()) else {
            return Err("The document isn't open yet.");
        };
        if self.status != Status::Open {
            return Err("The document isn't open yet.");
        }
        if !info.permissions.print {
            return Err("This PDF's owner doesn't allow printing it.");
        }
        let sizes = (0..self.page_count())
            .map(|i| self.page_size_pt(i))
            .collect();
        Ok((doc, sizes))
    }

    /// The parsed Markdown, for printing.
    pub fn markdown_doc(&self) -> Option<std::sync::Arc<kitab_md::MdDoc>> {
        self.md.as_ref().map(|m| m.doc.clone())
    }

    pub fn is_markdown(&self) -> bool {
        self.md.is_some()
    }

    /// The document has opened (its facts are in): tools can work on it.
    /// The facts alone aren't enough: a tab coming back from the last
    /// session can show them before the file itself is open.
    pub fn info_ready(&self) -> bool {
        self.info.is_some() && self.doc.is_some() && self.status == Status::Open
    }

    pub fn is_pdf(&self) -> bool {
        self.info
            .as_ref()
            .is_some_and(|i| i.format == kitab_core::Format::Pdf)
    }

    /// A PDF's lock: whether it has a password (or an owner's lock), and
    /// whether its owner restricts what this unlock may do. `None` for other
    /// formats.
    pub fn lock_state(&self) -> Option<(bool, bool)> {
        let i = self
            .info
            .as_ref()
            .filter(|i| i.format == kitab_core::Format::Pdf)?;
        let p = &i.permissions;
        let full = p.print && p.copy && p.annotate && p.fill_forms && p.modify && p.assemble;
        Some((i.encryption.is_some(), !full))
    }

    /// Save one page as PNG (at `dpi`), plain text or a one-page PDF, at `out`.
    /// `done` gets an error message or `None`.
    pub fn save_page(
        &self,
        page: usize,
        kind: PageExport,
        dpi: f32,
        out: PathBuf,
        cx: &mut Context<Self>,
        done: impl FnOnce(Result<PathBuf, String>, &mut App) + 'static,
    ) {
        let Some(doc) = self.doc else { return };
        let engine = self.engine.clone();
        let (src, unlock, rotation, generation) = (
            self.path.clone(),
            self.unlock.clone(),
            self.rotation,
            self.generation,
        );
        cx.spawn(async move |_, cx| {
            let result = cx
                .background_spawn(async move {
                    match kind {
                        PageExport::Image => {
                            let req = RenderRequest {
                                page: page as u32,
                                scale: dpi.clamp(36.0, 600.0) / 72.0,
                                rotation,
                                tile: None,
                                generation,
                            };
                            let bmp = engine
                                .render(doc, req)?
                                .ok_or("the page changed while saving; try again")?;
                            let png = png_from_bgra(bmp.width, bmp.height, bmp.bgra)
                                .ok_or("could not encode the image")?;
                            std::fs::write(&out, png)
                                .map_err(|e| format!("could not save: {e}"))?;
                        }
                        PageExport::Text => {
                            let text = engine.page_text(doc, page as u32).unwrap_or_default();
                            if text.trim().is_empty() {
                                return Err(
                                    "this page has no text (it may be a scanned image)".to_string()
                                );
                            }
                            std::fs::write(&out, text)
                                .map_err(|e| format!("could not save: {e}"))?;
                        }
                        PageExport::Pdf => {
                            engine.extract_pages(&src, unlock.as_deref(), &[page as u32], &out)?
                        }
                    }
                    Ok(out)
                })
                .await;
            let _ = cx.update(|cx| done(result, cx));
        })
        .detach();
    }

    // ── copy ──

    /// Copy one page's text to the clipboard (worked out off the UI thread).
    pub fn copy_page_text(&self, page: usize, cx: &mut Context<Self>) {
        if let Some(text) = self.md_block_text(page) {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
            return;
        }
        let Some(doc) = self.doc.filter(|_| self.may_copy()) else {
            return;
        };
        let engine = self.engine.clone();
        cx.spawn(async move |_, cx| {
            let text = cx
                .background_spawn(async move { engine.page_text(doc, page as u32) })
                .await;
            if let Some(text) = text.filter(|t| !t.trim().is_empty()) {
                let _ =
                    cx.update(|cx| cx.write_to_clipboard(gpui::ClipboardItem::new_string(text)));
            }
        })
        .detach();
    }

    /// Copy one page as a PNG at 150 dpi.
    pub fn copy_page_image(&self, page: usize, cx: &mut Context<Self>) {
        let Some(doc) = self.doc else { return };
        let engine = self.engine.clone();
        let req = RenderRequest {
            page: page as u32,
            scale: EXPORT_DPI / 72.0,
            rotation: self.rotation,
            tile: None,
            generation: self.generation,
        };
        cx.spawn(async move |_, cx| {
            let png = cx
                .background_spawn(async move {
                    let bmp = engine.render(doc, req).ok().flatten()?;
                    png_from_bgra(bmp.width, bmp.height, bmp.bgra)
                })
                .await;
            if let Some(png) = png {
                let image = gpui::Image::from_bytes(gpui::ImageFormat::Png, png);
                let _ =
                    cx.update(|cx| cx.write_to_clipboard(gpui::ClipboardItem::new_image(&image)));
            }
        })
        .detach();
    }

    // ── rendering ─────────────────────────────────────────────────────────

    fn request(&mut self, ix: usize, key: PageKey, scale: f32, cx: &mut Context<Self>) {
        self.request_as(ix, key, scale, false, cx)
    }

    /// `quick`: a soft preview (its time feeds the preview average).
    fn request_as(
        &mut self,
        ix: usize,
        key: PageKey,
        scale: f32,
        quick: bool,
        cx: &mut Context<Self>,
    ) {
        self.request_for(ix, key, scale, RenderFor::Page { quick }, cx)
    }

    fn request_for(
        &mut self,
        ix: usize,
        key: PageKey,
        scale: f32,
        what: RenderFor,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc else { return };
        if !self.pending.insert(key) {
            return;
        }
        let engine = self.engine.clone();
        let req = RenderRequest {
            page: ix as u32,
            scale,
            rotation: self.rotation,
            tile: None,
            generation: self.generation,
        };
        let page = ix as u32;
        let look = self.page_look(cx);
        let asked_gen = self.generation;
        // Only the reading view's renders feed the preview timing.
        let (wanted, quick): (crate::engine::Wanted, Option<bool>) = match what {
            RenderFor::Page { quick } => {
                let visible = self.visible.clone();
                let wanted: crate::engine::Wanted = Arc::new(move || {
                    let v = visible.load(std::sync::atomic::Ordering::Relaxed);
                    let (lo, hi) = ((v & 0xFFFF_FFFF) as u32, (v >> 32) as u32);
                    page + WANTED_MARGIN >= lo && page <= hi + WANTED_MARGIN
                });
                (wanted, Some(quick))
            }
            RenderFor::Thumbnail(wanted) => (wanted, None),
        };
        let trace = self.trace;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let started = std::time::Instant::now();
                    let mut r = engine.render_when(doc, req, wanted);
                    if let Ok(Some(bmp)) = r.as_mut() {
                        look.apply(&mut bmp.bgra);
                    }
                    let took = started.elapsed().as_secs_f32() * 1000.0;
                    if trace {
                        let what = match &r {
                            Ok(Some(b)) => format!("{}x{}", b.width, b.height),
                            Ok(None) => "skipped".into(),
                            Err(_) => "failed".into(),
                        };
                        eprintln!(
                            "render page={page} scale={:.2} {what} ms={}",
                            req.scale,
                            started.elapsed().as_millis()
                        );
                    }
                    (r, took)
                })
                .await;
            let (result, took) = result;
            let _ = this.update(cx, |this, cx| {
                this.pending.remove(&key);
                if let (Ok(Some(_)), Some(false)) = (&result, quick) {
                    this.page_ms.insert(page, took);
                }
                if let (Ok(Some(_)), Some(quick)) = (&result, quick) {
                    let avg = if quick {
                        &mut this.quick_ms
                    } else {
                        &mut this.sharp_ms
                    };
                    *avg = Some(avg.map_or(took, |a| a * 0.7 + took * 0.3));
                }
                match result {
                    Ok(Some(bmp)) => {
                        kitab_os::trace::mark(&format!(
                            "page {page} rendered ({}x{})",
                            bmp.width, bmp.height
                        ));
                        if let Some(since) = this.blank_since.remove(&page) {
                            eprintln!("blank page={page} ms={}", since.elapsed().as_millis());
                        }
                        let bytes = bmp.byte_size();
                        if this.parked {
                            // The tab went out of sight meanwhile: it keeps
                            // only what it showed (it renders again on return).
                        } else if asked_gen != this.generation {
                            // Drawn for an older look or field values: it
                            // would stand as current, so it isn't kept.
                        } else if let Some(buffer) =
                            RgbaImage::from_raw(bmp.width, bmp.height, bmp.bgra)
                        {
                            let image = Arc::new(RenderImage::new([Frame::new(buffer)]));
                            this.cache.insert(key, image, bytes);
                            cx.notify();
                        }
                    }
                    Ok(None) => {} // stale generation: the view moved on
                    Err(e) => log::warn!("render failed: {e}"),
                }
            });
        })
        .detach();
    }

    /// Draw again after `d` (once, however many pages ask), so pages that
    /// waited out a zoom render sharp.
    fn wake_after(&mut self, d: Duration, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.settle_wake, true) {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(d).await;
            let _ = this.update(cx, |r, cx| {
                r.settle_wake = false;
                cx.notify();
            });
        })
        .detach();
    }

    /// Pages painted from pixels in memory are on the GPU now: let the
    /// copies in memory go (see the `painted` field).
    fn slim_painted(&mut self) {
        let keys: Vec<PageKey> = self.painted.borrow_mut().drain(..).collect();
        for key in keys {
            self.cache.slim(&key);
        }
    }

    /// Page `ix`'s sheet: the page, and its marks, links and fields.
    fn page_sheet(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        // Frame timing: items of one frame are laid out microseconds apart, so
        // a gap over 2 ms starts a new frame. (The list is borrowed here; ask
        // it nothing.)
        if self.trace {
            let now = std::time::Instant::now();
            if let Some(last) = self.last_frame {
                let gap = now - last;
                if gap.as_micros() > 2000 {
                    // Markdown: what building the last frame's blocks cost.
                    let (built, n) = std::mem::take(&mut self.md_frame_build);
                    if self.md.is_some() {
                        eprintln!(
                            "frame us={} md_build us={} blocks={n}",
                            gap.as_micros(),
                            built.as_micros()
                        );
                    } else {
                        eprintln!("frame us={}", gap.as_micros());
                    }
                }
            }
            self.last_frame = Some(now);
        }
        if self.md.is_some() {
            if self.trace {
                let t = std::time::Instant::now();
                let el = self.md_element(ix, cx);
                self.md_frame_build.0 += t.elapsed();
                self.md_frame_build.1 += 1;
                return el;
            }
            return self.md_element(ix, cx);
        }
        let st = self.shared_style(cx);
        let size = self.page_size(ix);
        let ppt = self.px_per_pt(ix);
        let (w, h) = (size.w * ppt, size.h * ppt);
        let sf = window.scale_factor();
        let sharp_scale = ppt * sf;
        // Too large to draw whole: a smaller picture, sharp tiles on top.
        let (device_scale, deep) = if self.present.is_none() {
            tiles::picture_scale(sharp_scale, w, h, sf)
        } else {
            (sharp_scale, false)
        };
        let key = PageKey {
            page: ix as u32,
            scale_key: scale_key(device_scale),
            rotation: self.rotation,
        };
        // Corners scale with the page so they look the same at every zoom.
        // Comic pages set (nearly) touching read as one strip: square, no
        // shadow between them.
        let zoom = (ppt / PX_PER_PT_AT_100).clamp(0.5, 2.0);
        let seamless = self.seamless();
        let radius = px(if seamless {
            0.0
        } else {
            st.page_corners.radius() * zoom
        });
        // In a spread, the corners at the spine stay square: the pages meet there.
        let side = self.spread_side(ix);
        let pinching = self
            .pinch_until
            .is_some_and(|t| std::time::Instant::now() < t);
        let image = match self.cache.get(&key) {
            Some(i) => {
                crate::fire_first_paint(window, cx);
                self.ensure_links(ix as u32, cx);
                self.ensure_fields(ix as u32, cx);
                Some(i)
            }
            None => {
                let any = self.cache.any_for_page(ix as u32, self.rotation);
                // A preview only pays when it is clearly faster than the page.
                let preview_pays = match (self.quick_ms, self.sharp_ms) {
                    (Some(q), Some(s)) => q * 2.0 < s,
                    // Sharp pages are slow here: a soft preview first.
                    (None, Some(s)) => s > 40.0,
                    // Nothing timed yet (opening: the splash already shows
                    // the page), so render it sharp straight away.
                    _ => false,
                };
                if any.is_none() && preview_pays {
                    // Nothing yet: a quick soft render first, then the sharp one.
                    let quick = (device_scale * PREVIEW_SCALE).max(0.05);
                    let quick_key = PageKey {
                        scale_key: scale_key(quick),
                        ..key
                    };
                    self.request_as(ix, quick_key, quick, true, cx);
                }
                if any.is_none() && self.trace {
                    self.blank_since
                        .entry(ix as u32)
                        .or_insert_with(std::time::Instant::now);
                }
                // Mid-pinch the size changes every frame: what there is
                // stretches, and the sharp page is drawn once it settles. A
                // slow page also waits out a run of zoom steps.
                let slow = self
                    .page_ms
                    .get(&(ix as u32))
                    .is_some_and(|ms| *ms >= SLOW_PAGE_MS);
                let slow_wait = self
                    .zoomed_at
                    .map(|t| t.elapsed())
                    .filter(|d| slow && *d < SLOW_SETTLE);
                if any.is_none() || (!pinching && slow_wait.is_none()) {
                    self.request(ix, key, device_scale, cx);
                } else if let Some(d) = slow_wait {
                    self.wake_after(SLOW_SETTLE - d, cx);
                }
                any
            }
        };
        // Render the neighbours ahead of time, so the next page is ready when
        // it scrolls in (they queue behind the visible ones).
        let ahead = if self.scroll_dir >= 0 {
            ix + 1
        } else {
            ix.wrapping_sub(1)
        };
        // The next page is always ready before it scrolls in: rendering it
        // only once scrolling began showed it soft, then sharp (flicker).
        if ahead < self.page_count() && !pinching {
            let ppt_ahead = self.px_per_pt(ahead);
            let size_ahead = self.page_size(ahead);
            let (s, _) = tiles::picture_scale(
                ppt_ahead * sf,
                size_ahead.w * ppt_ahead,
                size_ahead.h * ppt_ahead,
                sf,
            );
            let k = PageKey {
                page: ahead as u32,
                scale_key: scale_key(s),
                rotation: self.rotation,
            };
            if !self.cache.contains(&k) {
                self.request(ahead, k, s, cx);
            }
        }
        let tile_els = if deep {
            self.tile_layer(ix, (w, h), sharp_scale, sf, cx)
        } else {
            Vec::new()
        };
        let sheet = div()
            .w(px(w))
            .h(px(h))
            .flex_none()
            // Paper before the bitmap arrives; the page's own colour once it has.
            // A book is printed on the theme's page colour (its pages are
            // rendered on it too); everything else on white paper.
            .bg(if self.is_book() {
                st.c(|c| c.page)
            } else {
                self.paper(cx)
            })
            .map(|d| round_outer(d, radius, side))
            // A spread casts one shadow around both pages (`page_element`):
            // a sheet's own would fall across its partner at the spine.
            .when(!seamless && !self.spread_shares_shadow(ix), |d| {
                d.shadow(st.sheet())
            })
            .overflow_hidden()
            .relative()
            .cursor(if self.hand_on() {
                self.hand_cursor()
            } else if self.placing || self.markup.open && self.markup.tool.is_some() {
                gpui::CursorStyle::Crosshair
            } else {
                gpui::CursorStyle::IBeam
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |r, e: &MouseDownEvent, window, cx| {
                    // A click on the page (not a field) keeps what was
                    // typed in a field and closes a list's choices.
                    r.finish_typing(cx);
                    r.form.choosing = None;
                    // Placing a signature takes the click; a markup
                    // tool draws; otherwise the click selects text.
                    if r.placing {
                        r.place_signature(ix, e, cx);
                    } else if !r.markup_down(ix, e, window, cx) {
                        r.select_down(ix, e, window, cx)
                    }
                }),
            )
            // Characters for selection load the first time the pointer is over the page.
            .on_mouse_move(cx.listener(move |r, _: &MouseMoveEvent, _, cx| {
                r.ensure_chars(ix as u32, cx);
                r.ensure_pictures(ix as u32, cx);
            }))
            .children(image.as_ref().map(|i| {
                round_outer(
                    img(ImageSource::Render(i.clone())).w(px(w)).h(px(h)),
                    radius,
                    side,
                )
            }))
            // Painted right after the picture, so by then its
            // texture is on the GPU (see `painted`). A husk whose
            // texture has gone asks for another frame, which
            // draws the page again.
            .children(image.as_ref().map(|i| {
                let (husk, painted) = (i.kitab_is_husk(), self.painted.clone());
                let shown = self.cache.peek(&key).is_some_and(|k| k.id == i.id);
                let seen = self.seen_misses;
                let this = cx.weak_entity();
                gpui::canvas(
                    |_, _, _| (),
                    move |_, _, window, cx| {
                        if husk {
                            if gpui::kitab_image_misses() != seen {
                                // After this frame: a refresh
                                // asked for while drawing is
                                // dropped.
                                window.defer(cx, |window, _| window.refresh());
                            }
                        } else if shown {
                            let first = painted.borrow().is_empty();
                            painted.borrow_mut().push(key);
                            // Once the frame is done, not at the
                            // next one: a window left alone draws
                            // no next frame.
                            if first {
                                window.defer(cx, move |_, cx| {
                                    let _ = this.update(cx, |r, _| r.slim_painted());
                                });
                            }
                        }
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .size_0()
            }))
            .children(self.markup_overlay(ix, ppt))
            .children(self.note_pins(ix, ppt, &st, cx))
            .children(self.deleted_outlines(ix, ppt, &st))
            .children(tile_els)
            .children(self.bookmark_ribbon(ix, &st))
            .children(self.speech_marks(ix, ppt, &st))
            .children(self.selection_marks(ix, ppt, &st))
            .children(self.find_marks(ix, ppt, &st))
            .children(self.picture_marks(ix, ppt))
            .children(self.link_marks(ix, ppt, &st, cx))
            .children(self.select_layer(ix, ppt, &st, cx))
            .children(self.form_layer(ix, ppt, &st, cx));
        sheet.into_any_element()
    }

    /// List item `ix`: its page, or (side by side) its pair; the second
    /// page of a pair is drawn in its partner's row, so its own is empty.
    fn page_element(
        &mut self,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.md.is_some() {
            return self.page_sheet(ix, window, cx);
        }
        let lead = self.row_lead(ix);
        if lead != ix {
            return div().h(px(0.0)).into_any_element();
        }
        let shift = self.row_shift(ix);
        let row = div()
            .w_full()
            .flex()
            .justify_center()
            .gap(px(self.spread_gap))
            .pt(px(self.sheet_top_pad(ix)))
            .pb(px(self.sheet_bottom_pad(ix)))
            // Zoomed wider than the window: moved sideways (sheet_bounds
            // moves the hit-testing with it).
            .when(shift != 0.0, |d| d.relative().left(px(-shift)));
        let first = self.page_sheet(ix, window, cx);
        let row = match self.row_partner(ix) {
            None => row.child(first),
            Some(p) => {
                let second = self.page_sheet(p, window, cx);
                let (left, right) = if self.spread_rtl {
                    (second, first)
                } else {
                    (first, second)
                };
                let st = Style::get(cx);
                let zoom = (self.px_per_pt(ix) / PX_PER_PT_AT_100).clamp(0.5, 2.0);
                row.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_start()
                        .gap(px(self.spread_gap))
                        .when(!self.seamless(), |d| {
                            d.rounded(px(st.page_corners.radius() * zoom))
                        })
                        .when(!self.seamless() && self.spread_shares_shadow(ix), |d| {
                            d.shadow(st.sheet())
                        })
                        .child(left)
                        .child(right),
                )
            }
        };
        // In a plain wrapper: a list item's own root ignores a relative
        // offset (it has no parent to be offset from).
        div().w_full().child(row).into_any_element()
    }

    // ── actions ───────────────────────────────────────────────────────────

    fn on_key_password(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        if k.key == "backspace" {
            self.password.pop();
        } else if let Some(ch) = k.key_char.as_ref()
            && !k.modifiers.control
            && !k.modifiers.alt
            && ch.chars().all(|c| !c.is_control())
        {
            self.password.push_str(ch);
        }
        cx.notify();
    }

    fn submit_password(&mut self, _: &SubmitPassword, _: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.status, Status::NeedsPassword { .. }) && !self.password.is_empty() {
            let pw = std::mem::take(&mut self.password);
            self.open(Some(pw), cx);
            cx.notify();
        }
    }

    fn render_status(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let st = Style::get(cx).clone();
        let placeholder = |icon_name: &str, title: String, body: String| {
            div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(10.0))
                .bg(st.c(|c| c.bg))
                .child(
                    svg()
                        .path(icon(icon_name))
                        .size(px(56.0))
                        .text_color(st.c(|c| c.ring)),
                )
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(st.c(|c| c.text))
                        .child(title),
                )
                .child(
                    div()
                        .max_w(px(420.0))
                        .text_size(st.px(|m| m.ui_text))
                        .text_color(st.c(|c| c.muted))
                        .text_center()
                        .child(body),
                )
        };
        match &self.status {
            Status::Open => None,
            Status::Opening => Some(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(st.c(|c| c.desk))
                    .text_color(st.c(|c| c.faint))
                    .text_size(st.px(|m| m.ui_text))
                    .child("Opening…")
                    .into_any_element(),
            ),
            Status::Failed(e) => {
                let body = match e {
                    OpenError::NotFound => "The file isn't there any more. It may have been moved or deleted.".to_string(),
                    OpenError::Unsupported => "This isn't a document Kitab can read, or the file is damaged beyond repair.".to_string(),
                    OpenError::Failed(_) => "The file is damaged or uses something Kitab can't read yet.".to_string(),
                    _ => "Something went wrong while opening the file.".to_string(),
                };
                let missing = matches!(e, OpenError::NotFound);
                let action = |id: &'static str, label: &'static str, primary: bool| {
                    div()
                        .id(id)
                        .h(st.px(|m| m.control_height))
                        .px(px(14.0))
                        .flex()
                        .items_center()
                        .rounded(st.px(|m| m.control_radius))
                        .text_size(st.px(|m| m.ui_text))
                        .font_weight(FontWeight::MEDIUM)
                        .cursor_pointer()
                        .when(primary, |d| {
                            d.bg(st.c(|c| c.accent)).text_color(st.c(|c| c.bg))
                        })
                        .when(!primary, |d| {
                            d.bg(st.c(|c| c.hover))
                                .text_color(st.c(|c| c.text))
                                .hover(|d| d.bg(st.hover_bg()))
                        })
                        .child(label)
                };
                let path = self.path.display().to_string();
                Some(
                    placeholder("alert", "Kitab can't open this file".into(), body)
                        .child(
                            div()
                                .max_w(px(420.0))
                                .text_size(px(12.0))
                                .text_color(st.c(|c| c.faint))
                                .text_center()
                                .child(path),
                        )
                        .child(
                            div()
                                .mt(px(10.0))
                                .flex()
                                .flex_wrap()
                                .justify_center()
                                .gap(px(8.0))
                                .child(if missing {
                                    action("failed-locate", "Locate…", true).on_click(
                                        cx.listener(|_, _, _, cx| cx.emit(ReaderEvent::Locate)),
                                    )
                                } else {
                                    action("failed-retry", "Try again", true)
                                        .on_click(cx.listener(|r, _, _, cx| r.open(None, cx)))
                                })
                                .when(missing, |d| {
                                    d.child(
                                        action("failed-retry", "Try again", false)
                                            .on_click(cx.listener(|r, _, _, cx| r.open(None, cx))),
                                    )
                                })
                                .when(!missing, |d| {
                                    let path = self.path.clone();
                                    d.child(
                                        action(
                                            "failed-reveal",
                                            if cfg!(target_os = "macos") {
                                                "Show in Finder"
                                            } else {
                                                "Show in folder"
                                            },
                                            false,
                                        )
                                        .on_click(
                                            move |_, _, cx| {
                                                let path = path.clone();
                                                cx.background_spawn(async move {
                                                    let _ = kitab_os::reveal_in_folder(&path);
                                                })
                                                .detach();
                                            },
                                        ),
                                    )
                                })
                                .child(action("failed-forget", "Remove from Home", false).on_click(
                                    cx.listener(|_, _, _, cx| cx.emit(ReaderEvent::Forget)),
                                ))
                                .child(action("failed-close", "Close tab", false).on_click(
                                    cx.listener(|_, _, _, cx| cx.emit(ReaderEvent::CloseMe)),
                                )),
                        )
                        .into_any_element(),
                )
            }
            Status::NeedsPassword { wrong } => {
                let wrong = *wrong;
                let dots: String = "•".repeat(self.password.chars().count());
                // Typing goes straight into the field when the prompt shows.
                if self.focus_password {
                    self.focus_password = false;
                    window.focus(&self.password_focus);
                }
                let focused = self.password_focus.is_focused(window);
                let can_open = !self.password.is_empty();
                Some(
                    placeholder(
                        "lock",
                        "This document is password protected".into(),
                        "Enter the password to open it. Kitab doesn't keep it.".into(),
                    )
                    .child(
                        div()
                            .id("password")
                            .key_context(PROMPT)
                            .track_focus(&self.password_focus)
                            .cursor_text()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|r, _, window, cx| {
                                    window.focus(&r.password_focus);
                                    cx.notify();
                                }),
                            )
                            .on_action(cx.listener(Self::submit_password))
                            .on_key_down(cx.listener(Self::on_key_password))
                            .mt(px(6.0))
                            .w(px(280.0))
                            .h(st.px(|m| m.control_height))
                            .px(px(10.0))
                            .flex()
                            .items_center()
                            .rounded(st.px(|m| m.control_radius))
                            .bg(st.c(|c| c.hover))
                            .shadow(st.well())
                            .border_1()
                            .border_color(if wrong {
                                st.c(|c| c.bad)
                            } else if focused {
                                st.c(|c| c.accent)
                            } else {
                                st.c(|c| c.line)
                            })
                            .text_color(st.c(|c| c.text))
                            .text_size(st.px(|m| m.ui_text))
                            // A long password's dots stay in the box, the newest in view.
                            .overflow_hidden()
                            .when(dots.chars().count() > 30, |d| d.justify_end())
                            .child(if dots.is_empty() {
                                div().text_color(st.c(|c| c.faint)).child("Password")
                            } else {
                                div().flex_none().whitespace_nowrap().child(dots)
                            }),
                    )
                    .child(
                        div()
                            .id("password-open")
                            .mt(px(4.0))
                            .h(st.px(|m| m.control_height))
                            .px(px(18.0))
                            .flex()
                            .items_center()
                            .rounded(st.px(|m| m.control_radius))
                            .text_size(st.px(|m| m.ui_text))
                            .font_weight(FontWeight::MEDIUM)
                            .bg(st.c(|c| c.accent))
                            .text_color(st.c(|c| c.bg))
                            .when(!can_open, |d| d.opacity(0.45))
                            .when(can_open, |d| d.cursor_pointer())
                            .on_click(cx.listener(|r, _, window, cx| {
                                r.submit_password(&SubmitPassword, window, cx)
                            }))
                            .child("Open"),
                    )
                    .child(
                        div()
                            .h(px(18.0))
                            .text_size(px(12.0))
                            .text_color(st.c(|c| c.bad))
                            .child(if wrong {
                                "That password isn't right. Try again."
                            } else {
                                ""
                            }),
                    )
                    .into_any_element(),
                )
            }
        }
    }
}

impl Focusable for Reader {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Reader {
    /// The frame guard (see `Workspace::render`): a panic while drawing this
    /// document shows a note in its place instead of closing Kitab.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.render_frame(window, cx).into_any_element()
        }));
        frame.unwrap_or_else(|_| {
            let st = Style::get(cx).clone();
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p(px(24.0))
                .bg(st.c(|c| c.bg))
                .text_size(st.px(|m| m.ui_text))
                .text_color(st.c(|c| c.muted))
                .child("This document hit a problem while being drawn. Changes you hadn't saved are kept; close the tab and open it again.")
                .into_any_element()
        })
    }
}

impl Reader {
    fn render_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let st = Style::get(cx).clone();
        self.frame_style = Some(std::rc::Rc::new(st.clone()));
        self.scale_factor = window.scale_factor();
        // Settings › Reading › Markdown text size changed: an open Markdown
        // file without a zoom of its own takes the new size now.
        let md_base = f32::from(st.md_text) / 100.0;
        if (md_base - self.md_base).abs() > f32::EPSILON {
            self.md_base = md_base;
            if self.md.is_some() && !matches!(self.zoom, ZoomMode::Custom(_)) {
                self.relayout(cx);
            }
        }
        self.spread_rtl = self.right_to_left(cx);
        // Within what the page in view allows: a value past it (the window
        // grew, or a zoom out) would otherwise jump back on the next zoom.
        let o = self.row_overhang(self.row_lead(self.current_page()));
        self.pan_x = self.pan_x.clamp(-o, o);
        self.note_seen_pages();
        // Page colour, Sharper text or theme changed: the pages are drawn
        // again. The old pictures stay up until the new ones are in, so the
        // text doesn't vanish for a moment (GitHub #65).
        let look = self.page_look(cx);
        if look != self.drawn_look {
            self.drawn_look = look;
            self.cache.mark_all_stale();
            self.generation += 1;
            if let Some(doc) = self.doc {
                let (engine, generation) = (self.engine.clone(), self.generation);
                cx.background_spawn(async move { engine.set_generation(doc, generation) })
                    .detach();
            }
            self.pending.clear();
            cx.notify();
        }
        // Pages painted last frame are on the GPU: one copy is enough, so
        // the pixels in memory go (a page at fit width on a large screen is
        // tens of megabytes).
        self.slim_painted();
        // The GPU lost its textures (a driver reset, a lost device): pages
        // kept only there are drawn again.
        let misses = gpui::kitab_image_misses();
        if misses != self.seen_misses {
            self.seen_misses = misses;
            let pages = self.cache.drop_husks();
            if pages | self.tiles.drop_husks() {
                cx.notify();
            }
        }
        // Free GPU atlas space of pages the cache let go of.
        for image in self.tiles.take_evicted() {
            let _ = window.drop_image(image);
        }
        for image in self.cache.take_evicted() {
            let _ = window.drop_image(image);
        }
        for image in self.preview_released.drain(..) {
            let _ = window.drop_image(image);
        }
        if self.present.is_some() {
            self.glide = None;
            return self.present_view(window, cx);
        }
        self.glide_step(window, cx);
        self.autoscroll_step(window, cx);
        // Markdown's text units are collected afresh as the blocks draw,
        // and the scroll bar's estimate is worked out again.
        if self.md.is_some() {
            self.md_sel.units.borrow_mut().clear();
            self.md_weights.forget_frame();
        }
        // Fit modes follow the viewport: re-measure when it changes.
        let vb = self.list.viewport_bounds();
        let vp = (f32::from(vb.size.width), f32::from(vb.size.height));
        if vp.0 > 0.0 && (vp.0 - self.viewport.0).abs() > 0.5
            || (vp.1 - self.viewport.1).abs() > 0.5 && vp.1 > 0.0
        {
            self.viewport = vp;
            if !matches!(self.zoom, ZoomMode::ActualSize | ZoomMode::Custom(_))
                && self.status == Status::Open
            {
                self.relayout(cx);
            }
        }
        // The list's bounds above are last frame's: after a resize (or the
        // sidebar opening) the new ones are known only once this frame is laid
        // out. Look once more after it and redraw if they moved, or a fit mode
        // would keep the old width until something else redraws (seen with
        // EPUB pages that were already cached). Idle frames redraw nothing.
        cx.on_next_frame(window, |r, _, cx| {
            let vb = r.list.viewport_bounds();
            let (w, h) = (f32::from(vb.size.width), f32::from(vb.size.height));
            let moved = (w - r.viewport.0).abs() > 0.5 || (h - r.viewport.1).abs() > 0.5;
            if w > 0.0 && h > 0.0 && moved {
                cx.notify();
            }
        });
        if self.is_book() {
            self.check_book_layout(cx);
        }
        if self.status == Status::Open && self.viewport.0 > 0.0 {
            if let Some(ReadingState {
                locator: Locator::Fixed { page, y, .. },
                ..
            }) = self.restore.take()
            {
                let page = (page as usize).min(self.page_count().saturating_sub(1));
                let offset = y * self.px_per_pt(page);
                self.list.scroll_to(ListOffset {
                    item_ix: page,
                    offset_in_item: px(offset),
                });
                self.last_page = page;
            }
            if let Some(page) = self.pending_page.take() {
                self.jump(page as usize, cx);
            }
        }
        let inset = st.top_inset();
        let gap = self.wanted_page_gap(&st);
        let spread_gap = f32::from(st.spread_gap.min(crate::settings::COMIC_GAP_MAX));
        let respread = (spread_gap - self.spread_gap).abs() > 0.1;
        let edge = self.wanted_edge(&st);
        let reedged = (edge - self.edge).abs() > 0.1;
        if (inset - self.top_inset).abs() > 0.5
            || (gap - self.page_gap).abs() > 0.1
            || respread
            || reedged
            || st.fit_page_fills != self.fit_page_fills
        {
            self.top_inset = inset;
            self.page_gap = gap;
            self.fit_page_fills = st.fit_page_fills;
            self.spread_gap = spread_gap;
            self.edge = edge;
            if (respread && self.spread_on()) || reedged {
                // A book's pages are laid out again at their new width.
                self.book_now();
            }
            if self.status == Status::Open {
                self.relayout(cx);
            }
        }
        {
            let top = self.list.logical_scroll_top().item_ix;
            if top != self.last_top {
                self.scroll_dir = if top > self.last_top { 1 } else { -1 };
                self.last_top = top;
                self.scrolled = true;
            }
            let lo = top as u64;
            // In two pages and book view a row holds two pages (the list has
            // an item per page, the partner's empty), so rows on screen count
            // twice: counting them as pages kept too few in the cache, and
            // the pages on screen were drawn again and again.
            let lead = self.row_lead(lo as usize);
            let row_pages = [Some(lead), self.row_partner(lead)];
            let per_row = row_pages.iter().flatten().count().max(1) as u64;
            let row_h = row_pages
                .iter()
                .flatten()
                .map(|&p| self.page_size(p).h * self.px_per_pt(p))
                .fold(0.0, f32::max);
            let page_h = (row_h + self.page_gap).max(1.0);
            let rows = (self.viewport.1 / page_h).ceil() as u64 + 1;
            let on_screen = rows * per_row;
            let hi = (lo + on_screen).min(self.page_count().saturating_sub(1) as u64);
            self.visible
                .store((hi << 32) | lo, std::sync::atomic::Ordering::Relaxed);

            // The cache must hold the pages on screen and the next ones,
            // whatever the window and screen: at fit width on a large
            // high-DPI screen one page is ~30 MB, and a fixed 64 MB evicted
            // pages still on screen while scrolling (they flickered as they
            // were drawn again).
            let page_bytes = row_pages
                .iter()
                .flatten()
                .map(|&p| {
                    let s = self.page_size(p);
                    let dev = self.px_per_pt(p) * window.scale_factor();
                    (s.w * dev) * (s.h * dev) * 4.0
                })
                .fold(0.0, f32::max);
            // On screen, the one drawn ahead, and the row just left (so
            // turning back never redraws). Each is a texture of tens of
            // megabytes on a large screen; a third spare one was rarely
            // shown again before it was drawn anyway.
            let need = (page_bytes as usize).saturating_mul((on_screen + 1 + per_row) as usize);
            self.cache.set_budget(CACHE_BUDGET.max(need));
        }
        let page = self.current_page();
        if page != self.last_page {
            self.last_page = page;
            cx.emit(ReaderEvent::PageChanged);
            self.schedule_save(cx);
        }

        // The splash (a first frame drawn before the GPU window) goes once
        // this tab has something to show: an open Markdown file draws as
        // text, a prompt or an error at once; PDF pages fire when drawn.
        let markdown_open = self.md.is_some() && self.status == Status::Open;
        if markdown_open
            || matches!(
                self.status,
                Status::NeedsPassword { .. } | Status::Failed(_)
            )
        {
            crate::fire_first_paint(window, cx);
        }
        let status = self.render_status(window, cx);
        let this = cx.entity();
        div()
            .id("reader")
            .key_context(READER)
            .track_focus(&self.focus)
            .size_full()
            .relative()
            // The pages above, the status bar pinned below them.
            .flex()
            .flex_col()
            .bg(if self.md.is_some() {
                st.c(|c| c.page)
            } else {
                st.c(|c| c.desk)
            })
            .on_action(cx.listener(|r, _: &NextPage, _, cx| {
                if r.at_end() {
                    cx.emit(ReaderEvent::PastEnd);
                } else {
                    r.go_to_page(r.current_page() + 1, cx)
                }
            }))
            .on_action(cx.listener(|r, _: &PrevPage, _, cx| {
                r.go_to_page(r.current_page().saturating_sub(1), cx)
            }))
            .on_action(cx.listener(|r, _: &PageRight, _, cx| r.page_arrow(true, cx)))
            .on_action(cx.listener(|r, _: &PageLeft, _, cx| r.page_arrow(false, cx)))
            .on_action(cx.listener(|r, _: &FirstPage, _, cx| r.jump(0, cx)))
            .on_action(cx.listener(|r, _: &LastPage, _, cx| r.jump(usize::MAX, cx)))
            .on_action(cx.listener(|r, _: &GoToPage, window, cx| r.edit_page(window, cx)))
            .on_action(cx.listener(|r, _: &Find, window, cx| {
                // Words selected: look for them (a paragraph is no query).
                let short = r
                    .selection_preview()
                    .is_some_and(|_| r.selected_text_len() <= 200);
                if short {
                    r.find_selection(window, cx)
                } else {
                    r.open_find(window, cx)
                }
            }))
            .on_action(cx.listener(|r, _: &ToggleEdit, window, cx| r.toggle_edit(window, cx)))
            .on_action(cx.listener(|r, _: &Copy, _, cx| r.copy_selection(cx)))
            .on_action(cx.listener(|r, _: &SelectAll, window, cx| r.select_all(window, cx)))
            .on_action(cx.listener(|r, _: &Cut, window, cx| r.editor_cut(window, cx)))
            .on_action(cx.listener(|r, _: &Paste, window, cx| r.editor_paste(window, cx)))
            .on_action(cx.listener(|r, _: &ClearSelection, _, cx| {
                // Esc closes a link's preview or a footnote, then puts the pen
                // down, then clears the selection, then stops reading aloud;
                // with nothing left here it goes on to the window (which
                // leaves Focus mode).
                let selected = r.select.range().is_some() || r.md_sel.range().is_some();
                if r.close_diagram_box(cx) || r.close_link_preview(cx) || r.close_note(cx) {
                } else if r.markup.open {
                    r.toggle_markup(cx)
                } else if selected {
                    r.clear_selection(cx)
                } else if r.reading_aloud().is_some() {
                    r.stop_read_aloud(cx)
                } else {
                    cx.propagate()
                }
            }))
            .on_action(cx.listener(|r, _: &ToggleMarkup, _, cx| {
                if r.can_markup(cx) {
                    r.toggle_markup(cx)
                }
            }))
            .on_action(cx.listener(|r, _: &MarkupUndo, _, cx| r.markup_undo(cx)))
            .on_action(cx.listener(|r, _: &MarkupRedo, _, cx| r.markup_redo(cx)))
            .on_action(cx.listener(|r, _: &SaveMarks, _, cx| r.save_marks(cx)))
            .on_action(cx.listener(|r, _: &ToggleBookmark, _, cx| r.toggle_bookmark(cx)))
            // Del with a mark picked deletes the mark; otherwise the
            // workspace takes it (the file to the trash, GitHub #17).
            .on_action(cx.listener(|r, _: &MoveToTrash, _, cx| {
                if r.markup.selected.is_some() {
                    r.delete_selected_mark(cx);
                } else if !r.placing {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|r, _: &ReadAloud, _, cx| r.toggle_read_aloud(cx)))
            .on_action(cx.listener(|r, _: &StopReading, _, cx| r.stop_read_aloud(cx)))
            .on_action(cx.listener(|r, _: &HighlightSelection, _, cx| {
                if r.can_markup(cx) {
                    r.mark_selection("highlight", cx)
                }
            }))
            .on_action(cx.listener(|r, _: &FindNext, window, cx| r.find_step(true, window, cx)))
            .on_action(cx.listener(|r, _: &FindPrev, window, cx| r.find_step(false, window, cx)))
            // Ctrl (Cmd) held while pointing at a link: its card, after a
            // moment (`arm_peek`), so Ctrl+C or Ctrl+wheel never opens one.
            .on_modifiers_changed(
                cx.listener(|r, e: &gpui::ModifiersChangedEvent, window, cx| {
                    let m = &e.modifiers;
                    if layer::peek_held(m) && !m.shift && !m.alt {
                        if let Some((ix, link)) = r.hover_link.clone() {
                            r.arm_peek(ix, &link, window, cx);
                        }
                    } else {
                        r.disarm_peek();
                    }
                }),
            )
            .capture_key_down(cx.listener(|r, e: &gpui::KeyDownEvent, _, cx| {
                r.disarm_peek();
                // Esc closes a floating card first, wherever focus is (the
                // find field would otherwise take the first Esc).
                if e.keystroke.key == "escape" && !e.keystroke.modifiers.modified() {
                    if r.link_preview.is_some() {
                        r.close_link_preview(cx);
                        cx.stop_propagation();
                    } else if r.note.is_some() {
                        r.close_note(cx);
                        cx.stop_propagation();
                    }
                }
            }))
            .on_action(cx.listener(|r, _: &HistoryBack, _, cx| r.history(true, cx)))
            .on_action(cx.listener(|r, _: &HistoryForward, _, cx| r.history(false, cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|r, e: &MouseDownEvent, _, cx| {
                    if r.status == Status::Open {
                        // On a picture (and not a link): View picture first.
                        if r.menu_target.is_none()
                            && let Some((page, index)) = r.picture_at(e.position)
                        {
                            r.menu_target = Some(MenuTarget::Picture { page, index });
                        }
                        cx.emit(ReaderEvent::ContextMenu(e.position));
                    } else {
                        r.menu_target = None;
                    }
                }),
            )
            // The mouse's back and forward buttons follow history, as in a browser.
            .on_mouse_down(
                MouseButton::Navigate(gpui::NavigationDirection::Back),
                cx.listener(|r, _, _, cx| r.history(true, cx)),
            )
            .on_mouse_down(
                MouseButton::Navigate(gpui::NavigationDirection::Forward),
                cx.listener(|r, _, _, cx| r.history(false, cx)),
            )
            .on_key_down(cx.listener(|r, e: &gpui::KeyDownEvent, window, cx| {
                // A link's or a note's card is open: Enter goes there (unless
                // one of its buttons has focus from Tab: it takes the Enter).
                if e.keystroke.key == "enter"
                    && !e.keystroke.modifiers.modified()
                    && r.focus.is_focused(window)
                {
                    if r.link_preview.is_some() {
                        r.go_to_preview(cx);
                        cx.stop_propagation();
                        return;
                    }
                    if r.note.is_some() {
                        r.go_to_note(cx);
                        cx.stop_propagation();
                        return;
                    }
                }
                // A diagram open larger takes + − 0 1, the arrows and Esc.
                if !e.keystroke.modifiers.modified()
                    && r.diagram_box_key(e.keystroke.key.as_str(), cx)
                {
                    cx.stop_propagation();
                    return;
                }
                if r.placing && e.keystroke.key == "escape" {
                    r.stop_placing(cx);
                    cx.stop_propagation();
                    return;
                }
                // Select: Delete takes the picked mark away, Esc lets it go.
                if r.markup.selected.is_some() {
                    match e.keystroke.key.as_str() {
                        "delete" | "backspace" => {
                            r.delete_selected_mark(cx);
                            cx.stop_propagation();
                            return;
                        }
                        "escape" => {
                            r.markup.selected = None;
                            cx.notify();
                            cx.stop_propagation();
                            return;
                        }
                        _ => {}
                    }
                }
                // A text book: typing (not a shortcut) turns it into text to
                // edit, where it was being read.
                if r.is_text_book() && r.focus.is_focused(window) && starts_typing(&e.keystroke) {
                    r.start_text_edit(cx);
                    cx.stop_propagation();
                    return;
                }
                r.wake_dock(cx)
            }))
            // Middle-click scrolling: the wheel starts (or ends) it, any
            // other click ends it without doing anything else.
            .capture_any_mouse_down(cx.listener(|r, e: &MouseDownEvent, _, cx| {
                if r.autoscroll.is_some() && e.button != MouseButton::Middle {
                    r.autoscroll = None;
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(|r, e: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    r.toggle_autoscroll(e.position, cx);
                }),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(|r, _, _, cx| {
                    if r.autoscroll.as_ref().is_some_and(|a| a.dragged) {
                        r.autoscroll = None;
                        cx.notify();
                    }
                }),
            )
            .when(self.autoscroll.is_some(), |d| {
                d.cursor(gpui::CursorStyle::ResizeUpDown)
            })
            .children(
                self.autoscroll
                    .as_ref()
                    .map(|a| crate::autoscroll::mark(a.anchor, &st)),
            )
            .on_mouse_move(cx.listener(|r, e: &MouseMoveEvent, window, cx| {
                // Markdown editing: a drag selection or a scroll bar thumb,
                // followed even when the pointer leaves the editor.
                r.editor_mouse_move(e, window, cx);
                if let Some(a) = r.autoscroll.as_mut() {
                    a.moved(e.position, e.pressed_button == Some(MouseButton::Middle));
                    cx.notify();
                }
                r.pointer_moved(e.position, cx);
                if let Some(last) = r.hand_drag {
                    if e.pressed_button == Some(MouseButton::Left) {
                        // The page follows the pointer, both ways.
                        let d = e.position - last;
                        r.pan_by(-f32::from(d.x), cx);
                        if d.y != px(0.0) {
                            r.list.scroll_by(-d.y);
                            r.scrolled = true;
                        }
                        r.hand_drag = Some(e.position);
                        cx.notify();
                    } else {
                        r.hand_drag = None;
                        cx.notify();
                    }
                }
                if r.markup.drawing.is_some() || r.markup.moving.is_some() {
                    if e.pressed_button == Some(MouseButton::Left) {
                        r.markup_move(e.position, e.modifiers.shift, cx);
                    } else {
                        r.markup_up(cx);
                    }
                }
                if r.select.dragging {
                    if e.pressed_button == Some(MouseButton::Left) {
                        r.select_move(e.position, cx);
                    } else {
                        r.select_up();
                    }
                }
                if let Some(g) = r.md_hdrag {
                    if e.pressed_button == Some(MouseButton::Left) {
                        r.md_hdrag_to(g, f32::from(e.position.x), cx);
                    } else {
                        r.md_hdrag = None;
                        cx.notify();
                    }
                }
                if let Some(g) = r.split_drag {
                    if e.pressed_button == Some(MouseButton::Left) {
                        r.split_drag_to(g, f32::from(e.position.x), cx);
                    } else {
                        r.split_drag = None;
                        cx.notify();
                    }
                }
                if let Some(g) = r.md_coldrag.clone() {
                    if e.pressed_button == Some(MouseButton::Left) {
                        r.md_coldrag_to(&g, f32::from(e.position.x), cx);
                    } else {
                        r.md_coldrag = None;
                        cx.notify();
                    }
                }
                if r.md_sel.dragging {
                    if e.pressed_button == Some(MouseButton::Left) {
                        r.md_select_move(e.position, cx);
                    } else {
                        r.md_sel.dragging = false;
                    }
                }
                // The scrubber's and the scroll bar's drags are followed by
                // the track and the bar themselves (`track_element`,
                // `scroll_bar`), wherever the pointer goes.
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|r, e: &gpui::MouseUpEvent, window, cx| {
                    if let Some((at, true)) = r.zone_click.take() {
                        let moved = (e.position.x - at.x).abs() + (e.position.y - at.y).abs();
                        if moved < px(6.0) && !r.has_selection() {
                            r.zone_turn(at, window, cx);
                        }
                    }
                    r.dragging = false;
                    if r.hand_drag.take().is_some() {
                        cx.notify();
                    }
                    if r.bar_grab.take().is_some() {
                        cx.notify();
                    }
                    r.select_up();
                    r.md_sel.dragging = false;
                    if r.md_hdrag.take().is_some() {
                        cx.notify();
                    }
                    if r.md_coldrag.take().is_some() {
                        cx.notify();
                    }
                    if r.split_drag.take().is_some() {
                        cx.notify();
                    }
                    r.markup_up(cx);
                    r.editor_mouse_up(cx);
                }),
            )
            .on_action(cx.listener(|r, _: &ScrollDown, _, cx| r.glide_by(64.0, cx)))
            .on_action(cx.listener(|r, _: &ScrollUp, _, cx| r.glide_by(-64.0, cx)))
            .on_action(cx.listener(|r, _: &ScreenDown, _, cx| r.screen_down(cx)))
            // Space: held, the hand is out; let go without having used it,
            // down a screen (on key up). Repeats while held change nothing.
            .on_action(cx.listener(|r, _: &SpaceHand, _, cx| {
                if r.space_hand.is_none() {
                    r.space_hand = Some(false);
                    cx.notify();
                }
            }))
            .on_key_up(cx.listener(|r, e: &gpui::KeyUpEvent, _, cx| {
                if e.keystroke.key == "space"
                    && let Some(used) = r.space_hand.take()
                {
                    r.hand_drag = None;
                    if !used {
                        r.screen_down(cx);
                    }
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|r, _: &ToggleHand, _, cx| r.toggle_hand(cx)))
            .on_action(cx.listener(|r, _: &ScreenUp, _, cx| {
                if r.fills() {
                    r.wheel_turn(false, cx);
                } else {
                    r.glide_by(-r.viewport.1 * 0.9, cx)
                }
            }))
            // With a diagram open larger, zoom is the diagram's.
            .on_action(cx.listener(|r, _: &ZoomIn, _, cx| {
                if !r.diagram_box_key("+", cx) {
                    r.step_zoom(true, None, cx)
                }
            }))
            .on_action(cx.listener(|r, _: &ZoomOut, _, cx| {
                if !r.diagram_box_key("-", cx) {
                    r.step_zoom(false, None, cx)
                }
            }))
            .on_action(cx.listener(|r, _: &FitPage, _, cx| {
                if !r.diagram_box_key("0", cx) {
                    r.set_zoom(ZoomMode::FitPage, cx)
                }
            }))
            .on_action(cx.listener(|r, _: &FitWidth, _, cx| r.set_zoom(ZoomMode::FitWidth, cx)))
            .on_action(cx.listener(|r, _: &ActualSize, _, cx| {
                if !r.diagram_box_key("1", cx) {
                    r.set_zoom(ZoomMode::ActualSize, cx)
                }
            }))
            .on_action(cx.listener(|r, _: &SinglePage, _, cx| r.set_spread(Spread::Single, cx)))
            .on_action(cx.listener(|r, _: &TwoPages, _, cx| r.set_spread(Spread::Two, cx)))
            .on_action(cx.listener(|r, _: &BookView, _, cx| r.set_spread(Spread::Book, cx)))
            .on_action(cx.listener(|r, _: &RotateRight, _, cx| r.rotate(true, cx)))
            .on_action(cx.listener(|r, _: &RotateLeft, _, cx| r.rotate(false, cx)))
            .child({
                let pages = list(self.list.clone(), move |ix, window, cx| {
                    this.update(cx, |r, cx| r.page_element(ix, window, cx))
                })
                .size_full();
                // Editing Markdown: the source beside the live preview.
                let code = self.is_code();
                let body = match self.editor_view(&st, window, cx) {
                    // A data or text file: the editor alone.
                    Some(editor) if code => editor,
                    Some(editor) => self.split_view(editor, pages.into_any_element(), &st, cx),
                    None => pages.into_any_element(),
                };
                let hand = self.hand_on();
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .relative()
                    .when(hand, |d| d.cursor(self.hand_cursor()))
                    // The hand takes a press on the pages (not the scroll
                    // bar) before text selection, links or fields see it.
                    .capture_any_mouse_down(cx.listener(|r, e: &MouseDownEvent, _, cx| {
                        let on_bar = r.bar.get().is_some_and(|b| b.contains(&e.position));
                        // A plain click anywhere on the pages (beside them
                        // too) may turn the page once let go without a drag
                        // (Settings › Reading › Click the page edges, #72).
                        r.zone_click = (e.button == MouseButton::Left
                            && e.click_count == 1
                            && !e.modifiers.modified()
                            && !on_bar
                            && !r.placing
                            && !(r.markup.open && r.markup.tool.is_some())
                            && r.hover_link.is_none()
                            && !r.has_selection()
                            && r.list.viewport_bounds().contains(&e.position)
                            && r.zones_on(cx))
                        .then_some((e.position, false));
                        if e.button == MouseButton::Left
                            && r.hand_on()
                            && !on_bar
                            && r.list.viewport_bounds().contains(&e.position)
                        {
                            r.hand_drag = Some(e.position);
                            if let Some(used) = r.space_hand.as_mut() {
                                *used = true;
                            }
                            cx.stop_propagation();
                            cx.notify();
                        }
                    }))
                    // The click came through: nothing on the page kept it.
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|r, _: &MouseDownEvent, _, _| {
                            if let Some((_, through)) = r.zone_click.as_mut() {
                                *through = true;
                            }
                        }),
                    )
                    .child(body)
                    .children(if code { None } else { self.scroll_bar(&st, cx) })
                    .children(status.map(|s| div().absolute().inset_0().child(s)))
            })
            .children(self.status_bar(&st, cx))
            // Ctrl+wheel zooms. This layer is painted after the list so it sees the
            // wheel first; it has no other handlers, so clicks pass through.
            .child(
                div()
                    .id("wheel-zoom")
                    .absolute()
                    .inset_0()
                    .on_scroll_wheel(cx.listener(|r, e: &ScrollWheelEvent, _, cx| {
                        // A diagram open larger takes the wheel itself.
                        if r.diagram_box.is_some() {
                            return;
                        }
                        r.scrolled = true;
                        // The page moves under the floating cards: they close.
                        r.disarm_peek();
                        if r.link_preview.is_some() {
                            r.close_link_preview(cx);
                        }
                        cx.emit(ReaderEvent::CloseLookup);
                        // A data or text file: the editor scrolls itself. (The
                        // page list it replaced keeps the bounds it had while
                        // loading, which would take the wheel for no one.)
                        // Ctrl+wheel sizes its text, a step per notch (a
                        // touchpad's fine steps add up to one).
                        if r.is_code() {
                            if e.modifiers.control || e.modifiers.platform {
                                let dy = f32::from(e.delta.pixel_delta(px(40.0)).y);
                                r.text_zoom_acc += dy;
                                while r.text_zoom_acc.abs() >= 40.0 {
                                    let up = r.text_zoom_acc > 0.0;
                                    r.text_zoom_acc -= if up { 40.0 } else { -40.0 };
                                    cx.emit(ReaderEvent::TextSize(if up { 1.0 } else { -1.0 }));
                                }
                                cx.stop_propagation();
                            }
                            return;
                        }
                        if e.modifiers.control || e.modifiers.platform {
                            // A pinch (touch screen, touchpad): fine steps,
                            // 200 px for each e-fold of the zoom.
                            if let gpui::ScrollDelta::Pixels(by) = e.delta {
                                r.pinch_zoom((f32::from(by.y) / 200.0).exp(), Some(e.position), cx);
                                cx.stop_propagation();
                                return;
                            }
                            let dy = f32::from(e.delta.pixel_delta(px(20.0)).y);
                            if dy.abs() > 0.5 {
                                r.step_zoom(dy > 0.0, Some(e.position), cx);
                            }
                            cx.stop_propagation();
                            return;
                        }
                        // Sideways (a tilting wheel, Shift+wheel, a touchpad
                        // or touch screen): the pages move when they're wider
                        // than the window. The list itself only scrolls up
                        // and down, so a touchpad's up-and-down part still
                        // goes on to it.
                        let dx = f32::from(e.delta.pixel_delta(px(20.0)).x);
                        if dx != 0.0
                            && r.present.is_none()
                            && r.list.viewport_bounds().contains(&e.position)
                        {
                            r.pan_by(-dx, cx);
                            if matches!(e.delta, gpui::ScrollDelta::Lines(_)) {
                                cx.stop_propagation();
                                return;
                            }
                        }
                        // Pushing on down with the end in view, a few notches
                        // after the pages stopped, opens the next chapter of
                        // a comic series (GitHub #60).
                        let dy = f32::from(e.delta.pixel_delta(px(40.0)).y);
                        if dy < 0.0
                            && r.present.is_none()
                            && r.at_bottom()
                            && r.push_past_end(-dy, r.at_end())
                        {
                            cx.emit(ReaderEvent::PushedPastEnd);
                        }
                        // The pull pill: drawn now, and gone once the push
                        // has paused.
                        if r.end_pull(cx).is_some() {
                            cx.notify();
                            cx.spawn(async move |r, cx| {
                                cx.background_executor()
                                    .timer(PUSH_PAUSE + Duration::from_millis(30))
                                    .await;
                                let _ = r.update(cx, |_, cx| cx.notify());
                            })
                            .detach();
                        }
                        // A mouse wheel turns in notches: glide to where it
                        // scrolls instead of jumping there. A touchpad sends
                        // its own fine steps, which go to the list as they are.
                        let gpui::ScrollDelta::Lines(lines) = e.delta else {
                            return;
                        };
                        if lines.x != 0.0
                            || lines.y == 0.0
                            || r.present.is_some()
                            || !r.list.viewport_bounds().contains(&e.position)
                        {
                            return;
                        }
                        // Settings › Reading › Mouse wheel turns whole pages.
                        if Style::get(cx).wheel_turns_pages && r.md.is_none() {
                            r.wheel_turn(lines.y < 0.0, cx);
                            cx.stop_propagation();
                            return;
                        }
                        // At once when smooth scrolling is off.
                        // How far a line goes: Settings › Reading ›
                        // Smooth scrolling › Scroll distance.
                        let st = Style::get(cx);
                        let mut line = st.wheel_step.line_px();
                        if st.wheel_speed_up {
                            line *= r.wheel_run_speed(lines.y > 0.0);
                        }
                        r.glide_by(-lines.y * line, cx);
                        cx.stop_propagation();
                    })),
            )
            .children(self.sticky_hbar(&st, cx))
            .children(self.page_nav(&st, window, cx))
            .children(self.dock_view(&st, inset, window, cx))
            .children(self.edit_button(&st, cx))
            .children(self.find_bar(&st, window, cx))
            .children(self.placing_banner(&st, cx))
            .children(self.markup_bar(&st, window, cx))
            .children(self.writer(&st, cx))
            .children(self.note_view(&st, cx))
            .children(self.link_preview_view(&st, cx))
            .children(self.diagram_box_view(&st, window, cx))
            .children(self.back_hint_view(&st, cx))
            .children(self.end_pull_view(&st, cx))
            .into_any_element()
    }
}

impl Reader {
    /// Settings › Advanced › Clear cached pages: drop every rendered page;
    /// the visible ones render again on the next frame.
    pub fn drop_cached_pages(&mut self, cx: &mut Context<Self>) {
        self.cache.clear();
        cx.notify();
    }
}

impl Reader {
    /// The page navigator chosen in Settings (DESIGN.md § Scrubber). With
    /// "Hidden", only the Ctrl+G field shows, while it is open.
    /// The navigator's pieces for the chosen style: the page field with a
    /// track, steppers or a total. `None` when nothing shows (Hidden, not editing).
    pub(super) fn nav_parts(
        &self,
        st: &Style,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Vec<AnyElement>> {
        let count = self.page_count().max(1);
        if self.md.is_some() {
            if st.page_nav == PageNav::Hidden {
                return None;
            }
            // How far down it is, from the scroll position itself (the
            // blocks aren't pages; a short document is all in view: 100 %).
            let (fraction, shown) = self.scroll_fraction();
            let percent = if shown >= 0.999 {
                100
            } else {
                (fraction * 100.0).round() as u32
            };
            // As wide as "100 %" whatever it says, the number to the right,
            // so the dock doesn't grow when it reaches 100.
            let read = div()
                .min_w(px(40.0))
                .flex()
                .justify_end()
                .child(format!("{percent} %"))
                .into_any_element();
            // Markdown has no pages: the same styles, in how far through it
            // you are, and the steppers move a screen at a time.
            return Some(match st.page_nav {
                PageNav::Stepper => vec![
                    nav_button("prev-screen", "chevron-left", st)
                        .tip("Up a screen  Page Up")
                        .on_click(cx.listener(|r, _, _, cx| {
                            r.list.scroll_by(px(-r.viewport.1 * 0.9));
                            cx.notify()
                        }))
                        .into_any_element(),
                    read,
                    nav_button("next-screen", "chevron-right", st)
                        .tip("Down a screen  Page Down")
                        .on_click(cx.listener(|r, _, _, cx| {
                            r.list.scroll_by(px(r.viewport.1 * 0.9));
                            cx.notify()
                        }))
                        .into_any_element(),
                ],
                PageNav::Counter => vec![read],
                // The track comes first here: room before it, so the knob
                // at 0 % (it sits half past the track's start) isn't
                // against the dock's edge.
                _ => vec![
                    div()
                        .pl(px(10.0))
                        .pr(px(4.0))
                        .child(self.track_element(st, cx))
                        .into_any_element(),
                    read,
                ],
            });
        }
        let field = self.page_field(st, window, cx);
        Some(match st.page_nav {
            PageNav::Scrubber => vec![
                field,
                self.track_element(st, cx),
                div().child(format!("{count}")).into_any_element(),
            ],
            PageNav::Stepper => vec![
                nav_button("prev-page", "chevron-left", st)
                    .tip("Previous page  Left")
                    .on_click(cx.listener(|r, _, _, cx| r.prev_page(cx)))
                    .into_any_element(),
                field,
                div().child(format!("of {count}")).into_any_element(),
                nav_button("next-page", "chevron-right", st)
                    .tip("Next page  Right")
                    .on_click(cx.listener(|r, _, _, cx| r.next_page(cx)))
                    .into_any_element(),
            ],
            PageNav::Counter => vec![field, div().child(format!("/ {count}")).into_any_element()],
            PageNav::Hidden => {
                self.page_edit.as_ref()?;
                vec![
                    div().child("Go to page").into_any_element(),
                    field,
                    div().child(format!("of {count}")).into_any_element(),
                ]
            }
        })
    }

    /// The page navigator chosen in Settings (DESIGN.md § Scrubber), as its own
    /// floating pill. With the dock at the bottom it lives in the dock instead.
    fn page_nav(&self, st: &Style, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        // At the bottom the navigator is part of the dock, unless minimal mode
        // hides the dock but keeps the navigator.
        let in_dock = st.dock == DockAt::Bottom && st.shows_dock();
        if self.status != Status::Open || in_dock || !st.shows_page_nav() {
            return None;
        }
        let parts = self.nav_parts(st, window, cx)?;
        let corner = st.page_nav == PageNav::Counter;
        let body = div()
            .flex()
            .items_center()
            .gap(px(if corner { 4.0 } else { 10.0 }))
            .h(px(if corner { 30.0 } else { 36.0 }))
            .px(px(if corner { 6.0 } else { 12.0 }))
            // An arrow here, not the page's text cursor beneath.
            .occlude()
            .cursor_default()
            .rounded_full()
            .bg(st.c(|c| c.raised))
            .shadow(st.float())
            .text_size(px(12.0))
            .text_color(st.c(|c| c.muted))
            .children(parts);
        let body = motion::enter(
            body.relative(),
            ("page-nav", st.page_nav as usize),
            st.animations,
            motion::From::Below(8.0),
            motion::BASE,
            std::time::Duration::ZERO,
        );
        let bar = if self.status_bar_shown(st) {
            info::BAR_H
        } else {
            0.0
        };
        let place = div().absolute().bottom(px(18.0 + bar));
        Some(
            if corner {
                place.right(px(22.0)).child(body)
            } else {
                // Editing Markdown: centred on the preview, off the source.
                dock::over_preview(place, self.is_editing() && !self.is_code())
                    .right_0()
                    .flex()
                    .justify_center()
                    .child(body)
            }
            .into_any_element(),
        )
    }

    /// The current page as a field: click it (or Ctrl+G) and type a number.
    /// Enter goes there; Escape or clicking away cancels.
    fn page_field(&self, st: &Style, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let editing = self.page_edit.is_some();
        let focused = self.page_focus.is_focused(window);
        let typed = self.page_edit.clone().unwrap_or_default();
        let current = self.page_label(self.current_page(), st);
        div()
            .id("page-field")
            .key_context(PAGE_FIELD)
            .track_focus(&self.page_focus)
            .on_action(cx.listener(|r, _: &ConfirmPage, window, cx| r.confirm_page(window, cx)))
            .on_action(cx.listener(|r, _: &CancelPage, window, cx| r.cancel_page(window, cx)))
            .on_key_down(cx.listener(Self::on_key_page))
            .on_click(cx.listener(|r, _, window, cx| {
                if r.page_edit.is_none() {
                    r.edit_page(window, cx);
                }
            }))
            .min_w(px(40.0))
            .h(px(24.0))
            .px(px(8.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(7.0))
            .text_size(px(12.0))
            .text_color(st.c(|c| c.text))
            .cursor_text()
            .border_1()
            .border_color(if editing && focused {
                st.c(|c| c.accent)
            } else {
                st.ca(|c| c.line, 0.0)
            })
            .when(editing, |d| d.bg(st.c(|c| c.hover)).shadow(st.well()))
            .when(!editing, |d| d.hover(|d| d.bg(st.hover_bg())))
            .tip("Go to page  Ctrl+G")
            .child(if editing {
                div()
                    .flex()
                    .items_center()
                    .child(if typed.is_empty() {
                        div().text_color(st.c(|c| c.faint)).child(current)
                    } else {
                        div().child(typed)
                    })
                    // Caret.
                    .child(
                        div()
                            .ml(px(1.0))
                            .w(px(1.0))
                            .h(px(14.0))
                            .bg(st.c(|c| c.accent)),
                    )
            } else {
                div().child(current)
            })
            .into_any_element()
    }

    /// The scrubber track: a well with the reading position. Click to jump,
    /// drag to scrub.
    fn track_element(&self, st: &Style, cx: &mut Context<Self>) -> AnyElement {
        let fraction = self.scroll_fraction().0;
        // Shorter in a narrow reading area, so the dock fits without scrolling.
        let vw = self.viewport.0;
        let track_w = if vw > 0.0 && vw < 820.0 {
            if vw < 520.0 {
                (vw - 330.0).clamp(60.0, 100.0)
            } else {
                (vw - 470.0).clamp(100.0, 220.0)
            }
        } else {
            220.0
        };
        let cell = self.track.clone();
        div()
            .id("track")
            .relative()
            .w(px(track_w))
            .h(px(20.0))
            .flex()
            .items_center()
            .cursor_pointer()
            // The wheel moves the knob too (it took nothing before: the dock
            // keeps the wheel from the page under it).
            .on_scroll_wheel(cx.listener(|r, e: &ScrollWheelEvent, _, cx| {
                r.wheel_track(e, cx);
                cx.stop_propagation();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|r, e: &MouseDownEvent, _, cx| {
                    r.dragging = true;
                    r.seek_x(e.position.x, cx);
                    cx.stop_propagation();
                }),
            )
            .child(
                canvas(move |bounds, _, _| cell.set(Some(bounds)), {
                    // A drag that starts on the track follows the pointer
                    // anywhere in the window: the dock floats over the pages,
                    // so the page area never saw the pointer move over it
                    // and a drag did nothing (only clicks jumped).
                    let this = cx.entity().downgrade();
                    move |_, _, window, _| {
                        let reader = this.clone();
                        window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx: &mut App| {
                            if phase != gpui::DispatchPhase::Bubble {
                                return;
                            }
                            let Some(r) = reader.upgrade() else { return };
                            if !r.read(cx).dragging {
                                return;
                            }
                            r.update(cx, |r, cx| {
                                if e.pressed_button == Some(MouseButton::Left) {
                                    r.seek_x(e.position.x, cx);
                                } else {
                                    r.dragging = false;
                                }
                            });
                        });
                        let reader = this.clone();
                        window.on_mouse_event(
                            move |_: &gpui::MouseUpEvent, phase, _, cx: &mut App| {
                                if phase != gpui::DispatchPhase::Bubble {
                                    return;
                                }
                                if let Some(r) = reader.upgrade()
                                    && r.read(cx).dragging
                                {
                                    r.update(cx, |r, _| r.dragging = false);
                                }
                            },
                        );
                    }
                })
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(6.0))
                    .rounded_full()
                    .bg(st.c(|c| c.hover))
                    .shadow(st.well())
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .bottom_0()
                            .w(px(track_w * fraction))
                            .rounded_full()
                            .bg(st.c(|c| c.accent)),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(-4.0))
                            .left(px(track_w * fraction - 7.0))
                            .size(px(14.0))
                            .rounded_full()
                            .bg(st.c(|c| c.text))
                            .shadow(st.elev()),
                    ),
            )
            .into_any_element()
    }
}

fn nav_button(id: &'static str, name: &str, st: &Style) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .size(px(26.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .hover(|d| d.bg(st.hover_bg()))
        .child(
            svg()
                .path(icon(name))
                .size(px(15.0))
                .text_color(st.c(|c| c.muted)),
        )
}

/// Encode a rendered page (BGRA) as PNG.
pub fn png_from_bgra(width: u32, height: u32, mut bgra: Vec<u8>) -> Option<Vec<u8>> {
    for px in bgra.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    let mut out = Vec::new();
    image::ImageEncoder::write_image(
        image::codecs::png::PngEncoder::new(&mut out),
        &bgra,
        width,
        height,
        image::ExtendedColorType::Rgba8,
    )
    .ok()?;
    Some(out)
}

/// A BGRA bitmap as an RGB PNG, for a page saved as a picture: a page is
/// opaque, and leaving out the alpha channel makes the file smaller (about
/// an eighth for a scanned page).
pub fn png_rgb_from_bgra(width: u32, height: u32, bgra: &[u8]) -> Option<Vec<u8>> {
    let rgb: Vec<u8> = bgra
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[b, g, r, _]| [r, g, b])
        .collect();
    let mut out = Vec::new();
    image::ImageEncoder::write_image(
        image::codecs::png::PngEncoder::new(&mut out),
        &rgb,
        width,
        height,
        image::ExtendedColorType::Rgb8,
    )
    .ok()?;
    Some(out)
}

/// A BGRA bitmap as JPEG at `quality` (1-100), on white: JPEG keeps no
/// transparency, and the engine draws pages on white paper anyway.
pub fn jpeg_from_bgra(width: u32, height: u32, bgra: &[u8], quality: u8) -> Option<Vec<u8>> {
    let rgb: Vec<u8> = bgra
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[b, g, r, _]| [r, g, b])
        .collect();
    let mut out = Vec::new();
    image::ImageEncoder::write_image(
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100)),
        &rgb,
        width,
        height,
        image::ExtendedColorType::Rgb8,
    )
    .ok()?;
    Some(out)
}

/// A typed page label ("iv", "A-3") as a page index: the first page whose
/// label is the same, ignoring case.
fn parse_label(text: &str, labels: Option<&[String]>) -> Option<usize> {
    let text = text.trim();
    labels?
        .iter()
        .position(|l| !text.is_empty() && l.trim().eq_ignore_ascii_case(text))
}

/// A typed page number (1-based) as a page index, clamped to the document.
fn parse_page(text: &str, count: usize) -> Option<usize> {
    let n: usize = text.trim().parse().ok()?;
    (n >= 1 && count > 0).then(|| (n - 1).min(count - 1))
}

/// Create a reader for `path` in its own entity.
pub fn open_reader(
    path: PathBuf,
    engine: Arc<dyn DocEngine>,
    library: Arc<dyn Library>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<Reader> {
    cx.new(|cx| Reader::new(path, engine, library, window, cx))
}

/// A code token's colour with the current code palette (Settings previews).
pub fn code_color(st: &Style, kind: kitab_md::TokenKind) -> gpui::Hsla {
    markdown::token_color(st, kind)
}

/// Files Kitab reads as Markdown.
/// Round `el`'s corners, but not those at the spine of a spread: the left
/// page keeps its left corners round, the right page its right ones.
fn round_outer<E: Styled>(el: E, radius: Pixels, side: Option<bool>) -> E {
    match side {
        None => el.rounded(radius),
        Some(true) => el.rounded_tl(radius).rounded_bl(radius),
        Some(false) => el.rounded_tr(radius).rounded_br(radius),
    }
}

/// A key that starts editing a text book: a printable character with no
/// Ctrl, Alt or Cmd, and not one of the reader's own one-key shortcuts
/// (j, k, n, p, h, /, space…), which keep working.
fn starts_typing(k: &gpui::Keystroke) -> bool {
    let m = &k.modifiers;
    if m.control || m.alt || m.platform || m.function {
        return false;
    }
    let Some(ch) = k.key_char.as_deref() else {
        return false;
    };
    let mut chars = ch.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return false;
    };
    !c.is_control()
        && !c.is_whitespace()
        && !matches!(k.key.as_str(), "j" | "k" | "n" | "p" | "h" | "/")
}

/// The language of a data file that opens straight into the editor
/// (`.json`, `.ini`, `.env`, `.log`…). A `.txt` opens as a book.
pub fn code_lang(path: &std::path::Path) -> Option<kitab_md::code::Lang> {
    let book = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("txt"));
    kitab_md::code::Lang::from_path(path).filter(|_| !book)
}

/// Whether a file Kitab couldn't read as a document is text inside
/// (GitHub #88): only one whose extension names no format Kitab knows, so a
/// damaged PDF or EPUB still says it's damaged. Reads the first 64 KB.
fn sniffs_as_text(path: &std::path::Path) -> bool {
    use std::io::Read;
    let known = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| kitab_core::Format::from_extension(e).is_some());
    if known {
        return false;
    }
    let mut head = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(64 << 10).read_to_end(&mut head))
        .is_ok()
        && looks_like_text(&head)
}

/// UTF-8 (a character cut off at the end is fine), no NUL bytes, and
/// hardly any other control characters: what a text file looks like.
/// Empty counts as text.
fn looks_like_text(head: &[u8]) -> bool {
    let valid = match std::str::from_utf8(head) {
        Ok(_) => true,
        Err(e) => e.error_len().is_none(),
    };
    if !valid || head.contains(&0) {
        return false;
    }
    let odd = head
        .iter()
        .filter(|&&b| b < 0x20 && !matches!(b, b'\t' | b'\n' | b'\r' | 0x0c | 0x1b))
        .count();
    odd * 100 <= head.len()
}

#[cfg(test)]
mod text_sniff_tests {
    use super::looks_like_text;

    #[test]
    fn text_is_told_from_binary() {
        assert!(looks_like_text(b"[window]\nwidth=800\r\nname = Kitab\n"));
        assert!(looks_like_text("caf\u{e9} \u{1F600}".as_bytes()));
        assert!(looks_like_text(b""));
        // A character cut off by the 64 KB read is still text.
        assert!(looks_like_text(&"\u{e9}".as_bytes()[..1]));
        assert!(!looks_like_text(b"PK\x03\x04\x00\x00"));
        assert!(!looks_like_text(&[0xff, 0xfe, 0x41, 0x00]));
        assert!(!looks_like_text(b"\x01\x02\x03 mostly control"));
    }
}

/// Whether the file opens in Kitab's own flowing reader: Markdown, or
/// AsciiDoc ([`kitab_md::Syntax`] picks the parser).
pub fn is_markdown_path(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .is_some_and(|e| {
            matches!(
                e.as_str(),
                "md" | "markdown" | "mdown" | "mkd" | "mkdn" | "mdx"
            ) || kitab_md::ASCIIDOC_EXTENSIONS.contains(&e.as_str())
        })
}

#[cfg(test)]
mod spring_tests {
    use super::spring_step;

    /// A glide's steps for `notches` (frame, px) at `dt` a frame.
    fn run(notches: &[(usize, f32)], frames: usize, dt: f32) -> Vec<f32> {
        let (mut left, mut speed, mut steps) = (0.0, 0.0, Vec::new());
        for f in 0..frames {
            for &(at, px) in notches {
                if at == f {
                    left += px;
                }
            }
            let (step, l, v) = spring_step(left, speed, dt);
            (left, speed) = (l, v);
            steps.push(step);
        }
        steps
    }

    #[test]
    fn a_notch_goes_all_the_way_and_no_further() {
        let steps = run(&[(0, 100.0)], 200, 1.0 / 164.0);
        let total: f32 = steps.iter().sum();
        assert!((total - 100.0).abs() < 0.01, "{total}");
        assert!(steps.iter().all(|s| *s >= 0.0), "{steps:?}");
        // Nearly there within 200 ms.
        let early: f32 = steps[..33].iter().sum();
        assert!(early > 95.0, "{early}");
    }

    #[test]
    fn a_notch_mid_glide_does_not_jerk_the_speed() {
        // Notches 70 ms apart at 164 Hz: the step never jumps by more than
        // a little from one frame to the next.
        let steps = run(
            &[(0, 100.0), (11, 100.0), (22, 100.0), (33, 100.0)],
            120,
            1.0 / 164.0,
        );
        let worst = steps
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        assert!(worst < 2.5, "{worst} in {steps:?}");
    }

    #[test]
    fn turning_back_mid_glide_stops_then_goes_back() {
        let steps = run(&[(0, 100.0), (5, -200.0)], 200, 1.0 / 164.0);
        let total: f32 = steps.iter().sum();
        assert!((total + 100.0).abs() < 0.01, "{total}");
    }
}

#[cfg(test)]
mod wheel_tests {
    use super::{track_notch_pages, wheel_run_factor};

    #[test]
    fn a_long_wheel_run_speeds_up_to_three_times() {
        assert_eq!(wheel_run_factor(0.0), 1.0);
        assert_eq!(wheel_run_factor(2.0), 1.0);
        assert!((wheel_run_factor(3.5) - 2.0).abs() < 1e-6);
        assert_eq!(wheel_run_factor(5.0), 3.0);
        assert_eq!(wheel_run_factor(60.0), 3.0);
    }

    #[test]
    fn the_track_moves_a_page_or_one_percent_a_notch() {
        assert_eq!(track_notch_pages(0), 1);
        assert_eq!(track_notch_pages(40), 1);
        assert_eq!(track_notch_pages(199), 1);
        assert_eq!(track_notch_pages(600), 6);
    }
}

/// How far the wheel pushes past the end before the next comic chapter
/// opens (`push_past_end`), and the pause that starts the push over.
const PUSH_FIRM: f32 = 720.0;
const PUSH_PAUSE: Duration = Duration::from_millis(400);

/// The zoom a document new to Kitab opens at. Settings › Reading's
/// choice, except that a comic left at Fit width (the default) opens with
/// its whole page in the window: a comic page as wide as the window is far
/// taller than it, and its scans' sizes made it open at 200 % and more
/// (GitHub #87). A webtoon's strips, much taller than wide, still fit the
/// width.
fn first_zoom(
    open: crate::settings::OpenZoom,
    format: kitab_core::Format,
    first_page: Option<SizePt>,
) -> ZoomMode {
    let comic = matches!(
        format,
        kitab_core::Format::Cbz | kitab_core::Format::Cbr | kitab_core::Format::Cb7
    );
    let strip = first_page.is_some_and(|s| s.w > 0.0 && s.h > 2.0 * s.w);
    if comic && !strip && open == crate::settings::OpenZoom::FitWidth {
        ZoomMode::FitPage
    } else {
        open.mode()
    }
}

#[cfg(test)]
mod first_zoom_tests {
    use super::{SizePt, ZoomMode, first_zoom};
    use crate::settings::OpenZoom;
    use kitab_core::Format;

    #[test]
    fn a_comic_opens_whole_unless_it_is_a_strip_or_asked_otherwise() {
        let page = Some(SizePt { w: 600.0, h: 900.0 });
        let strip = Some(SizePt {
            w: 600.0,
            h: 4000.0,
        });
        assert_eq!(
            first_zoom(OpenZoom::FitWidth, Format::Cbz, page),
            ZoomMode::FitPage
        );
        assert_eq!(
            first_zoom(OpenZoom::FitWidth, Format::Cbr, page),
            ZoomMode::FitPage
        );
        assert_eq!(
            first_zoom(OpenZoom::FitWidth, Format::Cb7, None),
            ZoomMode::FitPage
        );
        // A webtoon's strip still fits the width.
        assert_eq!(
            first_zoom(OpenZoom::FitWidth, Format::Cbz, strip),
            ZoomMode::FitWidth
        );
        // A choice other than the default is kept.
        assert_eq!(
            first_zoom(OpenZoom::ActualSize, Format::Cbz, page),
            ZoomMode::ActualSize
        );
        // Other files as before.
        assert_eq!(
            first_zoom(OpenZoom::FitWidth, Format::Pdf, page),
            ZoomMode::FitWidth
        );
    }
}

#[cfg(test)]
mod page_field_tests {
    use super::parse_page;

    #[test]
    fn page_numbers_are_one_based_and_clamped() {
        assert_eq!(parse_page("1", 40), Some(0));
        assert_eq!(parse_page(" 12 ", 40), Some(11));
        assert_eq!(parse_page("999", 40), Some(39));
        assert_eq!(parse_page("0", 40), None);
        assert_eq!(parse_page("", 40), None);
        assert_eq!(parse_page("3", 0), None);
    }
}

/// Whether an arrow key moves forward through the book.
fn page_arrow_goes_forward(right: bool, right_to_left: bool) -> bool {
    right != right_to_left
}

#[cfg(test)]
mod glide_pace_tests {
    use super::GlidePace;

    /// Frames built a little early or late around a 160 Hz beat (as
    /// measured while scrolling: 7.8 ms, then 4.5 ms, ...).
    fn jittery(n: usize) -> Vec<f32> {
        let p = 1.0 / 160.0;
        (0..n)
            .map(|i| p + [0.0015, -0.0015, 0.0008, -0.0008, 0.0][i % 5])
            .collect()
    }

    #[test]
    fn it_learns_the_screen_and_steps_whole_frames_of_it() {
        let mut pace = GlidePace::default();
        for raw in jittery(60) {
            pace.step_time(Some(raw));
        }
        assert!(
            (pace.period - 1.0 / 160.0).abs() < 0.0003,
            "{}",
            pace.period
        );
        // Learned, every frame steps the same time however early or late it
        // was built: the motion keeps to the screen's beat.
        let steps: Vec<f32> = jittery(10)
            .into_iter()
            .map(|raw| pace.step_time(Some(raw)))
            .collect();
        let (lo, hi) = steps
            .iter()
            .fold((f32::MAX, 0.0f32), |(lo, hi), s| (lo.min(*s), hi.max(*s)));
        assert!(hi - lo < 0.0003, "{steps:?}");
        // A missed frame counts as two.
        let two = pace.step_time(Some(2.0 / 160.0 + 0.001));
        assert!((two - 2.0 / 160.0).abs() < 0.0005, "{two}");
    }

    #[test]
    fn it_settles_on_a_fast_screen_within_a_few_frames() {
        // From the 60 Hz guess: the first jittery 160 Hz frames put it close.
        let mut pace = GlidePace::default();
        for raw in jittery(3) {
            pace.step_time(Some(raw));
        }
        let off = (pace.period * 160.0 - 1.0).abs();
        assert!(off < 0.15, "{}", pace.period);
        // At 60 frames a second on a 160 Hz screen (every third frame).
        let mut pace = GlidePace::default();
        for _ in 0..5 {
            pace.step_time(Some(3.0 / 160.0));
        }
        let step = pace.step_time(Some(3.0 / 160.0 + 0.0008));
        assert!((step - 3.0 / 160.0).abs() < 0.001, "{step}");
    }

    #[test]
    fn the_first_step_is_one_frame() {
        let mut pace = GlidePace {
            period: 1.0 / 160.0,
            ..GlidePace::default()
        };
        assert_eq!(pace.step_time(None), 1.0 / 160.0);
        // A long pause (the window was hidden) is capped, not a jump.
        assert!(pace.step_time(Some(5.0)) <= 0.05);
    }
}

#[cfg(test)]
mod arrow_tests {
    #[test]
    fn arrows_follow_the_reading_direction() {
        use super::page_arrow_goes_forward as forward;
        assert!(forward(true, false) && !forward(false, false));
        // Right to left: the left arrow is the next page.
        assert!(forward(false, true) && !forward(true, true));
    }
}
