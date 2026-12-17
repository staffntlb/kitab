// SPDX-License-Identifier: AGPL-3.0-or-later

//! What sits on top of a page bitmap: links (fetched once the page has drawn)
//! and the page's characters for text selection (fetched when the pointer
//! first moves over the page). Both are kept for pages near the current one
//! only (AGENTS.md rule 5).

use super::Reader;
use super::geom::rect_to_view;
use crate::style::Style;
use crate::tooltip::Tip;
use gpui::{
    AnyElement, AppContext, Context, CursorStyle, InteractiveElement, IntoElement, ListOffset,
    Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};
use kitab_core::{Link, LinkTarget, RectPt, TextChar};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// Pages kept either side of the current one when the maps are trimmed.
const KEEP: u32 = 12;
/// Trim once a map holds this many pages.
const TRIM_AT: usize = 40;

#[derive(Default)]
pub(super) struct Layers {
    pub links: HashMap<u32, Rc<Vec<Link>>>,
    pub links_pending: HashSet<u32>,
    pub chars: HashMap<u32, Rc<Vec<TextChar>>>,
    pub chars_pending: HashSet<u32>,
    /// Each page's pictures that open on their own (GitHub #81), fetched
    /// with its characters.
    pub pictures: HashMap<u32, Rc<Vec<RectPt>>>,
    pub pictures_pending: HashSet<u32>,
    /// Each page's links ready to draw, worked out once: telling a footnote
    /// mark from a link scans the page's characters, which on every frame
    /// cost links × characters. Kept with whether the characters were known
    /// then; they arriving later means working it out again.
    pub link_info: std::cell::RefCell<HashMap<u32, PageLinks>>,
}

/// A page's links ready to draw, and whether its characters were known.
type PageLinks = (bool, Rc<Vec<LinkInfo>>);

/// A link as drawn: its target and its tooltip (which says whether it's a footnote mark).
pub(super) struct LinkInfo {
    link: Link,
    tip: SharedString,
}

impl Layers {
    fn trim(&mut self, around: u32) {
        let near = |p: &u32| p.abs_diff(around) <= KEEP;
        if self.links.len() > TRIM_AT {
            self.links.retain(|p, _| near(p));
        }
        if self.chars.len() > TRIM_AT {
            self.chars.retain(|p, _| near(p));
        }
        if self.pictures.len() > TRIM_AT {
            self.pictures.retain(|p, _| near(p));
        }
        let info = self.link_info.get_mut();
        if info.len() > TRIM_AT {
            info.retain(|p, _| near(p));
        }
    }
}

/// Schemes a link may open. Anything else in a document (file:, javascript:,
/// custom handlers) is ignored (AGENTS.md rule 11).
pub(super) fn safe_uri(uri: &str) -> bool {
    let lower = uri.trim().to_ascii_lowercase();
    ["http://", "https://", "mailto:"]
        .iter()
        .any(|s| lower.starts_with(s))
}

impl Reader {
    /// Fetch page `ix`'s links once (after its bitmap is in).
    pub(super) fn ensure_links(&mut self, ix: u32, cx: &mut Context<Self>) {
        let Some(doc) = self.doc else { return };
        if self.layers.links.contains_key(&ix) || !self.layers.links_pending.insert(ix) {
            return;
        }
        let engine = self.engine.clone();
        cx.spawn(async move |this, cx| {
            let links = cx
                .background_spawn(async move { engine.links(doc, ix) })
                .await;
            let _ = this.update(cx, |r, cx| {
                r.layers.links_pending.remove(&ix);
                r.layers.link_info.get_mut().remove(&ix);
                r.layers.links.insert(ix, Rc::new(links));
                r.layers.trim(r.current_page() as u32);
                cx.notify();
            });
        })
        .detach();
    }

    /// Fetch page `ix`'s characters once (the pointer is over it).
    pub(super) fn ensure_chars(&mut self, ix: u32, cx: &mut Context<Self>) {
        let Some(doc) = self.doc else { return };
        if self.layers.chars.contains_key(&ix) || !self.layers.chars_pending.insert(ix) {
            return;
        }
        let engine = self.engine.clone();
        cx.spawn(async move |this, cx| {
            let chars = cx
                .background_spawn(async move { engine.page_chars(doc, ix) })
                .await;
            let _ = this.update(cx, |r, cx| {
                r.layers.chars_pending.remove(&ix);
                r.layers.chars.insert(ix, Rc::new(chars));
                r.layers.trim(r.current_page() as u32);
                r.speech_chars_in(ix, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Fetch where page `ix`'s pictures are once (the pointer is over it),
    /// so a right-click on one can open it.
    pub(super) fn ensure_pictures(&mut self, ix: u32, cx: &mut Context<Self>) {
        let Some(doc) = self.doc else { return };
        if self.md.is_some()
            || self.layers.pictures.contains_key(&ix)
            || !self.layers.pictures_pending.insert(ix)
        {
            return;
        }
        let engine = self.engine.clone();
        cx.spawn(async move |this, cx| {
            let pictures = cx
                .background_spawn(async move { engine.page_pictures(doc, ix) })
                .await;
            let _ = this.update(cx, |r, cx| {
                r.layers.pictures_pending.remove(&ix);
                r.layers.pictures.insert(ix, Rc::new(pictures));
                r.layers.trim(r.current_page() as u32);
                // The pointer over one shows the arrow, not the text cursor.
                cx.notify();
            });
        })
        .detach();
    }

    /// The picture under window point `at`, as (page, its index on the
    /// page): the one drawn last when they overlap.
    pub(super) fn picture_at(&self, at: gpui::Point<gpui::Pixels>) -> Option<(u32, usize)> {
        let n = self.page_count();
        let here = self.current_page();
        let ix = (here.saturating_sub(2)..(here + 4).min(n))
            .find(|&ix| self.sheet_bounds(ix).is_some_and(|b| b.contains(&at)))?;
        let p = self.page_point(ix, at)?;
        let pictures = self.layers.pictures.get(&(ix as u32))?;
        pictures
            .iter()
            .rposition(|r| p.x >= r.x && p.x <= r.x + r.w && p.y >= r.y && p.y <= r.y + r.h)
            .map(|i| (ix as u32, i))
    }

    /// Follow a link: a page in this document (remembered for Alt+Left), or a
    /// web or mail address in the system browser.
    pub(super) fn follow(&mut self, target: &LinkTarget, cx: &mut Context<Self>) {
        match target {
            LinkTarget::Page { page, y } => {
                let from = self.current_page();
                self.jump_to_spot(*page, *y, cx);
                self.offer_back(from, cx);
            }
            LinkTarget::Uri(uri) if safe_uri(uri) => cx.open_url(uri),
            LinkTarget::Uri(_) => {}
            LinkTarget::File { path, page } => {
                let path = self.linked_path(path);
                if path.is_file() {
                    cx.emit(super::ReaderEvent::OpenLinked { path, page: *page });
                } else {
                    let name = path.file_name().map_or_else(
                        || path.display().to_string(),
                        |n| n.to_string_lossy().into_owned(),
                    );
                    cx.emit(super::ReaderEvent::Message(format!(
                        "Can't find {name}, the file this link opens"
                    )));
                }
            }
        }
    }

    /// Where a link to another file points: a relative path is taken from
    /// this document's folder.
    pub(super) fn linked_path(&self, path: &str) -> std::path::PathBuf {
        linked_path(&self.path, path)
    }

    /// Go to `page` (remembered for Alt+Left), with the spot `y` points
    /// down it, when known, just under the top of the view: a link's or a
    /// contents entry's heading, not only its page.
    pub fn jump_to_spot(&mut self, page: u32, y: Option<f32>, cx: &mut Context<Self>) {
        let page = page as usize;
        self.jump(page, cx);
        let Some(y) = y.filter(|_| self.md.is_none()) else {
            return;
        };
        let page = page.min(self.page_count().saturating_sub(1));
        let ppt = self.px_per_pt(page);
        let size = self.raw_page_size(page);
        let at = kitab_core::RectPt {
            x: 0.0,
            y,
            w: 0.0,
            h: 0.0,
        };
        let view = rect_to_view(at, size, self.rotation, ppt);
        self.list.scroll_to(ListOffset {
            item_ix: self.row_lead(page),
            offset_in_item: px((self.sheet_top_pad(page) + view.y - 12.0).max(0.0)),
        });
    }

    /// Where the contents list should say you are, finer than a page: the
    /// page, and how far down it the top of the view is, in page points.
    /// No spot while the page's top is in view (or the page is turned, or
    /// in Markdown), when the page's first entry counts as reached.
    pub fn contents_spot(&self) -> (u32, Option<f32>) {
        let page = self.contents_position();
        if self.md.is_some() || !self.rotation.is_multiple_of(360) {
            return (page as u32, None);
        }
        let Some(b) = self.list.bounds_for_item(self.row_lead(page)) else {
            return (page as u32, None);
        };
        let view = self.list.viewport_bounds();
        let lo = view.top() + px(self.top_inset);
        let sheet = b.top() + px(self.sheet_top_pad(page));
        if sheet >= lo - px(1.0) {
            return (page as u32, None);
        }
        // A heading just under the top edge, where a jump puts it, counts.
        let down = f32::from(lo - sheet) + 24.0;
        (page as u32, Some(down / self.px_per_pt(page).max(0.0001)))
    }

    /// Page `ix`'s pictures, where the pointer is the arrow, not the text
    /// cursor of the page around them. Only while the page selects text: a
    /// markup tool's crosshair or the hand stays over them too.
    pub(super) fn picture_marks(&self, ix: usize, ppt: f32) -> Vec<AnyElement> {
        if self.hand_on() || self.placing || self.markup.open && self.markup.tool.is_some() {
            return Vec::new();
        }
        let Some(pictures) = self.layers.pictures.get(&(ix as u32)) else {
            return Vec::new();
        };
        let size = self.raw_page_size(ix);
        pictures
            .iter()
            .map(|&rect| {
                let r = rect_to_view(rect, size, self.rotation, ppt);
                div()
                    .absolute()
                    .left(px(r.x))
                    .top(px(r.y))
                    .w(px(r.w))
                    .h(px(r.h))
                    .cursor(CursorStyle::Arrow)
                    .into_any_element()
            })
            .collect()
    }

    /// Clickable areas for page `ix`'s links.
    pub(super) fn link_marks(
        &self,
        ix: usize,
        ppt: f32,
        st: &Style,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let page = ix as u32;
        let Some(links) = self.layers.links.get(&page).cloned() else {
            return Vec::new();
        };
        let size = self.raw_page_size(ix);
        // The page's characters (loaded once the pointer is over it) tell a
        // footnote mark from a link to another page.
        let chars = self.layers.chars.get(&page).cloned();
        let cached = self
            .layers
            .link_info
            .borrow()
            .get(&page)
            .filter(|(knew_chars, _)| *knew_chars == chars.is_some())
            .map(|(_, info)| info.clone());
        let info = cached.unwrap_or_else(|| {
            let info: Rc<Vec<LinkInfo>> = Rc::new(
                links
                    .iter()
                    .map(|link| {
                        let note = chars.as_ref().is_some_and(|c| {
                            kitab_core::notes::is_note_mark(&kitab_core::notes::text_in(
                                c, link.rect,
                            ))
                        });
                        let tip: SharedString = match &link.target {
                            LinkTarget::Page { .. } if note => "Show the note".into(),
                            LinkTarget::Page { page, .. } => {
                                format!("Go to page {}", page + 1).into()
                            }
                            LinkTarget::Uri(u) if safe_uri(u) => u.clone().into(),
                            LinkTarget::Uri(_) => "Kitab doesn't open this kind of link".into(),
                            LinkTarget::File { path, page } => {
                                let path = self.linked_path(path);
                                let name = path.file_name().map_or_else(
                                    || path.display().to_string(),
                                    |n| n.to_string_lossy().into_owned(),
                                );
                                match page {
                                    Some(p) => format!("Open {name} at page {}", p + 1).into(),
                                    None => format!("Open {name}").into(),
                                }
                            }
                        };
                        LinkInfo {
                            link: link.clone(),
                            tip,
                        }
                    })
                    .collect(),
            );
            self.layers
                .link_info
                .borrow_mut()
                .insert(page, (chars.is_some(), info.clone()));
            info
        });
        info.iter()
            .enumerate()
            .map(|(i, LinkInfo { link, tip })| {
                let r = rect_to_view(link.rect, size, self.rotation, ppt);
                let link = link.clone();
                // A link within the document says how to preview it.
                let previews = st.link_preview && matches!(link.target, LinkTarget::Page { .. });
                let tip = if previews && tip.starts_with("Go to page") {
                    SharedString::from(format!(
                        "{tip} · Hold {} to preview",
                        crate::shortcuts::for_os("Ctrl+").trim_end_matches('+')
                    ))
                } else {
                    tip.clone()
                };
                div()
                    .id(("link", ix * 10_000 + i))
                    .absolute()
                    .left(px(r.x))
                    .top(px(r.y))
                    .w(px(r.w))
                    .h(px(r.h))
                    .rounded(px(2.0))
                    .cursor(CursorStyle::PointingHand)
                    .hover(|d| d.bg(st.c(|c| c.accent).opacity(0.12)))
                    .tip(tip)
                    .on_click({
                        let link = link.clone();
                        cx.listener(move |r, e: &gpui::ClickEvent, window, cx| {
                            // Ctrl+click (Cmd+click on a Mac, where Ctrl+click
                            // is a right-click) previews; a plain click goes.
                            if peek_held(&e.modifiers()) && previews {
                                window.focus(&r.focus);
                                r.close_note(cx);
                                r.preview_link(&link, ix, e.position(), window.scale_factor(), cx);
                            } else {
                                r.click_link(ix, link.clone(), e.position(), cx)
                            }
                        })
                    })
                    // Pointed at with Ctrl (Cmd) held: the card, after a moment.
                    .on_hover({
                        let link = link.clone();
                        cx.listener(move |r, over: &bool, _, _| {
                            if *over {
                                r.hover_link = Some((ix, link.clone()));
                            } else if r
                                .hover_link
                                .as_ref()
                                .is_some_and(|(i, l)| *i == ix && l.rect == link.rect)
                            {
                                r.hover_link = None;
                            }
                        })
                    })
                    .on_mouse_move({
                        let link = link.clone();
                        cx.listener(move |r, e: &MouseMoveEvent, window, cx| {
                            if previews && peek_held(&e.modifiers) {
                                r.arm_peek(ix, &link, window, cx);
                            }
                        })
                    })
                    // Right-click on a link within the document: where it
                    // goes, in a card (#36). A link out of it gets the page
                    // menu, which starts with its items (Copy link…).
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |r, e: &MouseDownEvent, window, cx| {
                            if let LinkTarget::Uri(uri) = &link.target {
                                let text = r
                                    .layers
                                    .chars
                                    .get(&page)
                                    .map(|c| kitab_core::notes::text_in(c, link.rect))
                                    .unwrap_or_default();
                                r.set_menu_target(super::MenuTarget::Link {
                                    uri: uri.clone(),
                                    text,
                                });
                                return;
                            }
                            // Settings › Reading › Link previews (on unless
                            // turned off); off, the page menu as before.
                            if matches!(link.target, LinkTarget::Page { .. })
                                && Style::get(cx).link_preview
                            {
                                cx.stop_propagation();
                                // Keys come to this tab, so Escape closes it.
                                window.focus(&r.focus);
                                r.close_note(cx);
                                r.preview_link(&link, ix, e.position, window.scale_factor(), cx);
                            }
                        }),
                    )
                    .into_any_element()
            })
            .collect()
    }
}

/// The file a link to `path` opens, from the document at `doc`: a relative
/// path from the document's folder, with a Windows document's backslashes
/// read as folder separators on other systems too.
fn linked_path(doc: &std::path::Path, path: &str) -> std::path::PathBuf {
    let path = if cfg!(windows) {
        path.to_string()
    } else {
        path.replace('\\', "/")
    };
    let dir = doc.parent().unwrap_or(std::path::Path::new(""));
    dir.join(path)
}

/// The key that previews a link: Ctrl, or Cmd on a Mac (where Ctrl+click
/// is a right-click).
pub(super) fn peek_held(m: &Modifiers) -> bool {
    if cfg!(target_os = "macos") {
        m.platform
    } else {
        m.control
    }
}

#[cfg(test)]
mod tests {
    use super::{linked_path, safe_uri};
    use std::path::{Path, PathBuf};

    #[test]
    fn links_to_files_are_found_from_the_documents_folder() {
        let doc = Path::new("/books/set/one.pdf");
        assert_eq!(
            linked_path(doc, "two.pdf"),
            PathBuf::from("/books/set/two.pdf")
        );
        assert_eq!(
            linked_path(doc, "../other/three.pdf"),
            PathBuf::from("/books/set/../other/three.pdf")
        );
        assert_eq!(
            linked_path(doc, "/elsewhere/four.pdf"),
            PathBuf::from("/elsewhere/four.pdf")
        );
        #[cfg(not(windows))]
        assert_eq!(
            linked_path(doc, "sub\\five.pdf"),
            PathBuf::from("/books/set/sub/five.pdf")
        );
    }

    #[test]
    fn only_web_and_mail_links_open() {
        assert!(safe_uri("https://kitab.t21.dev"));
        assert!(safe_uri("HTTP://example.com"));
        assert!(safe_uri("mailto:someone@example.com"));
        assert!(!safe_uri("file:///C:/Windows/system32/calc.exe"));
        assert!(!safe_uri("javascript:alert(1)"));
        assert!(!safe_uri("ms-settings:"));
        assert!(!safe_uri("\\\\server\\share\\x.exe"));
    }
}
