// SPDX-License-Identifier: AGPL-3.0-or-later

//! The window: title bar with Home and tabs, header row, contents sidebar and the
//! reader (DESIGN.md § Components, "Docked" shell, D10).

use crate::actions::*;
use crate::engine::DocEngine;
use crate::icons::icon;
use crate::library::{Library, RecentItem, SessionTab};
use crate::menu::{self, MenuItem, OpenMenu, Tool};
use crate::motion;
use crate::reader::{Reader, ReaderEvent, open_reader};
use crate::settings::TabsAt;
use crate::settings_view::{self, HexState, Section, SystemInfo};
use crate::style::Style;
use crate::tooltip::Tip;
use gpui::{
    AnimationExt, AnyElement, App, AppContext, ClipboardItem, Context, ElementId, Entity,
    ExternalPaths, FocusHandle, Focusable, FontWeight, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, ParentElement, PathPromptOptions, Pixels, Point,
    Render, SharedString, StatefulInteractiveElement, Styled, Subscription, Window,
    WindowControlArea, anchored, deferred, div, point, prelude::FluentBuilder, px, svg,
};
use kitab_core::{OutlineItem, ZoomMode};
use kitab_md::code::Lang;
use kitab_theme::{Accent, AccentPreset, Theme};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

mod arrange_ui;
mod chapters_pane;
mod combine;
pub mod export_images;
mod home_pick;
mod home_ui;
mod library_ui;
mod lookup_card;
mod menu_bar;
mod next_book;
mod series;
pub(crate) use menu_bar::init_native as init_native_menu;
mod info_ui;
mod page_tools_ui;
mod palette_ui;
mod password_ui;
mod print_ui;
mod recovery_ui;
mod save_diagram;
mod save_page;
mod shelves_ui;
mod side_peek;
mod side_search;
mod sidebar_size;
mod sign_ui;
mod signatures_ui;
mod system;
pub(crate) mod title_actions;
mod tools_ui;
mod trash_file;
mod zoom_ui;
pub use system::VERSION;
use tools_ui::ToolsState;

/// Writes settings.json (the app passes it in; called off the UI thread).
/// The typography panel's height, near enough to place it above the dock.
const TYPE_MENU_H: f32 = 182.0;
/// The read-aloud panel's height, likewise.
const SPEECH_MENU_H: f32 = 318.0;

pub struct SettingsSink(pub Arc<dyn Fn(String) + Send + Sync>);

/// The title bar is too narrow for its buttons this frame: the dock shows
/// them again (only More stays up top).
pub struct TitleSqueezed(pub bool);
impl gpui::Global for TitleSqueezed {}
impl gpui::Global for SettingsSink {}

/// Closed tabs remembered for Ctrl+Shift+T.
const CLOSED_MAX: usize = 20;

/// Line height of a Marks panel row's text, in pixels.
const MARK_TEXT_LINE: f32 = 17.0;
/// How long after it opens a tab may still slide in: its slide takes
/// [`motion::BASE`] from its first frame, with room for a slow first frame.
const TAB_FRESH: std::time::Duration = std::time::Duration::from_millis(600);

pub struct Workspace {
    /// The next book offered at the end of one (`next_book.rs`).
    next_book: Option<next_book::Offer>,
    /// The next chapter looked for at the end of a comic (`series.rs`).
    chapter_hunt: Option<next_book::Hunt>,
    /// The open comic's series' chapters, for the sidebar.
    chapters: chapters_pane::Chapters,
    /// Del pressed once on a book: pressed again, it goes to the trash (`trash_file.rs`).
    trash_armed: Option<trash_file::Armed>,
    /// The menu bar's menu that is open (see `menu_bar.rs`).
    bar_open: Option<usize>,
    /// Where the menu bar's titles are on screen, from the last frame.
    bar_bounds: Rc<std::cell::Cell<[gpui::Bounds<Pixels>; menu_bar::COUNT]>>,
    /// Alt is held: the menu bar underlines the letters that open its menus.
    alt_down: bool,
    /// `KITAB_TRACE_UI=1`: log the time between frames to stderr (perf work on menus, dialogs, Settings).
    ui_trace: Option<std::cell::Cell<std::time::Instant>>,
    engine: Arc<dyn DocEngine>,
    library: Arc<dyn Library>,
    recent: Vec<RecentItem>,
    tabs: Vec<Entity<Reader>>,
    /// `None` shows Home.
    active: Option<usize>,
    sidebar: bool,
    focus: FocusHandle,
    subs: Vec<Subscription>,
    /// The open menu (⋯ or a right click), and one fading out.
    menu: Option<OpenMenu>,
    menu_closing: Option<OpenMenu>,
    /// Look up's Wikipedia or Wiktionary card, and what it has fetched.
    card: lookup_card::Card,
    menu_serial: u64,
    /// The Settings modal, and one fading out.
    settings: Option<Section>,
    settings_closing: Option<Section>,
    settings_section: Section,
    settings_serial: u64,
    overlay_focus: FocusHandle,
    /// After a click ends keyboard navigation: check where focus went.
    focus_check: bool,
    /// A tab just closed, narrowing to nothing where it was (index, width,
    /// title, icon, serial).
    tab_ghost: Option<(usize, f32, String, &'static str, u64)>,
    tab_ghost_serial: u64,
    /// Settings › Advanced asked for the guide; opened on the next frame
    /// (opening a tab needs the window).
    welcome_pending: bool,
    /// Home's list, covers and scroll bar (home_ui.rs).
    home: home_ui::HomeView,
    /// The cards picked on Home (GitHub #84).
    home_pick: home_pick::Picked,
    /// Focus mode with the sidebar called back (Ctrl+B or the corner
    /// button); focus mode itself stays on.
    focus_sidebar: bool,
    /// Built-in and user themes, read when Settings opens.
    themes: Vec<Theme>,
    /// User theme files that couldn't be used, and why (Settings shows them).
    theme_problems: Vec<String>,
    closed: Vec<PathBuf>,
    /// The sidebar is sliding shut; it leaves the layout when that ends.
    sidebar_closing: bool,
    /// Bumped on each open so the slide and the row stagger replay; 0 = no motion
    /// (the start-up layout must match the first frame exactly).
    sidebar_serial: u64,
    /// The closed sidebar shown over the page while the pointer is at it
    /// (GitHub #62, Settings › Appearance › Sidebar).
    side_peek: side_peek::SidePeek,
    /// The first Contents row in view when the sidebar last opened (its
    /// serial, the row): the rows' stagger counts from it for as long as that
    /// opening lasts. Counted afresh from each frame's first row, a row's
    /// delay changed as the list scrolled, and GPUI, finding an entrance with
    /// fewer steps than the one it had begun, crashed (GitHub #77).
    toc_stagger_from: (u64, usize),
    /// The contents list as a view of its own, so a frame that only moves
    /// the page (smooth scrolling draws at the display's rate, 160 frames a
    /// second on some screens) reuses it instead of building every row
    /// again: that was nearly half of each frame.
    toc_view: Option<Entity<TocView>>,
    /// The contents list's scroll, and the sidebar pane's (Marks, Bookmarks,
    /// Signatures): the wheel moves them further than the page (see
    /// [`Workspace::wheel_sidebar`]).
    toc_scroll: gpui::UniformListScrollHandle,
    side_scroll: gpui::ScrollHandle,
    /// What the contents list last showed; it's built afresh when this
    /// changes, and reused while it doesn't.
    toc_key: Option<TocKey>,
    /// The document the contents list is for, set as the sidebar draws.
    toc_reader: Option<Entity<Reader>>,
    /// The page each row of the contents list last built points at: which
    /// entry is ringed is worked out from these, so scrolling within a
    /// section reuses the list instead of building it again per page.
    toc_pages: Vec<Option<(u32, Option<f32>)>>,
    /// The contents list's rows, built when it changes, drawn as they
    /// scroll into view.
    toc_data: Option<Rc<TocData>>,
    /// Bumped when a section is folded or unfolded.
    toc_folds: u64,
    /// The search field over Contents and Bookmarks.
    side_search: side_search::SideSearch,
    /// Frames in a row that panicked (the frame guard in `render`).
    panics_in_row: u32,
    /// Kitab draws its own window buttons (`own_window_buttons`), as of
    /// the latest frame.
    own_buttons: bool,
    /// Too many panics: the window shows only "restart", and closing it
    /// keeps the unsaved work for the next start.
    crashed: bool,
    /// Bumped whenever the look changes (theme, density, text size…).
    style_serial: u64,
    _style_watch: Subscription,
    home_serial: u64,
    /// Set after the first frame: tabs opened later fade in.
    booted: bool,
    /// Tabs the user opened in the last moment, with when: only these slide
    /// in. Restored tabs and tabs already showing don't (GPUI forgets an
    /// element's animation when its place in the window changes, which
    /// would replay it).
    fresh_tabs: Vec<(gpui::EntityId, std::time::Instant)>,
    hex: HexState,
    tools: ToolsState,
    /// The tab strip scrolls sideways once tabs reach their minimum width.
    tab_scroll: gpui::ScrollHandle,
    /// Scroll the active tab into view on the next frame (it may not be laid out yet).
    reveal_tab: bool,
    /// The tab showing, and the one that showed before it: out of sight,
    /// the one left last keeps its pages sharp (reader/park.rs).
    shown_tab: Option<gpui::EntityId>,
    left_tab: Option<gpui::EntityId>,
    /// The width the tabs got last frame (crowded tabs fill the strip).
    tab_w: f32,
    /// How many tabs there were last frame: the strip's measured width is
    /// for that many.
    tab_n: usize,
    /// Tabs pinned to the front of the strip: always the first this many
    /// (`MAX_PINNED` at most), drawn before the strip's scrolling part.
    pinned_n: usize,
    /// The strip's lined-up scroll offset, held for up to this many frames.
    tab_snap: Option<(f32, u32)>,
    /// The strip gliding sideways (its arrows, the wheel over it): where to
    /// and when it last moved.
    tab_glide: Option<(f32, Option<std::time::Instant>)>,
    /// Minimal mode: the pointer is at the top edge, so the window buttons show.
    peek: bool,
    /// Focus mode: when the pointer last moved. Still for `FOCUS_POINTER_IDLE`,
    /// the pointer and the corner buttons hide until it moves again.
    pointer_moved: std::time::Instant,
    /// A timer is waiting to look whether the pointer has gone still (one at
    /// a time, however often the pointer moves).
    pointer_timer: bool,
    /// What the sidebar shows for the document: contents or marks.
    side_pane: SidePane,
    /// Settings › File types, Advanced and About, and the update check.
    system: SystemInfo,
    /// The command palette (Ctrl+K), when open.
    palette: Option<palette_ui::Palette>,
    /// keymap.json's modified time when last read.
    keymap_mtime: Option<std::time::SystemTime>,
    /// keymap.json as last read (or its mistake), for Settings › Shortcuts.
    keymap_user: Result<Vec<crate::keymap::UserBinding>, String>,
    /// Settings › Shortcuts' editor.
    keys_ed: crate::settings_view::KeysEd,
    /// The window was full screen before presenting (it stays so after).
    was_fullscreen: bool,
    /// Focus mode put the window full screen, so leaving it goes back
    /// (GitHub #46). A window that was full screen already stays so.
    focus_fullscreen: bool,
    /// The next book opens presenting, from a book that was (`next_book.rs`).
    present_carried: bool,
    /// The sidebar's width this frame: its full width, or less in a narrow
    /// window so the page keeps most of it.
    sidebar_w: f32,
    /// The sidebar's edge being dragged (`sidebar_size.rs`).
    side_drag: Option<sidebar_size::SideDrag>,
    /// When the window opened: the splash goes after a few seconds whatever
    /// the tabs are doing.
    born: std::time::Instant,
    /// The previous session's tabs are still loading: Home isn't the first
    /// thing to show, so it doesn't reveal the window.
    restoring: bool,
    /// Restored tabs are still being opened one by one: the session isn't
    /// saved until they all are.
    restore_staging: bool,
    /// Contents entries the reader folded or unfolded, per document.
    toc_toggled: HashMap<PathBuf, HashSet<Vec<u16>>>,
    /// A setting picked from search: scrolled to and glowing.
    settings_found: Option<crate::settings_view::Found>,
    /// A dialog playing its exit (its id and serial) before it's dropped.
    modal_exit: Option<(&'static str, u64)>,
    /// Each dialog's serial as last drawn, to tell a reopened one from one leaving.
    modal_serials: std::collections::HashMap<&'static str, u64>,
    /// Where the Settings body is scrolled; each section starts at the top.
    settings_scroll: gpui::ScrollHandle,
    /// The Settings body's scroll bar.
    settings_bar: crate::scroll_bar::BarState,
    /// The window may close now: unsaved changes were saved or let go.
    close_anyway: bool,
    /// Quit was asked for: once the question about unsaved changes is
    /// answered and the window has gone, the app goes too.
    quit_after: bool,
    /// The window has the user's focus (for background trimming).
    window_active: bool,
    /// The window is too narrow for the title-bar buttons: only More shows.
    title_squeezed: bool,
    /// The print sheet (Ctrl+P), when open.
    print: Option<print_ui::PrintSheet>,
    print_serial: u64,
    /// Linux without a print portal: Ctrl+P opens Kitab's own sheet.
    print_no_portal: bool,
    /// A Markdown document laid out on paper while it prints.
    md_print: Option<print_ui::MdPrint>,
    /// Settings' search field while Settings is open.
    settings_search: Option<(Entity<crate::text_field::TextField>, Subscription)>,
    /// The toolbar button picked in Settings › Appearance › Toolbar.
    pub(crate) toolbar_sel: Option<crate::toolbar::Tool>,
    /// Debounces saving the window's place while it moves.
    place_serial: u64,
    /// The password sheet, when open.
    password: Option<password_ui::PasswordSheet>,
    password_serial: u64,
    /// The custom zoom dialog (Ctrl+Shift+Y), when open.
    zoom_sheet: Option<zoom_ui::ZoomSheet>,
    /// Document info, while it shows.
    info_sheet: Option<info_ui::InfoSheet>,
    info_serial: u64,
    zoom_serial: u64,
    /// Sign…: the key sheet, the placement, the confirm.
    sign: sign_ui::SignState,
    /// Page tools…, when open.
    page_tools: Option<page_tools_ui::PageToolsSheet>,
    /// Arrange pages: the page grid.
    arrange: Option<arrange_ui::ArrangeSheet>,
    export_images: Option<export_images::ExportImagesSheet>,
    page_tools_serial: u64,
    /// Home's library search and reading stats.
    lib: library_ui::LibraryState,
    /// Home's shelves and collections.
    shelves: shelves_ui::ShelfState,
}

/// The sidebar's panes for a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SidePane {
    #[default]
    Contents,
    Pages,
    Marks,
    Bookmarks,
    Signatures,
    /// A comic's series' chapters (GitHub #86).
    Chapters,
}

impl SidePane {
    fn label(self) -> &'static str {
        match self {
            SidePane::Contents => "Contents",
            SidePane::Pages => "Pages",
            SidePane::Marks => "Marks",
            SidePane::Bookmarks => "Bookmarks",
            SidePane::Signatures => "Signatures",
            SidePane::Chapters => "Chapters",
        }
    }
}

impl Workspace {
    pub fn new(
        engine: Arc<dyn DocEngine>,
        library: Arc<dyn Library>,
        files: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        let mut this = Self {
            engine,
            library,
            recent: Vec::new(),
            tabs: Vec::new(),
            active: None,
            sidebar: Style::get(cx).sidebar_open,
            focus,
            subs: Vec::new(),
            menu: None,
            menu_closing: None,
            card: Default::default(),
            menu_serial: 0,
            settings: None,
            settings_closing: None,
            settings_section: Section::default(),
            settings_serial: 0,
            overlay_focus: cx.focus_handle(),
            ui_trace: std::env::var_os("KITAB_TRACE_UI")
                .map(|_| std::cell::Cell::new(std::time::Instant::now())),
            next_book: None,
            chapter_hunt: None,
            chapters: Default::default(),
            trash_armed: None,
            bar_open: None,
            bar_bounds: Rc::default(),
            alt_down: false,
            focus_check: false,
            focus_sidebar: false,
            home: home_ui::HomeView::new(),
            home_pick: Default::default(),
            tab_ghost: None,
            tab_ghost_serial: 0,
            welcome_pending: false,
            themes: Vec::new(),
            theme_problems: Vec::new(),
            closed: Vec::new(),
            sidebar_closing: false,
            sidebar_serial: 0,
            side_peek: side_peek::SidePeek::default(),
            toc_stagger_from: (0, 0),
            toc_view: None,
            toc_scroll: gpui::UniformListScrollHandle::new(),
            side_scroll: gpui::ScrollHandle::new(),
            toc_key: None,
            toc_reader: None,
            toc_pages: Vec::new(),
            toc_data: None,
            toc_folds: 0,
            side_search: side_search::SideSearch::new(cx),
            panics_in_row: 0,
            own_buttons: own_window_buttons(window),
            crashed: false,
            style_serial: 0,
            _style_watch: cx.observe_global::<Style>(|ws, _| ws.style_serial += 1),
            side_pane: SidePane::Contents,
            home_serial: 0,
            booted: false,
            fresh_tabs: Vec::new(),
            hex: HexState {
                edit: None,
                target: settings_view::HexTarget::Accent,
                focus: cx.focus_handle(),
            },
            tools: ToolsState::new(cx),
            tab_scroll: gpui::ScrollHandle::new(),
            reveal_tab: false,
            shown_tab: None,
            left_tab: None,
            tab_w: 0.0,
            tab_n: 0,
            pinned_n: 0,
            tab_snap: None,
            tab_glide: None,
            peek: false,
            pointer_moved: std::time::Instant::now(),
            pointer_timer: false,
            system: SystemInfo::default(),
            palette: None,
            keymap_mtime: None,
            keymap_user: Ok(Vec::new()),
            keys_ed: Default::default(),
            was_fullscreen: false,
            focus_fullscreen: false,
            present_carried: false,
            sidebar_w: crate::layout::SIDEBAR_W,
            side_drag: None,
            born: std::time::Instant::now(),
            restoring: false,
            restore_staging: false,
            toc_toggled: HashMap::new(),
            settings_found: None,
            modal_exit: None,
            modal_serials: std::collections::HashMap::new(),
            settings_scroll: gpui::ScrollHandle::new(),
            settings_bar: Default::default(),
            close_anyway: false,
            quit_after: false,
            window_active: true,
            title_squeezed: false,
            print: None,
            print_serial: 0,
            print_no_portal: false,
            md_print: None,
            settings_search: None,
            toolbar_sel: None,
            place_serial: 0,
            password: None,
            password_serial: 0,
            zoom_sheet: None,
            info_sheet: None,
            info_serial: 0,
            zoom_serial: 0,
            sign: Default::default(),
            page_tools: None,
            arrange: None,
            export_images: None,
            page_tools_serial: 0,
            lib: library_ui::LibraryState::new(cx),
            shelves: Default::default(),
        };
        this.start_library(window, cx);
        this.start_side_search(window, cx);
        this.start_recovery(window, cx);
        // A library that didn't open looks like an empty Home: say why.
        let library = this.library.clone();
        cx.spawn(async move |this, cx| {
            let problem = cx.background_spawn(async move { library.problem() }).await;
            if let Some(text) = problem {
                let _ = this.update(cx, |ws, cx| ws.toast(text, true, None, cx));
            }
        })
        .detach();
        // Leaving the hex field ends the edit.
        let hex_blur = cx.on_blur(&this.hex.focus, window, |ws, _, cx| {
            ws.hex.edit = None;
            cx.notify();
        });
        this.subs.push(hex_blur);
        // Settings › Appearance › Match the system: light or dark with it.
        let follow = cx
            .observe_window_appearance(window, |ws, window, cx| ws.follow_system_theme(window, cx));
        this.subs.push(follow);
        this.follow_system_theme(window, cx);
        // Start-up mode (Settings › General, PLAN.md §4). Files Kitab was
        // started with join the previous tabs instead of replacing them: the
        // session they'd otherwise overwrite is the user's open books.
        // Private reading: a clean slate, whatever the start-up mode says.
        let startup = if Style::get(cx).private {
            crate::settings::Startup::Home
        } else {
            Style::get(cx).startup
        };
        match (startup, files.is_empty()) {
            (crate::settings::Startup::Restore, _) => {
                this.restore_session(files, false, window, cx)
            }
            (crate::settings::Startup::LastFile, true) => {
                this.restore_session(files, true, window, cx)
            }
            (_, true) => {}
            (_, false) => {
                for f in files {
                    this.open_tab(f, window, cx);
                }
            }
        }
        if this.tabs.is_empty() {
            window.focus(&this.focus);
        }
        this.refresh_recent(cx);
        this.first_update_check(cx);
        // New files in the watched folders, a little after start-up.
        this.after(Duration::from_secs(2), cx, |ws, cx| ws.scan_watched(cx));
        // A last resort for the splash: redraw after 3 s so render can close it.
        this.after(Duration::from_secs(3), cx, |_, cx| cx.notify());
        // keymap.json: shortly after start-up, then whenever the window comes
        // back to the front (the user may have just edited it).
        this.after(Duration::from_millis(400), cx, |ws, cx| ws.load_keymap(cx));
        let activation = cx.observe_window_activation(window, |ws, window, cx| {
            ws.window_active = window.is_window_active();
            if ws.window_active {
                ws.load_keymap(cx);
                // Back from Windows' Default apps (or Finder): File types
                // shows what was just chosen there.
                if let Some(section @ crate::settings_view::Section::FileTypes) = ws.settings {
                    ws.load_system_info(section, cx);
                }
            } else {
                // A menu left open over another app looks stuck (#6).
                ws.close_menu(window, cx);
                if ws.side_peek.close() {
                    cx.notify();
                }
                ws.release_when_idle(cx);
            }
        });
        this.subs.push(activation);
        // Remember where the window is: shortly after it stops moving or
        // resizing, and once more as it closes.
        let moved = cx.observe_window_bounds(window, |ws, window, cx| ws.window_moved(window, cx));
        this.subs.push(moved);
        let me = cx.entity().downgrade();
        window.on_window_should_close(cx, move |window, cx| confirm_close(&me, window, cx));
        this
    }

    /// Quit (macOS's menu and Cmd+Q): as closing the window does, asking
    /// about unsaved changes first.
    fn quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.quit_after = true;
        let me = cx.entity().downgrade();
        window.defer(cx, move |window, cx| {
            if confirm_close(&me, window, cx) {
                cx.quit();
            }
        });
    }
}

/// `title`, or `placeholder` when it has no words (an empty heading).
fn untitled(title: impl Into<SharedString>, placeholder: &'static str) -> SharedString {
    let title = title.into();
    if title.trim().is_empty() {
        placeholder.into()
    } else {
        title
    }
}

/// What became of a file from the last session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SessionFile {
    Here,
    /// Its folder is there but the file isn't: deleted or moved. Dropped.
    Gone,
    /// Its folder isn't there either: an unplugged drive or a share that's
    /// offline. Kept, so the tab comes back when the drive does.
    Away,
}

fn session_file(path: &std::path::Path) -> SessionFile {
    if path.exists() {
        SessionFile::Here
    } else if path.parent().is_some_and(|d| d.is_dir()) {
        SessionFile::Gone
    } else {
        SessionFile::Away
    }
}

/// The window is about to close (or the app to quit). True when it may go
/// now; false when unsaved changes are being asked about first, and the
/// window is removed once that is answered.
fn confirm_close(me: &gpui::WeakEntity<Workspace>, window: &mut Window, cx: &mut App) -> bool {
    save_window_place(crate::window_place(window), true, cx);
    // Unsaved Markdown edits or a form filled in: ask before they go.
    let Some(ws) = me.upgrade() else { return true };
    // After a crash the unsaved work stays on disk for the next start.
    if ws.read(cx).crashed {
        return true;
    }
    let forget = |ws: &Entity<Workspace>, cx: &App| {
        if !ws.read(cx).crashed {
            crate::recovery::forget(ws.entity_id().as_u64());
        }
    };
    ws.read(cx).save_for_quit(cx);
    let dirty: Vec<Entity<Reader>> = ws
        .read(cx)
        .tabs
        .iter()
        .filter(|t| t.read(cx).has_unsaved_edits())
        .cloned()
        .collect();
    if dirty.is_empty() || ws.read(cx).close_anyway {
        forget(&ws, cx);
        return true;
    }
    let names: Vec<String> = dirty
        .iter()
        .map(|r| r.read(cx).title().to_string())
        .collect();
    let answer = window.prompt(
        gpui::PromptLevel::Warning,
        "Save your changes before closing?",
        Some(&format!(
            "Not saved yet: {}. They will be lost if you don't save them.",
            names.join(", ")
        )),
        &["Save", "Don't save", "Cancel"],
        cx,
    );
    let handle = window.window_handle();
    cx.spawn(async move |cx| {
        let choice = answer.await.ok();
        if !matches!(choice, Some(0) | Some(1)) {
            let _ = ws.update(cx, |ws, _| ws.quit_after = false);
            return;
        }
        if choice == Some(0) {
            for r in &dirty {
                let _ = r.update(cx, |r, cx| r.save_changes(cx));
            }
            // Saving a PDF runs off the UI thread: wait for it (at
            // most half a minute) before the window goes.
            for _ in 0..300 {
                let busy = dirty
                    .iter()
                    .any(|r| r.read_with(cx, |r, _| r.markup_saving()).unwrap_or(false));
                if !busy {
                    break;
                }
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(100))
                    .await;
            }
        }
        let quit = ws
            .update(cx, |ws, cx| {
                ws.close_anyway = true;
                if !ws.crashed {
                    crate::recovery::forget(cx.entity_id().as_u64());
                }
                ws.quit_after
            })
            .unwrap_or(false);
        let _ = handle.update(cx, |_, window, _| window.remove_window());
        if quit {
            let _ = cx.update(|cx| cx.quit());
        }
    })
    .detach();
    false
}

impl Workspace {
    fn window_moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Minimised, Windows reports the normal bounds anyway; a window
        // that isn't shown yet hasn't been placed by the user.
        let place = crate::window_place(window);
        self.place_serial += 1;
        let serial = self.place_serial;
        self.after(Duration::from_millis(600), cx, move |ws, cx| {
            if ws.place_serial == serial {
                save_window_place(place, false, cx);
            }
        });
    }

    /// Open the previous session's tabs (all, or only the one that was
    /// showing), then `extra` (files Kitab was started with) after them.
    /// The tab to show opens first; the others follow once it has had time
    /// to paint, so start-up costs one document however many tabs there were.
    fn restore_session(
        &mut self,
        extra: Vec<PathBuf>,
        only_active: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.restoring = true;
        self.restore_staging = true;
        let library = self.library.clone();
        let handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            // Off the UI thread: the session, and a look at each file (a
            // dead network share can take seconds to answer).
            let tabs = cx
                .background_spawn(async move {
                    let tabs = library.last_session();
                    let keep = |t: &crate::library::SessionTab| match session_file(&t.path) {
                        SessionFile::Here | SessionFile::Away => true,
                        SessionFile::Gone => false,
                    };
                    let tabs: Vec<_> = tabs.into_iter().filter(keep).collect();
                    if only_active {
                        tabs.into_iter().filter(|t| t.active).take(1).collect()
                    } else {
                        tabs
                    }
                })
                .await;
            let mut plan: Vec<PathBuf> = Vec::new();
            let mut pins: Vec<PathBuf> = Vec::new();
            let mut first = None;
            for t in tabs {
                if !plan.contains(&t.path) {
                    if t.active {
                        first = Some(plan.len());
                    }
                    if t.pinned {
                        pins.push(t.path.clone());
                    }
                    plan.push(t.path);
                }
            }
            // A file Kitab was started with shows; it goes after the old tabs.
            for f in extra {
                match plan.iter().position(|p| *p == f) {
                    Some(i) => first = Some(i),
                    None => {
                        first = Some(plan.len());
                        plan.push(f);
                    }
                }
            }
            let first = first.unwrap_or(0);
            let opened = handle
                .update(cx, |_, window, cx| {
                    this.update(cx, |ws, cx| {
                        ws.restoring = false;
                        if let Some(p) = plan.get(first) {
                            if ws.tabs.is_empty() {
                                ws.open_tab(p.clone(), window, cx);
                            } else {
                                // A file opened meanwhile (a right-click tool,
                                // a second launch) keeps the front.
                                let at = ws.restored_position(&plan, first, cx);
                                ws.insert_tab(p.clone(), Some(at), false, window, cx);
                            }
                        }
                        cx.notify();
                    })
                    .is_ok()
                })
                .unwrap_or(false);
            if !opened {
                return;
            }
            // The rest, in session order around the one already open, once
            // the page that shows has had time to paint. All in one frame:
            // one at a time, they looked like every file opening again.
            cx.background_executor()
                .timer(Duration::from_millis(350))
                .await;
            let _ = handle.update(cx, |_, window, cx| {
                this.update(cx, |ws, cx| {
                    for (i, path) in plan.iter().enumerate() {
                        if i != first {
                            let at = ws.restored_position(&plan, i, cx);
                            ws.insert_tab(path.clone(), Some(at), false, window, cx);
                        }
                    }
                    // Pinned again, in the order they were.
                    for path in &pins {
                        if let Some(ix) = ws.tabs.iter().position(|t| t.read(cx).path == *path) {
                            ws.pin_tab(ix, cx);
                        }
                    }
                    ws.restore_staging = false;
                    ws.save_session(cx);
                })
            });
        })
        .detach();
    }

    /// Where plan entry `i` goes in the strip: after the nearest earlier
    /// entry that is open (the user may have moved or closed tabs meanwhile).
    fn restored_position(&self, plan: &[PathBuf], i: usize, cx: &App) -> usize {
        plan[..i]
            .iter()
            .rev()
            .find_map(|p| self.tabs.iter().position(|t| t.read(cx).path == *p))
            .map_or(0, |ix| ix + 1)
    }

    fn refresh_recent(&mut self, cx: &mut Context<Self>) {
        self.refresh_stats(cx);
        self.refresh_shelves(cx);
        let library = self.library.clone();
        cx.spawn(async move |this, cx| {
            // A series' chapters as one card (GitHub #86): where each is
            // read up to comes from every document, so only with a comic
            // among them.
            let (recent, recent_series) = cx
                .background_spawn(async move {
                    let recent = library.recent(24);
                    if recent.iter().any(|i| series::is_comic(&i.path)) {
                        let all = library.shelf(
                            crate::library::ShelfKind::All,
                            crate::library::ShelfSort::Opened,
                        );
                        series::group_recent(recent, &all)
                    } else {
                        (recent, Default::default())
                    }
                })
                .await;
            let paths: Vec<PathBuf> = recent.iter().map(|i| i.path.clone()).collect();
            let _ = this.update(cx, |ws, cx| {
                // A comic opened that may start a series: look again, so
                // Home shows the Series chip.
                let newest = recent.first().map(|i| i.path.clone());
                if ws.shelves.has_series == Some(false)
                    && newest.as_deref().is_some_and(series::is_comic)
                    && ws.shelves.series_looked_at != newest
                {
                    ws.shelves.series_looked_at = newest;
                    ws.shelves.has_series = None;
                    ws.refresh_shelves(cx);
                }
                ws.recent = recent;
                ws.shelves.recent_series = recent_series;
                cx.notify();
            });
            // Then look for the files on disk, as the other shelves do, so a
            // deleted book shows as missing on Recent too.
            let gone = cx
                .background_spawn(async move { crate::library::missing_paths(&paths) })
                .await;
            if gone.is_empty() {
                return;
            }
            let _ = this.update(cx, |ws, cx| {
                for i in ws.recent.iter_mut() {
                    if gone.contains(&i.path) {
                        i.missing = true;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn save_session(&mut self, cx: &mut Context<Self>) {
        // Mid-restore the strip is half built: saving it would lose the
        // tabs still to come if Kitab closed now. Saved once at the end.
        if self.restore_staging {
            return;
        }
        let tabs = self.session_tabs(cx);
        let library = self.library.clone();
        cx.background_spawn(async move { library.save_session(tabs) })
            .detach();
    }

    fn session_tabs(&self, cx: &App) -> Vec<SessionTab> {
        self.tabs
            .iter()
            .enumerate()
            .map(|(i, t)| SessionTab {
                path: t.read(cx).path.clone(),
                active: self.active == Some(i),
                pinned: i < self.pinned_n,
            })
            .collect()
    }

    /// The window is closing: every tab's place (zoom, rotation, scroll)
    /// and the tabs themselves, handed to the library in one job before the
    /// session is marked closed, so the quit waits for them.
    fn save_for_quit(&self, cx: &App) {
        let states: Vec<(PathBuf, kitab_core::ReadingState)> = self
            .tabs
            .iter()
            .filter_map(|t| {
                let r = t.read(cx);
                Some((r.path.clone(), r.reading_state()?))
            })
            .collect();
        // Mid-restore, the strip isn't the whole session yet: keep the saved one.
        let tabs = (!self.restore_staging).then(|| self.session_tabs(cx));
        self.library.save_on_quit(states, tabs);
    }

    pub fn open_tab(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.insert_tab(path, None, true, window, cx);
    }

    /// Open `path` in a new tab at `at` (the end when `None`), showing it
    /// when `show`. A file already open is switched to (when `show`).
    fn insert_tab(
        &mut self,
        path: PathBuf,
        at: Option<usize>,
        show: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(ix) = self.tabs.iter().position(|t| t.read(cx).path == path) {
            if show {
                self.activate(ix, window, cx);
            }
            return;
        }
        let reader = open_reader(path, self.engine.clone(), self.library.clone(), window, cx);
        self.subs.push(cx.subscribe_in(
            &reader,
            window,
            |this, reader, e: &ReaderEvent, window, cx| {
                match e {
                    // The library knows the document only once it has opened; save again.
                    ReaderEvent::Opened => {
                        this.save_session(cx);
                        cx.notify();
                    }
                    ReaderEvent::PageChanged => cx.notify(),
                    ReaderEvent::ContextMenu(at) => this.page_menu(reader.clone(), *at, window, cx),
                    ReaderEvent::MoreMenu(at) => this.more_menu(Some(*at), window, cx),
                    ReaderEvent::TypeMenu(at) => this.type_menu(reader.clone(), *at, window, cx),
                    ReaderEvent::ToggleDock => this.toggle_dock(cx),
                    ReaderEvent::TextSize(step) => {
                        let step = *step;
                        this.change_style(
                            &move |s: &mut Style| {
                                s.text_size = (s.text_size.round() + step).clamp(
                                    crate::settings::TEXT_SIZE_MIN,
                                    crate::settings::TEXT_SIZE_MAX,
                                );
                            },
                            cx,
                        );
                    }
                    ReaderEvent::SpeechMenu(at) => {
                        this.speech_menu(reader.clone(), *at, window, cx)
                    }
                    ReaderEvent::CloseMe => {
                        if let Some(ix) = this.tabs.iter().position(|t| t == reader) {
                            this.close_tab(ix, window, cx);
                        }
                    }
                    ReaderEvent::Forget => {
                        let path = reader.read(cx).path.clone();
                        this.forget(path, window, cx);
                    }
                    ReaderEvent::Locate => {
                        let path = reader.read(cx).path.clone();
                        if let Some(ix) = this.tabs.iter().position(|t| t == reader) {
                            this.close_tab(ix, window, cx);
                        }
                        this.locate(path, window, cx);
                    }
                    ReaderEvent::OpenPath(path) => this.open_tab(path.clone(), window, cx),
                    ReaderEvent::OpenLinked { path, page } => match page {
                        Some(page) => this.open_tab_at(path.clone(), *page, window, cx),
                        None => this.open_tab(path.clone(), window, cx),
                    },
                    ReaderEvent::Presenting(on) => this.set_presenting(*on, window, cx),
                    ReaderEvent::SidebarHover(on) => {
                        this.peek_hover(side_peek::Spot::Button, *on, cx)
                    }
                    ReaderEvent::Print => this.open_print(window, cx),
                    ReaderEvent::SaveDiagram { src, title } => this.open_save_diagram(
                        reader.clone(),
                        src.clone(),
                        title.clone(),
                        window,
                        cx,
                    ),
                    ReaderEvent::SavePicture { page, index } => {
                        this.save_picture(reader.clone(), *page, *index, cx)
                    }
                    ReaderEvent::Message(text) => this.toast(text.clone(), true, None, cx),
                    ReaderEvent::GoToLine => this.open_go_to_line(window, cx),
                    ReaderEvent::Note(text) => this.toast(text.clone(), false, None, cx),
                    ReaderEvent::Password => this.open_password(window, cx),
                    ReaderEvent::SignaturePlaced(spot) => this.signature_placed(*spot, cx),
                    ReaderEvent::Signatures => cx.notify(),
                    ReaderEvent::CloseLookup => {
                        if this.card.is_open() {
                            this.close_lookup(window, cx);
                        }
                    }
                    ReaderEvent::Released => {
                        for image in reader.update(cx, |r, _| r.take_released()) {
                            let _ = window.drop_image(image);
                        }
                    }
                    ReaderEvent::ShowSignatures => {
                        this.side_pane = SidePane::Signatures;
                        if !this.sidebar {
                            this.toggle_sidebar(cx);
                        }
                        cx.notify();
                    }
                    ReaderEvent::PastEnd => this.past_end(reader.clone(), false, window, cx),
                    ReaderEvent::PushedPastEnd => this.past_end(reader.clone(), true, window, cx),
                    ReaderEvent::BookText(pt) => {
                        // Remembered across launches (settings.json `book_text_size`).
                        let pt = *pt;
                        this.change_style(&move |st: &mut Style| st.book_text = pt, cx);
                    }
                }
            },
        ));
        // New tabs go after the pinned ones, never among them.
        let ix = at
            .unwrap_or(self.tabs.len())
            .min(self.tabs.len())
            .max(self.pinned_n.min(self.tabs.len()));
        // Tabs coming back from the last session appear in place: they were
        // already open, and a slide for each, 40 ms apart, read as the strip
        // loading slowly while the page was already up.
        self.fresh_tabs.retain(|(_, at)| at.elapsed() < TAB_FRESH);
        if !self.restore_staging {
            self.fresh_tabs
                .push((reader.entity_id(), std::time::Instant::now()));
        }
        self.tabs.insert(ix, reader);
        if show {
            self.activate(ix, window, cx);
        } else {
            // The tab showing keeps showing; its index moves if this one
            // went in before it. The new one waits out of sight.
            if let Some(a) = self.active
                && a >= ix
            {
                self.active = Some(a + 1);
                // Pushed along by a tab before it (a restore puts the old
                // tabs in front of the file Kitab was opened with): keep it
                // in view, or a full strip hid the tab being read.
                self.reveal_tab = true;
            }
            self.watch_active(cx);
            self.save_session(cx);
            cx.notify();
        }
    }

    fn activate(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.reveal_tab = true;
        if let Some(t) = self.tabs.get(ix).cloned() {
            if self.tools.split.as_ref() == Some(&t) {
                self.tools.split = self.active_reader().cloned();
            }
            self.active = Some(ix);
            self.watch_active(cx);
            self.save_session(cx);
            let title = t.read(cx).title();
            window.set_window_title(&format!("{title} · Kitab"));
            window.focus(&t.focus_handle(cx));
            // Reading, not browsing: after a while Home's covers go (the
            // disk cache brings them back quickly).
            self.after(Duration::from_secs(30), cx, |ws, _| {
                if ws.active.is_some() {
                    ws.home.drop_covers();
                }
            });
        }
        cx.notify();
    }

    /// Only the tab showing looks at its file for changes (Markdown live
    /// reload); the split view's other pane shows too. Tabs out of sight let
    /// go of their rendered pages but those they show (reader/park.rs).
    fn watch_active(&mut self, cx: &mut Context<Self>) {
        let active = self.active;
        let split = self.tools.split.clone();
        let shown = active.and_then(|i| self.tabs.get(i)).map(|t| t.entity_id());
        if shown != self.shown_tab {
            if let Some(left) = self.shown_tab {
                self.left_tab = Some(left);
                // Sharp for going straight back; a minute out of sight,
                // it keeps a stand-in like the others.
                self.after(Duration::from_secs(60), cx, move |ws, cx| {
                    if ws.left_tab != Some(left) || ws.shown_tab == Some(left) {
                        return;
                    }
                    let split = ws.tools.split.clone();
                    if let Some(t) = ws.tabs.iter().find(|t| t.entity_id() == left).cloned()
                        && split.as_ref() != Some(&t)
                    {
                        t.update(cx, |r, cx| r.park(false, cx));
                    }
                });
            }
            self.shown_tab = shown;
        }
        let left = self.left_tab;
        for (i, t) in self.tabs.clone().into_iter().enumerate() {
            let on = Some(i) == active || split.as_ref() == Some(&t);
            let keep_sharp = left == Some(t.entity_id());
            t.update(cx, |r, cx| {
                r.set_watched(on, cx);
                if on {
                    r.unpark(cx);
                } else {
                    r.park(keep_sharp, cx);
                }
            });
        }
    }

    fn show_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active.is_some() {
            self.home_serial += 1;
            self.home.arrived();
        }
        self.active = None;
        self.watch_active(cx);
        self.refresh_recent(cx);
        self.save_session(cx);
        window.set_window_title("Kitab");
        window.focus(&self.focus);
        cx.notify();
    }

    fn close_tab(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix >= self.tabs.len() {
            return;
        }
        // Unsaved Markdown edits or a form filled in: ask first.
        if self.tabs[ix].read(cx).has_unsaved_edits() {
            let reader = self.tabs[ix].clone();
            let name = reader.read(cx).title();
            let answer = window.prompt(
                gpui::PromptLevel::Warning,
                &format!("Save your changes to {name}?"),
                Some("Your edits will be lost if you don't save them."),
                &["Save", "Don't save", "Cancel"],
                cx,
            );
            cx.spawn_in(window, async move |this, cx| {
                let choice = answer.await.ok();
                let _ = this.update_in(cx, |ws, window, cx| {
                    let Some(ix) = ws.tabs.iter().position(|t| *t == reader) else {
                        return;
                    };
                    match choice {
                        Some(0) => {
                            reader.update(cx, |r, cx| r.save_changes(cx));
                            ws.force_close_tab(ix, window, cx);
                        }
                        Some(1) => ws.force_close_tab(ix, window, cx),
                        _ => {}
                    }
                });
            })
            .detach();
            return;
        }
        self.force_close_tab(ix, window, cx);
    }

    fn force_close_tab(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix >= self.tabs.len() {
            return;
        }
        // Its place in the strip narrows away instead of the others jumping.
        let pinned = ix < self.pinned_n;
        if Style::get(cx).animations
            && !pinned
            && let Some(b) = self.tab_scroll.bounds_for_item(ix - self.pinned_n)
        {
            let r = self.tabs[ix].read(cx);
            self.tab_ghost_serial += 1;
            let serial = self.tab_ghost_serial;
            self.tab_ghost = Some((
                ix,
                f32::from(b.size.width),
                r.title().to_string(),
                tab_icon_for(&r.path),
                serial,
            ));
            self.after(motion::EXIT_BASE, cx, move |ws, cx| {
                if ws.tab_ghost.as_ref().is_some_and(|g| g.4 == serial) {
                    ws.tab_ghost = None;
                    cx.notify();
                }
            });
        }
        let closing = self.tabs.remove(ix);
        if pinned {
            self.pinned_n -= 1;
        }
        self.retire_tab(&closing, window, cx);
        if self.tabs.is_empty() {
            self.show_home(window, cx);
            return;
        }
        // Where you were stays: Home stays Home (a middle-click on a tab
        // there), and closing another tab keeps the one you're reading.
        match self.active {
            None => {
                self.save_session(cx);
                cx.notify();
            }
            Some(a) if a == ix => {
                let next = ix.min(self.tabs.len() - 1);
                self.activate(next, window, cx);
            }
            Some(a) => {
                let keep = if a > ix { a - 1 } else { a };
                self.active = Some(keep);
                self.watch_active(cx);
                self.save_session(cx);
                cx.notify();
            }
        }
    }

    fn open_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        let handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            let picked = rx.await;
            // The picker couldn't open (Linux without a desktop portal): say so.
            if matches!(picked, Ok(Err(_)) | Err(_)) {
                let _ = this.update(cx, |ws, cx| ws.picker_failed(cx));
            }
            if let Ok(Ok(Some(paths))) = picked {
                let _ = handle.update(cx, |_, window, cx| {
                    let _ = this.update(cx, |ws, cx| {
                        for p in paths {
                            ws.open_tab(p, window, cx);
                        }
                    });
                });
            }
        })
        .detach();
    }

    fn cycle_theme(&mut self, cx: &mut Context<Self>) {
        self.reload_themes();
        let current = Style::get(cx).theme.id.clone();
        let next = self
            .themes
            .iter()
            .position(|t| t.id == current)
            .map_or(0, |i| (i + 1) % self.themes.len().max(1));
        if let Some(theme) = self.themes.get(next).cloned() {
            self.change_style(&move |s: &mut Style| s.set_theme(theme.clone()), cx);
        }
    }

    /// Read the built-in and user themes again (a few small files).
    pub(crate) fn reload_themes(&mut self) {
        (self.themes, self.theme_problems) = crate::themes::all();
    }

    fn active_reader(&self) -> Option<&Entity<Reader>> {
        self.active.and_then(|i| self.tabs.get(i))
    }
}

impl Focusable for Workspace {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

// ── pieces ───────────────────────────────────────────────────────────────

fn icon_button(
    id: impl Into<SharedString>,
    name: &str,
    on: bool,
    st: &Style,
) -> gpui::Stateful<gpui::Div> {
    let size = st.px(|m| m.icon_button);
    crate::kbd::stop(div().id(id.into()), st)
        .size(size)
        .flex()
        .items_center()
        .justify_center()
        .rounded(st.px(|m| m.control_radius))
        .text_color(if on {
            st.c(|c| c.accent)
        } else {
            st.c(|c| c.muted)
        })
        .when(on, |d| d.bg(st.c(|c| c.raised)).shadow(st.elev()))
        .when(!on, |d| {
            d.hover(|d| d.bg(st.hover_bg()).text_color(st.c(|c| c.text)))
        })
        .active(|d| d.bg(st.ca(|c| c.text, 0.12)))
        .child(
            svg()
                .path(icon(name))
                .size(st.px(|m| m.icon_size))
                .text_color(if on {
                    st.c(|c| c.accent)
                } else {
                    st.c(|c| c.muted)
                }),
        )
}

/// Minimise, maximise and close, for a bar's right end.
fn window_buttons(st: &Style) -> [AnyElement; 3] {
    [
        window_button("win-min", "win-min", WindowControlArea::Min, st, false),
        window_button("win-max", "win-max", WindowControlArea::Max, st, false),
        window_button("win-close", "close", WindowControlArea::Close, st, true),
    ]
}

fn window_button(
    id: &'static str,
    name: &str,
    area: WindowControlArea,
    st: &Style,
    danger: bool,
) -> AnyElement {
    let hover_bg = if danger {
        st.ca(|c| c.bad, 0.9)
    } else {
        st.hover_bg()
    };
    div()
        .id(id)
        .flex_none()
        .w(px(46.0))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .window_control_area(area)
        // Windows clicks these through hit testing (above); elsewhere the
        // click does it. Close asks about unsaved changes first, as the
        // window manager's close does.
        .when(!cfg!(windows), |d| {
            d.on_click(move |_, window, cx| match area {
                WindowControlArea::Min => window.minimize_window(),
                WindowControlArea::Max => window.zoom_window(),
                _ => {
                    if let Some(Some(ws)) = window.root::<Workspace>()
                        && confirm_close(&ws.downgrade(), window, cx)
                    {
                        window.remove_window();
                    }
                }
            })
        })
        .text_color(st.c(|c| c.muted))
        .hover(move |d| d.bg(hover_bg))
        .child(
            svg()
                .path(icon(name))
                .size(px(14.0))
                .text_color(st.c(|c| c.muted)),
        )
        .into_any_element()
}

/// The row the Contents stagger counts from: the first row in view on the
/// first frame after the sidebar opened (`serial`), kept until it opens again.
fn toc_stagger_first(from: &mut (u64, usize), serial: u64, first_in_view: usize) -> usize {
    if from.0 != serial {
        *from = (serial, first_in_view);
    }
    from.1
}

/// The contents list as last built: its rows, and what each row needs.
struct TocData {
    rows: Vec<TocRow>,
    active: Option<usize>,
    labels: Option<Vec<String>>,
    markdown: bool,
    reader: Entity<Reader>,
    stagger: bool,
    serial: u64,
}

/// One row of the contents list.
struct TocRow {
    depth: usize,
    item: OutlineItem,
    /// Where it sits in the tree (child indexes from the top).
    key: Vec<u16>,
    /// It has entries under it, which `open` shows.
    kids: bool,
    open: bool,
}

/// Flatten the outline for the sidebar. An entry with entries under it is
/// open as the file says (top-level entries open), unless the reader
/// folded or unfolded it (`toggled`).
fn flatten(
    items: &[OutlineItem],
    depth: usize,
    key: &mut Vec<u16>,
    toggled: Option<&HashSet<Vec<u16>>>,
    out: &mut Vec<TocRow>,
) {
    for (i, it) in items.iter().enumerate() {
        key.push(i.min(u16::MAX as usize) as u16);
        let kids = !it.children.is_empty();
        let flipped = toggled.is_some_and(|t| t.contains(key.as_slice()));
        let open = kids && ((it.open || depth == 0) != flipped);
        out.push(TocRow {
            depth,
            item: shallow(it),
            key: key.clone(),
            kids,
            open,
        });
        // Deep trees stop growing the list (AGENTS.md rule 5).
        if open && depth < 32 && out.len() < 20_000 {
            flatten(&it.children, depth + 1, key, toggled, out);
        }
        key.pop();
    }
}

/// The entries `flatten` must flip so that every entry with entries under
/// it is `open` (or every one folded).
fn toggles_for(
    items: &[OutlineItem],
    depth: usize,
    key: &mut Vec<u16>,
    open: bool,
    out: &mut HashSet<Vec<u16>>,
) {
    for (i, it) in items.iter().enumerate() {
        if it.children.is_empty() {
            continue;
        }
        key.push(i.min(u16::MAX as usize) as u16);
        if (it.open || depth == 0) != open {
            out.insert(key.clone());
        }
        // As deep as `flatten` goes.
        if depth < 32 {
            toggles_for(&it.children, depth + 1, key, open, out);
        }
        key.pop();
    }
}

impl Workspace {
    /// The tab strip's arrows: a strip's width of tabs that way, less one
    /// tab so where it was is still in sight, starting on a tab's edge.
    fn scroll_tabs(&mut self, right: bool, cx: &mut Context<Self>) {
        let view = f32::from(self.tab_scroll.bounds().size.width);
        let max = f32::from(self.tab_scroll.max_offset().width);
        if view <= 0.0 || max <= 0.0 {
            return;
        }
        let step = if self.tab_w > 0.0 {
            self.tab_w + 4.0
        } else {
            224.0
        };
        // From where a glide under way is going, so quick clicks add up.
        let off = self
            .tab_glide
            .map_or_else(|| -f32::from(self.tab_scroll.offset().x), |(to, _)| to);
        let page = (((view + 4.0) / step).floor() - 1.0).max(1.0) * step;
        let to = if right { off + page } else { off - page };
        let x = ((to / step).round() * step).clamp(0.0, max);
        self.glide_tabs_to(x, cx);
    }

    /// Move the strip to scroll offset `x`: gliding there when smooth
    /// scrolling is on (Settings › Reading), at once otherwise.
    fn glide_tabs_to(&mut self, x: f32, cx: &mut Context<Self>) {
        let max = f32::from(self.tab_scroll.max_offset().width);
        let x = x.clamp(0.0, max.max(0.0));
        let st = Style::get(cx);
        if st.smooth_scroll && st.animations {
            let last = self.tab_glide.and_then(|(_, at)| at);
            self.tab_glide = Some((x, last));
        } else {
            self.tab_scroll.set_offset(gpui::point(px(-x), px(0.0)));
            self.tab_glide = None;
        }
        self.tab_snap = None;
        cx.notify();
    }

    /// The wheel over the tab strip: a notch glides it about a tab's
    /// width; a touchpad's exact movement moves it as it comes.
    fn wheel_tabs(&mut self, delta: gpui::ScrollDelta, cx: &mut Context<Self>) {
        match delta {
            gpui::ScrollDelta::Lines(l) => {
                // Down or right moves on to later tabs.
                let lines = if l.x.abs() > l.y.abs() { l.x } else { -l.y };
                let off = self
                    .tab_glide
                    .map_or_else(|| -f32::from(self.tab_scroll.offset().x), |(to, _)| to);
                self.glide_tabs_to(off + lines * TAB_WHEEL_LINE, cx);
            }
            gpui::ScrollDelta::Pixels(p) => {
                let d = if p.x.abs() > p.y.abs() { -p.x } else { -p.y };
                let max = f32::from(self.tab_scroll.max_offset().width);
                let off = -f32::from(self.tab_scroll.offset().x);
                let x = (off + f32::from(d)).clamp(0.0, max.max(0.0));
                self.tab_glide = None;
                self.tab_snap = None;
                self.tab_scroll.set_offset(gpui::point(px(-x), px(0.0)));
                cx.notify();
            }
        }
    }

    /// The tab strip ran past its room on the last frame. Layout snaps to
    /// device pixels, so at a fractional scale (125 %) tabs that fit can
    /// still come out up to a pixel over: that isn't overflow. Counted as
    /// overflow it brought in the arrows, the crowded layout then fitted,
    /// the arrows went, and the strip flipped between the two every frame.
    fn tabs_overflow(&self) -> bool {
        self.tab_scroll.max_offset().width > px(2.0)
    }

    /// One frame of the strip's glide: the same easing and frame pacing as
    /// the pages' smooth scrolling.
    fn tab_glide_step(&mut self, window: &Window) {
        let Some((to, last)) = self.tab_glide else {
            return;
        };
        let now = std::time::Instant::now();
        let mut pace = crate::reader::GlidePace::shared();
        let dt = pace.step_time(last.map(|at| (now - at).as_secs_f32()));
        pace.share();
        let off = -f32::from(self.tab_scroll.offset().x);
        let left = to - off;
        let mut step = left * (1.0 - (-dt / TAB_GLIDE_TIME).exp());
        if step.abs() < 1.0 {
            step = left.signum() * left.abs().min(1.0);
        }
        let x = off + step;
        self.tab_scroll.set_offset(gpui::point(px(-x), px(0.0)));
        if (to - x).abs() < 0.5 {
            self.tab_glide = None;
        } else {
            self.tab_glide = Some((to, Some(now)));
            window.request_animation_frame();
        }
    }
}

/// The title bar's empty stretch that is always kept to drag the window by,
/// however many tabs are open.
const DRAG_MIN: f32 = 56.0;

/// The tab strip glides 63 % of the way in this many seconds.
const TAB_GLIDE_TIME: f32 = 0.07;
/// How far a line of the mouse wheel moves the tab strip, in pixels (a
/// notch, usually three lines, is about a tab).
const TAB_WHEEL_LINE: f32 = 40.0;
/// Focus mode: how long the pointer rests before it and the corner buttons
/// hide (as in presentation mode).
const FOCUS_POINTER_IDLE: Duration = Duration::from_secs(2);

/// The width of each arrow beside an overflowing tab strip.
const TAB_ARROW_W: f32 = 22.0;

/// macOS draws its own close, minimise and zoom buttons at the window's top
/// left (`lib.rs` places them in the title bar): what comes first in a top
/// bar starts after them. Kitab's own window buttons are for Windows and
/// Linux only.
pub(crate) const MAC_LIGHTS_W: f32 = 78.0;

/// Where a top bar's first control starts: after the Mac's window buttons,
/// or `pad` from the edge elsewhere.
fn lead(pad: f32) -> gpui::Pixels {
    px(if cfg!(target_os = "macos") {
        MAC_LIGHTS_W
    } else {
        pad
    })
}

/// Whether Kitab draws its own minimise, maximise and close: on Windows
/// always; never on a Mac (it has its own); on Linux only when the window
/// manager doesn't draw a title bar (GNOME on Wayland does not; KDE's KWin
/// does, and two sets of buttons showed there).
fn own_window_buttons(window: &Window) -> bool {
    if cfg!(target_os = "macos") {
        false
    } else if cfg!(target_os = "linux") || cfg!(target_os = "freebsd") {
        matches!(
            window.window_decorations(),
            gpui::Decorations::Client { .. }
        )
    } else {
        true
    }
}

/// A stretch of a top bar that drags the window. Windows finds it by hit
/// testing (`WindowControlArea::Drag`); elsewhere a press starts the move,
/// and a double click maximises or restores, as a title bar does.
fn drag_area(d: gpui::Stateful<gpui::Div>) -> gpui::Stateful<gpui::Div> {
    let d = d.window_control_area(WindowControlArea::Drag);
    if cfg!(windows) {
        return d;
    }
    d.on_mouse_down(MouseButton::Left, |e: &MouseDownEvent, window, _| {
        if e.click_count >= 2 {
            window.zoom_window();
        } else {
            window.start_window_move();
        }
    })
}

impl Workspace {
    fn title_bar(&mut self, st: &Style, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let home_on = self.active.is_none();
        // Settings › Menu bar › Button: the menus behind a button first.
        let menu_button = self.menu_button(st, cx);
        let menu_w = if menu_button.is_some() {
            st.m().icon_button + 4.0
        } else {
            0.0
        };
        let fold = self.menu_fold(lead(8.0) + px(menu_w), st, cx);
        let mut bar = div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .h(st.px(|m| m.title_bar))
            .pl(lead(8.0))
            .gap(px(4.0))
            .bg(st.c(|c| c.bg))
            .border_b_1()
            .border_color(st.c(|c| c.line))
            .children(menu_button)
            .child(
                icon_button("home", "home", home_on, st)
                    .flex_none()
                    .tip("Home  Ctrl+Shift+H")
                    .on_click(cx.listener(|ws, _, window, cx| ws.show_home(window, cx))),
            )
            // The divider only separates Home from tabs that are there.
            .when(!self.tabs.is_empty(), |b| {
                b.child(
                    div()
                        .w(px(1.0))
                        .h(px(18.0))
                        .mx(px(4.0))
                        .bg(st.c(|c| c.line)),
                )
            });

        // Room for tabs, roughly: the bar minus Home, the divider, the "All
        // tabs" button, the drag area, the tab count and the three window
        // buttons. It only sizes the tabs (they share it down to 120 px each)
        // and decides when the title-bar buttons give way. The strip's own
        // width comes from the layout: it takes whatever the other items
        // leave and scrolls past that, so the bar has no gap when this is a
        // little off, and the window buttons never leave the screen.
        // Pinned tabs sit before the strip at a fixed width; the strip's
        // tabs share what's left.
        let pinned = self.pinned_n.min(self.tabs.len());
        let pinned_w = if pinned > 0 {
            pinned as f32 * (PIN_TAB_W + 4.0) + 9.0
        } else {
            0.0
        };
        let n = (self.tabs.len() - pinned).max(1) as f32;
        let count_w = if st.tab_count && !self.tabs.is_empty() {
            // The chip (two digits), its margin and the bar's gap.
            12.0 + 7.0 * self.tabs.len().to_string().len() as f32 + 6.0 + 4.0
        } else {
            0.0
        };
        let lead_w = f32::from(lead(8.0));
        let buttons_w = if self.own_buttons { 3.0 * 46.0 } else { 0.0 };
        let base = lead_w
            + menu_w
            + 2.0 * st.m().icon_button
            + 17.0
            + 40.0
            + DRAG_MIN
            + buttons_w
            + 12.0
            + count_w;
        let win_w = f32::from(window.viewport_size().width);
        // The title-bar buttons give way (to More alone) before the tabs do.
        let squeezed = win_w - base - self.title_actions_width(st, false, cx) < 140.0;
        self.title_squeezed = squeezed;
        cx.set_global(TitleSqueezed(squeezed));
        // The strip's arrows (Settings › Tabs) sit beside it, not over it,
        // once it overflows: last frame's overflow decides, and with them
        // shown the strip stays overflowing, so they don't flicker.
        let arrows = st.tab_arrows && self.tabs_overflow();
        let arrows_w = if arrows {
            2.0 * (TAB_ARROW_W + 4.0)
        } else {
            0.0
        };
        let fixed = base + arrows_w + self.title_actions_width(st, squeezed, cx);
        let room = (win_w - fixed - pinned_w).max(0.0);
        let crowded = n * 224.0 > room;
        // Crowded: a whole number of tabs fills the strip as the layout made
        // it last frame, so the strip never ends on half a tab (whose empty
        // end looked like a gap after Home). Scrolling to the active tab then
        // lands on a tab's edge too.
        let measured = f32::from(self.tab_scroll.bounds().size.width);
        // Tabs came or went since it was measured (a restore adds them all
        // at once): last frame's width is for the old strip, which took
        // three frames of tabs changing width to settle. Crowded, the strip
        // takes the room, so start from that; the next frame refines it by
        // a pixel or two.
        let stale = self.tabs.len() != self.tab_n;
        self.tab_n = self.tabs.len();
        let strip_w = if stale && crowded { room } else { measured };
        let tab_w = if crowded && strip_w > 0.0 {
            let k = ((strip_w + 4.0) / 124.0).floor().max(1.0);
            ((strip_w + 4.0) / k - 4.0).max(120.0)
        } else {
            ((room - 4.0 * n) / n).clamp(120.0, 220.0)
        };
        // The strip's arrows or the wheel: on towards where they're taking it.
        self.tab_glide_step(window);
        let resized = (tab_w - self.tab_w).abs() > 0.5;
        if resized {
            // The strip's width settles after a resize: draw once more with
            // it, and line the strip up again on that frame.
            self.tab_w = tab_w;
            self.reveal_tab = true;
            cx.notify();
        }
        // Lined up at once, with this frame's width (the snap needs no
        // layout), and again on the next frame if the width was still
        // settling.
        if self.reveal_tab && crowded && strip_w > 0.0 {
            // Snap so the strip starts on a tab's edge with the active tab in
            // view (GPUI's scroll_to_item does nothing for a tab already in
            // view, which left half a tab showing after a resize). Only here,
            // on a switch or a resize: the wheel scrolls freely.
            // Strip positions: the pinned tabs aren't in it.
            if let Some(a) = self.active.filter(|&a| a >= pinned).map(|a| a - pinned) {
                let step = tab_w + 4.0;
                let k = (((strip_w + 4.0) / step).floor() as usize).max(1);
                let off = -f32::from(self.tab_scroll.offset().x);
                // From the tabs there are now (last frame's may be one short).
                let max = (n * step - 4.0 - strip_w).max(0.0);
                let (start, end) = (a as f32 * step, a as f32 * step + tab_w);
                let in_view = start >= off - 0.5 && end <= off + strip_w + 0.5;
                // A tab already in full view, picked: the strip stays where it
                // is (it used to snap to a tab's edge, shifting every tab by
                // up to half a tab). A resize, or a tab out of view, lines
                // the strip up on a tab's edge with the tab in view.
                let x = if in_view && !resized {
                    None
                } else {
                    let mut first = (off / step).round().max(0.0) as usize;
                    if a < first {
                        first = a;
                    } else if a >= first + k {
                        first = a + 1 - k;
                    }
                    Some((first as f32 * step).min(max))
                };
                if let Some(x) = x {
                    self.tab_scroll.set_offset(gpui::point(px(-x), px(0.0)));
                    // A tab sliding in is narrower for a few frames and GPUI
                    // clamps the offset to that: hold it until it sticks.
                    self.tab_snap = Some((x, 30));
                    self.tab_glide = None;
                }
            }
            // The width moved this frame: line up again on the next one.
            self.reveal_tab = resized;
            cx.notify();
        } else if let Some((x, frames)) = self.tab_snap {
            let off = -f32::from(self.tab_scroll.offset().x);
            if (off - x).abs() < 0.5 || frames == 0 {
                self.tab_snap = None;
            } else {
                self.tab_scroll.set_offset(gpui::point(px(-x), px(0.0)));
                self.tab_snap = Some((x, frames - 1));
                cx.notify();
            }
        } else if self.reveal_tab && !resized {
            if let Some(a) = self.active.filter(|&a| a >= pinned).map(|a| a - pinned) {
                self.tab_scroll.scroll_to_item(a);
                // GPUI applies it once the tab has been laid out; until then
                // ask for one more frame (an idle window draws none).
                if self.tab_scroll.bounds_for_item(a).is_some() {
                    self.reveal_tab = false;
                } else {
                    cx.notify();
                }
            } else {
                self.reveal_tab = false;
            }
        }
        let mut strip = div()
            .id("tab-strip")
            // As wide as its tabs, at most what the bar has left (the drag
            // area keeps DRAG_MIN): it gives way first, then scrolls.
            .flex_shrink()
            .flex()
            .items_center()
            .gap(px(4.0))
            .min_w_0()
            .h_full()
            .overflow_x_scroll()
            .track_scroll(&self.tab_scroll);
        let ghost = self.tab_ghost.clone().map(|(at, w, title, name, serial)| {
            let el = div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.0))
                .h(st.px(|m| m.control_height))
                .pl(px(10.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .rounded(st.px(|m| m.control_radius))
                .text_size(st.px(|m| m.ui_text))
                .text_color(st.c(|c| c.muted))
                .child(
                    svg()
                        .path(icon(name))
                        .size(px(14.0))
                        .text_color(st.c(|c| c.faint)),
                )
                .child(title)
                .with_animation(
                    ElementId::NamedInteger("tab-out".into(), serial),
                    gpui::Animation::new(motion::EXIT_BASE).with_easing(gpui::ease_out_quint()),
                    // The others slide over as it narrows; no fade.
                    move |el, v| el.w(px(w * (1.0 - v))),
                );
            (at, el)
        });
        let mut ghost = ghost;
        let mut pinned_row = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.0))
            .h_full();
        for (ix, tab) in self.tabs.iter().enumerate() {
            if ghost.as_ref().is_some_and(|g| g.0 == ix)
                && let Some((_, el)) = ghost.take()
            {
                strip = strip.child(el);
            }
            let on = self.active == Some(ix);
            let is_pin = ix < pinned;
            // The tab shown in the side pane of a split view.
            let side = !on && self.tools.split.as_ref() == Some(tab);
            let r = tab.read(cx);
            let title = r.title();
            // Unsaved: a dot where the close button sits, the close button
            // again under the pointer (as code editors show it).
            let dirty = r.has_unsaved_edits();
            // The whole file name (the tab truncates it), and the document's
            // own title when it has a readable one.
            let name = r.path.file_name().map(|n| n.to_string_lossy().to_string());
            let name = name.unwrap_or_else(|| title.to_string());
            let tip = match r.doc_title() {
                Some(t) => format!("{name} · {t}"),
                None => name,
            };
            let tip = if is_pin {
                format!("Pinned · {tip}")
            } else {
                tip
            };
            // A pinned tab shows a pin, as the sidebar's tab list does, so it
            // reads as pinned and not just as a narrower tab.
            let tab_icon = if is_pin { "pin" } else { tab_icon_for(&r.path) };
            let animate = self.booted
                && st.animations
                && self
                    .fresh_tabs
                    .iter()
                    .any(|(id, at)| *id == tab.entity_id() && at.elapsed() < TAB_FRESH);
            let tab_id = tab.entity_id().as_u64();
            let tab_el = crate::kbd::stop(div().id(("tab", ix)), st)
                .group("tab")
                .relative()
                .on_mouse_up(
                    MouseButton::Middle,
                    cx.listener(move |ws, _, window, cx| ws.close_tab(ix, window, cx)),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |ws, e: &MouseDownEvent, window, cx| {
                        ws.tab_menu(ix, e.position, window, cx)
                    }),
                )
                .flex()
                .items_center()
                .gap(px(8.0))
                .h(st.px(|m| m.control_height))
                .pl(px(10.0))
                .pr(px(6.0))
                .flex_none()
                // Crowded: every tab gets an equal share, at least 120 px,
                // exactly (they tile the strip); otherwise up to 220 px.
                .when(is_pin, |d| d.w(px(PIN_TAB_W)))
                .when(!is_pin && crowded, |d| d.w(px(tab_w)))
                .when(!is_pin && !crowded, |d| d.max_w(px(220.0)))
                .rounded(st.px(|m| m.control_radius))
                .text_size(st.px(|m| m.ui_text))
                .text_color(if on {
                    st.c(|c| c.text)
                } else {
                    st.c(|c| c.muted)
                })
                .when(on, |d| d.bg(st.c(|c| c.raised)).shadow(st.elev()))
                .when(!on, |d| {
                    d.hover(|d| d.bg(st.hover_bg()).text_color(st.c(|c| c.text)))
                })
                .when(side, |d| {
                    d.bg(st.c(|c| c.hover)).text_color(st.c(|c| c.text))
                })
                .tip(tip)
                .on_click(cx.listener(move |ws, _, window, cx| ws.activate(ix, window, cx)))
                // A divider in the gap before it, as browsers draw them, so
                // where one title ends and the next begins is plain. None
                // beside the open tab (its raised look is enough) or the
                // one under the pointer.
                .when(
                    ix > 0 && ix != pinned && !on && self.active != Some(ix - 1),
                    |d| {
                        d.child(
                            div()
                                .absolute()
                                .left(px(-2.5))
                                .top(px(9.0))
                                .bottom(px(9.0))
                                .w(px(1.0))
                                .bg(st.c(|c| c.line))
                                .group_hover("tab", |d| d.invisible()),
                        )
                    },
                )
                .child(svg().path(icon(tab_icon)).size(px(14.0)).text_color(if on {
                    st.c(|c| c.accent)
                } else {
                    st.c(|c| c.faint)
                }))
                .child(div().flex_1().min_w_0().truncate().child(title))
                .child(
                    div()
                        .id(("close", ix))
                        // A 22 px target, the icon as before.
                        .size(px(22.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(5.0))
                        .invisible()
                        .when(on || dirty, |d| d.visible())
                        .when((crowded || is_pin) && !on, |d| {
                            d.absolute().right(px(4.0)).bg(st.c(|c| c.bg))
                        })
                        // Over the title on a narrow tab, it's filled with
                        // the tab's own colour, hovered too, so no square of
                        // another shade shows. (One group-hover style per
                        // element: both go in this one.)
                        .group_hover("tab", {
                            let fill = ((crowded || is_pin) && !on)
                                .then(|| st.c(|c| c.bg).blend(st.hover_bg()));
                            move |d| match fill {
                                Some(c) => d.visible().bg(c),
                                None => d.visible(),
                            }
                        })
                        .hover(|d| d.bg(st.hover_bg()))
                        .tip(if dirty {
                            "Unsaved changes · Close tab  Ctrl+W"
                        } else {
                            "Close tab  Ctrl+W"
                        })
                        .on_click(cx.listener(move |ws, _, window, cx| {
                            cx.stop_propagation();
                            ws.close_tab(ix, window, cx)
                        }))
                        .relative()
                        .children(dirty.then(|| unsaved_dot("tab", st)))
                        .child(
                            svg()
                                .path(icon("close"))
                                .size(px(11.0))
                                .text_color(st.c(|c| c.faint))
                                .when(dirty, |d| d.invisible().group_hover("tab", |d| d.visible())),
                        ),
                );
            if is_pin {
                pinned_row = pinned_row.child(tab_el);
                continue;
            }
            // A new tab grows open as a closing one narrows away, so the
            // tabs after it and the + button glide aside instead of jumping.
            strip = strip.child(motion::grow_in(
                tab_el.when(animate, |d| d.overflow_hidden()),
                ElementId::NamedInteger("tab-in".into(), tab_id),
                animate,
                if crowded { tab_w } else { 220.0 },
                motion::BASE,
            ));
        }
        // The last tab closed: its ghost goes at the end.
        if let Some((_, el)) = ghost {
            strip = strip.child(el);
        }

        // "All tabs" appears once the strip overflows: a menu of every tab.
        let overflowing = self.tabs_overflow();
        // The open-tab count (Settings › Tabs), placed at the right below.
        let count = (st.tab_count && !self.tabs.is_empty()).then(|| {
            div()
                .id("tab-count")
                .flex_none()
                .h(px(18.0))
                .min_w(px(18.0))
                .px(px(6.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(st.c(|c| c.raised))
                .text_size(px(11.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(st.c(|c| c.muted))
                .tip(if self.tabs.len() == 1 {
                    "1 tab open".to_string()
                } else {
                    format!("{} tabs open", self.tabs.len())
                })
                .child(self.tabs.len().to_string())
        });
        // Tabs hidden past an edge of the strip: that edge fades into the bar
        // so it reads as "more this way" rather than a tab cut off. Without
        // the arrows, a hairline marks the edge too.
        let (hidden_left, hidden_right) = {
            let max = f32::from(self.tab_scroll.max_offset().width);
            let off = -f32::from(self.tab_scroll.offset().x);
            (overflowing && off > 0.5, overflowing && off < max - 0.5)
        };
        let bg = st.c(|c| c.bg);
        let fade = |left: bool| {
            let (from, to) = if left {
                (bg, bg.opacity(0.0))
            } else {
                (bg.opacity(0.0), bg)
            };
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .w(px(28.0))
                .map(|d| if left { d.left_0() } else { d.right_0() })
                .bg(gpui::linear_gradient(
                    90.0,
                    gpui::linear_color_stop(from, 0.0),
                    gpui::linear_color_stop(to, 1.0),
                ))
                .when(!arrows, |d| {
                    d.child(
                        div()
                            .absolute()
                            .top(px(8.0))
                            .bottom(px(8.0))
                            .w(px(1.0))
                            .map(|d| if left { d.left_0() } else { d.right_0() })
                            .bg(st.c(|c| c.line)),
                    )
                })
        };
        // Either side of the strip (beside it, so hovering one never lights
        // a tab under it), a plain chevron that pages the hidden tabs that
        // way into view, the way Firefox does: quiet until hovered, dimmed
        // once there's nothing more that way.
        let arrow = |left: bool, cx: &mut Context<Self>| {
            let more = if left { hidden_left } else { hidden_right };
            crate::kbd::stop(div().id(if left { "tabs-left" } else { "tabs-right" }), st)
                .flex_none()
                .w(px(TAB_ARROW_W))
                .h(st.px(|m| m.control_height))
                .flex()
                .items_center()
                .justify_center()
                .rounded(st.px(|m| m.control_radius))
                .when(more, |d| {
                    d.cursor_pointer()
                        .hover(|d| d.bg(st.hover_bg()))
                        .active(|d| d.bg(st.ca(|c| c.text, 0.12)))
                        .tip(if left {
                            "Tabs to the left"
                        } else {
                            "Tabs to the right"
                        })
                        .on_click(cx.listener(move |ws, _, _, cx| {
                            cx.stop_propagation();
                            ws.scroll_tabs(!left, cx)
                        }))
                })
                .child(
                    svg()
                        .path(icon(if left {
                            "chevron-left"
                        } else {
                            "chevron-right"
                        }))
                        .size(px(14.0))
                        .text_color(if more {
                            st.c(|c| c.muted)
                        } else {
                            st.ca(|c| c.muted, 0.35)
                        }),
                )
        };
        let strip = div()
            .relative()
            .flex()
            .flex_shrink()
            .min_w_0()
            .h_full()
            .child(strip)
            // The wheel over the strip glides it (`wheel_tabs`). Caught
            // before the strip's own scrolling, which would jump.
            .child(
                gpui::canvas(|_, _, _| {}, {
                    let ws = cx.entity().downgrade();
                    move |bounds, _, window, _| {
                        window.on_mouse_event(
                            move |e: &gpui::ScrollWheelEvent, phase, _, cx: &mut gpui::App| {
                                if phase != gpui::DispatchPhase::Capture
                                    || !bounds.contains(&e.position)
                                {
                                    return;
                                }
                                if let Some(ws) = ws.upgrade() {
                                    cx.stop_propagation();
                                    ws.update(cx, |ws, cx| ws.wheel_tabs(e.delta, cx));
                                }
                            },
                        );
                    }
                })
                .absolute()
                .inset_0(),
            )
            .when(hidden_left, |d| d.child(fade(true)))
            .when(hidden_right, |d| d.child(fade(false)));
        let (arrow_l, arrow_r) = if arrows {
            (Some(arrow(true, cx)), Some(arrow(false, cx)))
        } else {
            (None, None)
        };
        bar = bar
            // Pinned tabs: always in view, a hairline after them.
            .when(pinned > 0, |b| {
                b.child(pinned_row).child(
                    div()
                        .flex_none()
                        .w(px(1.0))
                        .h(px(20.0))
                        .mx(px(2.0))
                        .bg(st.c(|c| c.line)),
                )
            })
            .children(arrow_l)
            .child(strip)
            .children(arrow_r)
            // New tab (Settings › Appearance › Tabs): Home, with Open file…
            // and the recent books, or the Open dialog straight away. Not
            // when nothing is open: Home is all there is.
            .when(!self.tabs.is_empty(), |b| {
                let open = st.new_tab == crate::settings::NewTab::OpenFile;
                b.child(
                    icon_button("new-tab", "plus", false, st)
                        .flex_none()
                        .tip(if open {
                            "New tab: open a file  Ctrl+O"
                        } else {
                            "New tab: Home and Open file…"
                        })
                        .on_click(cx.listener(move |ws, _, window, cx| {
                            if open {
                                ws.open_dialog(window, cx)
                            } else {
                                ws.show_home(window, cx)
                            }
                        })),
                )
            })
            .when(overflowing, |b| {
                b.child(
                    icon_button("all-tabs", "chevron-down", false, st)
                        .flex_none()
                        .tip("All tabs")
                        .on_click(cx.listener(|ws, e: &gpui::ClickEvent, window, cx| {
                            ws.all_tabs_menu(e.position(), window, cx)
                        })),
                )
            });
        let pill = self.update_pill(st, cx);
        let actions = self.title_actions(st, self.title_squeezed, cx);
        bar.child(drag_area(
            div()
                .id("drag")
                .flex_1()
                // Always leave room to drag the window.
                .min_w(px(DRAG_MIN))
                .h_full(),
        ))
        // The tab count sits on the right, before the title-bar buttons.
        .children(count.map(|c| c.mr(px(6.0))))
        .children(actions)
        .children(pill)
        .when(self.own_buttons, |b| b.children(window_buttons(st)))
        // Last, so the unfolded titles lie over the tabs.
        .children(fold)
        .into_any_element()
    }

    fn sidebar_view(
        &mut self,
        reader: Option<&Entity<Reader>>,
        st: &Style,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tabs_here = st.tabs == TabsAt::Sidebar && st.shows_tabs();
        let tabs_panel = tabs_here.then(|| self.vertical_tabs(st, cx));
        let Some(reader) = reader.cloned() else {
            // Home with tabs in the sidebar: only the open documents.
            return self.sidebar_frame(tabs_panel, None, st, cx);
        };
        if self.side_pane == SidePane::Marks {
            let pane = self.marks_pane(&reader, st, cx);
            return self.sidebar_frame(tabs_panel, Some(pane), st, cx);
        }
        if self.side_pane == SidePane::Pages && !reader.read(cx).is_markdown() {
            let pane = reader.update(cx, |r, cx| r.pages_pane(cx));
            return self.sidebar_frame(tabs_panel, Some(pane), st, cx);
        }
        if self.side_pane == SidePane::Bookmarks {
            let pane = self.bookmarks_pane(&reader, st, cx);
            let pane = if reader.read(cx).bookmarks().is_empty() {
                pane
            } else {
                self.with_side_search(pane, st)
            };
            return self.sidebar_frame(tabs_panel, Some(pane), st, cx);
        }
        if self.side_pane == SidePane::Signatures {
            let pane = self.signatures_pane(&reader, st, cx);
            return self.sidebar_frame(tabs_panel, Some(pane), st, cx);
        }
        // A comic: its series' chapters, looked up once.
        let path = reader.read(cx).path.clone();
        self.look_up_chapters(&path, cx);
        if self.side_pane == SidePane::Chapters && self.has_chapters(cx) {
            let pane = self.chapters_pane(&reader, st, cx);
            let pane = self.with_side_search(pane, st);
            return self.sidebar_frame(tabs_panel, Some(pane), st, cx);
        }
        // Contents: reused from the last frame while what it shows is the
        // same (the page it's on decides the ringed entry).
        let r = reader.read(cx);
        let key = TocKey {
            reader: reader.entity_id(),
            outline: outline_hash(r.outline()),
            active: toc_active(&self.toc_pages, r.contents_spot()),
            markdown: r.is_markdown(),
            folds: self.toc_folds,
            serial: self.sidebar_serial,
            style: self.style_serial,
            query: {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                self.side_search.query.hash(&mut h);
                h.finish()
            },
        };
        let has_outline = !r.outline().is_empty();
        self.toc_reader = Some(reader.clone());
        let view = match &self.toc_view {
            Some(v) => v.clone(),
            None => {
                let ws = cx.entity().downgrade();
                let v = cx.new(|_| TocView { ws });
                self.toc_view = Some(v.clone());
                v
            }
        };
        let view = gpui::AnyView::from(view);
        let pane = if self.toc_key == Some(key) {
            view.cached(gpui::StyleRefinement::default().size_full())
                .into_any_element()
        } else {
            self.toc_key = Some(key);
            view.into_any_element()
        };
        let pane = if has_outline {
            self.with_side_search(pane, st)
        } else {
            pane
        };
        self.sidebar_frame(tabs_panel, Some(pane), st, cx)
    }

    /// The contents list's rows (drawn by [`TocView`]).
    fn toc_list(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let st = Style::get(cx).clone();
        let st = &st;
        let Some(reader) = self.toc_reader.clone() else {
            return div().into_any_element();
        };
        let mut rows = Vec::new();
        let query = self.side_search.query.clone();
        let (current, markdown) = {
            let r = reader.read(cx);
            if query.is_empty() {
                flatten(
                    r.outline(),
                    0,
                    &mut Vec::new(),
                    self.toc_toggled.get(&r.path),
                    &mut rows,
                );
            } else {
                side_search::filter_outline(r.outline(), &query, 0, &mut Vec::new(), &mut rows);
            }
            (r.contents_spot(), r.is_markdown())
        };
        let labels = reader.read(cx).labels(st).map(<[String]>::to_vec);
        self.toc_pages = rows
            .iter()
            .map(|row| row.item.page.map(|p| (p, row.item.y)))
            .collect();
        let active_ix = toc_active(&self.toc_pages, current);
        if rows.is_empty() {
            return div()
                .p(px(8.0))
                .child(
                    div()
                        .px(px(8.0))
                        .py(px(6.0))
                        .text_size(st.px(|m| m.ui_text))
                        .text_color(st.c(|c| c.faint))
                        .child(if query.is_empty() {
                            "This document has no contents list."
                        } else {
                            "No headings match."
                        }),
                )
                .into_any_element();
        }
        // Only the rows in view are built and drawn (a book's contents can
        // run to thousands of entries; drawing them all, even reused from
        // the last frame, cost a third of each scrolling frame).
        let count = rows.len();
        self.toc_data = Some(Rc::new(TocData {
            rows,
            active: active_ix,
            labels,
            markdown,
            reader,
            stagger: st.animations && self.sidebar_serial > 0,
            serial: self.sidebar_serial,
        }));
        gpui::uniform_list(
            "toc-list",
            count,
            cx.processor(|ws, range: std::ops::Range<usize>, _, cx| {
                let Some(d) = ws.toc_data.clone() else {
                    return Vec::new();
                };
                let st = Style::get(cx).clone();
                let first = toc_stagger_first(&mut ws.toc_stagger_from, d.serial, range.start);
                range
                    .filter(|&ix| ix < d.rows.len())
                    .map(|ix| ws.toc_row(&d, ix, first, &st, cx))
                    .collect()
            }),
        )
        .track_scroll(self.toc_scroll.clone())
        .size_full()
        .py(px(8.0))
        .into_any_element()
    }

    /// A notch of the mouse wheel over the sidebar: on top of the list's
    /// own step (a few text lines), enough more that it moves half again as
    /// far as a notch moves the pages, so a long list is quick to get
    /// through. Runs after the list has scrolled; a touchpad scrolls as it is.
    fn wheel_sidebar(
        &mut self,
        e: &gpui::ScrollWheelEvent,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let gpui::ScrollDelta::Lines(l) = e.delta else {
            return;
        };
        if l.y == 0.0 {
            return;
        }
        let page_line = Style::get(cx).wheel_step.line_px();
        let extra = l.y * (page_line * 1.5 - f32::from(window.line_height())).max(0.0);
        let handle = match self.side_pane {
            SidePane::Contents => self.toc_scroll.0.borrow().base_handle.clone(),
            SidePane::Pages => match self.active_reader() {
                Some(r) if !r.read(cx).is_markdown() => r.read(cx).pages_scroll(),
                _ => self.side_scroll.clone(),
            },
            _ => self.side_scroll.clone(),
        };
        let (off, max) = (handle.offset(), handle.max_offset());
        let y = (f32::from(off.y) + extra).clamp(-f32::from(max.height), 0.0);
        if (y - f32::from(off.y)).abs() > f32::EPSILON {
            handle.set_offset(gpui::point(off.x, px(y)));
            cx.notify();
        }
    }

    /// One row of the contents list; `first` is the row the stagger counts
    /// from (the first in view when the sidebar opened).
    fn toc_row(
        &mut self,
        d: &TocData,
        ix: usize,
        first: usize,
        st: &Style,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let TocRow {
            depth,
            item,
            key,
            kids,
            open,
        } = &d.rows[ix];
        let (depth, kids, open) = (*depth, *kids, *open);
        let key = key.clone();
        let item = shallow(item);
        let on = Some(ix) == d.active;
        let (labels, markdown) = (&d.labels, d.markdown);
        let reader = d.reader.clone();
        let doc_path = reader.read(cx).path.clone();
        let target = item.page;
        let spot = item.y;
        let menu_reader = reader.clone();
        let menu_title = item.title.clone();
        let reader = reader.clone();
        let row = div()
            .id(("toc", ix))
            .cursor_pointer()
            .relative()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |ws, e: &MouseDownEvent, window, cx| {
                    ws.toc_menu(
                        menu_reader.clone(),
                        target,
                        menu_title.clone(),
                        e.position,
                        window,
                        cx,
                    )
                }),
            )
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(st.px(|m| m.list_row))
            .pl(px(8.0 + depth.min(8) as f32 * 14.0))
            .pr(px(8.0))
            .rounded(st.px(|m| m.control_radius))
            .text_size(st.px(|m| m.ui_text))
            .text_color(if on {
                st.c(|c| c.text)
            } else {
                st.c(|c| c.muted)
            })
            .when(on, |d| d.bg(st.c(|c| c.raised)).shadow(st.elev()))
            .hover(|d| {
                d.bg(if on { st.raised_hover() } else { st.hover_bg() })
                    .text_color(st.c(|c| c.text))
            })
            .on_click(move |_, _, cx| {
                if let Some(p) = target {
                    reader.update(cx, |r, cx| r.jump_to_spot(p, spot, cx));
                }
            })
            .child(if kids {
                // Entries under it: a chevron that folds them away.
                div()
                    .id(("toc-fold", ix))
                    .cursor_pointer()
                    .size(px(16.0))
                    .ml(px(-3.0))
                    .mr(px(-3.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.0))
                    .hover(|d| d.bg(st.hover_bg()))
                    .tip(if open { "Fold" } else { "Unfold" })
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        cx.stop_propagation();
                        let set = ws.toc_toggled.entry(doc_path.clone()).or_default();
                        if !set.remove(&key) {
                            set.insert(key.clone());
                        }
                        ws.toc_folds += 1;
                        cx.notify();
                    }))
                    .child(
                        svg()
                            .path(icon(if open {
                                "chevron-down"
                            } else {
                                "chevron-right"
                            }))
                            .size(px(12.0))
                            .text_color(if on {
                                st.c(|c| c.accent)
                            } else {
                                st.c(|c| c.muted)
                            }),
                    )
                    .into_any_element()
            } else {
                div()
                    .size(px(10.0))
                    .flex_none()
                    .rounded_full()
                    .border_1()
                    .border_color(if on {
                        st.c(|c| c.accent)
                    } else {
                        st.c(|c| c.ring)
                    })
                    .when(on, |d| d.bg(st.c(|c| c.accent)))
                    .into_any_element()
            })
            .child(
                div()
                    .flex_1()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    // A heading with no words still has a place in the
                    // list: say so rather than show a blank row.
                    .when(item.title.trim().is_empty(), |d| {
                        d.italic().text_color(st.c(|c| c.faint))
                    })
                    .child(untitled(item.title, "Untitled section")),
            )
            // Markdown entries point at blocks, not pages: no number.
            .children(item.page.filter(|_| !markdown).map(|p| {
                div()
                    .text_size(px(11.5))
                    .text_color(st.c(|c| c.faint))
                    .child(labels.as_ref().map_or_else(
                        || format!("{}", p + 1),
                        |l| {
                            l.get(p as usize)
                                .cloned()
                                .unwrap_or_else(|| format!("{}", p + 1))
                        },
                    ))
            }));
        div()
            .px(px(8.0))
            .pb(px(1.0))
            .child(motion::enter(
                row,
                ElementId::NamedInteger(format!("toc-{}", d.serial).into(), ix as u64),
                d.stagger,
                motion::From::Left(8.0),
                motion::BASE,
                // Staggered from the first row in view when the sidebar
                // opened, not the list's top. Fixed for the opening: a delay
                // that changed while the row entered crashed GPUI (#77).
                motion::stagger(ix.saturating_sub(first)),
            ))
            .into_any_element()
    }

    /// The Marks pane: export, then one row per mark or annotation.
    fn marks_pane(
        &mut self,
        reader: &Entity<Reader>,
        st: &Style,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let rows = reader.update(cx, |r, cx| {
            r.load_file_annots(cx);
            r.mark_rows(cx)
        });
        let pdf = reader.read(cx).is_pdf();
        let mut col = div().flex().flex_col().gap(px(1.0)).p(px(8.0));
        let export = |id: &'static str, label: &'static str, csv: bool| {
            let reader = reader.clone();
            div()
                .id(id)
                .cursor_pointer()
                .px(px(8.0))
                .h(px(24.0))
                .flex()
                .items_center()
                .rounded(st.px(|m| m.control_radius))
                .text_size(px(11.5))
                .text_color(st.c(|c| c.muted))
                .hover(|d| d.bg(st.hover_bg()).text_color(st.c(|c| c.text)))
                .child(label)
                .on_click(cx.listener(move |ws, _, _, cx| ws.export_marks(&reader, csv, cx)))
        };
        // Export only when there's something to export.
        if !rows.is_empty() {
            col = col.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .px(px(4.0))
                    .pb(px(6.0))
                    .text_size(px(11.5))
                    .text_color(st.c(|c| c.faint))
                    .child("Export")
                    .child(export("marks-md", "Markdown", false))
                    .child(export("marks-csv", "CSV", true)),
            );
        }
        if rows.is_empty() {
            col = col.child(
                div()
                    .px(px(8.0))
                    .py(px(6.0))
                    .text_size(st.px(|m| m.ui_text))
                    .text_color(st.c(|c| c.faint))
                    .child("No marks yet. Select text and press H, or draw with Ctrl+Shift+D."),
            );
        }
        for (ix, row) in rows.into_iter().enumerate() {
            let page = row.page;
            let jump = reader.clone();
            let dot = match row.colour {
                Some((r, g, b)) => gpui::Rgba {
                    r: f32::from(r) / 255.0,
                    g: f32::from(g) / 255.0,
                    b: f32::from(b) / 255.0,
                    a: 1.0,
                }
                .into(),
                None => st.c(|c| c.ring),
            };
            let pending = match row.source {
                crate::reader::MarkSource::Kitab(_) if pdf => Some("Not saved into the file yet"),
                crate::reader::MarkSource::Kitab(_) => Some("Kept in Kitab"),
                crate::reader::MarkSource::File { page, index }
                    if reader.read(cx).is_annot_deleted(page, index) =>
                {
                    Some("Deleted from the PDF when you save (Ctrl+S)")
                }
                crate::reader::MarkSource::File { page, index }
                    if reader.read(cx).file_annot_new_text(page, index).is_some() =>
                {
                    Some("Text changed. Saved into the PDF when you save (Ctrl+S)")
                }
                crate::reader::MarkSource::File { .. } => None,
            };
            // Annotations the PDF already has (made here or in another app)
            // can have their text edited, and the edit taken back.
            let (edit, revert) = match row.source {
                crate::reader::MarkSource::File { page, index }
                    if !reader.read(cx).is_annot_deleted(page, index) =>
                {
                    let changed = reader.read(cx).file_annot_new_text(page, index).is_some();
                    let r = reader.clone();
                    // Shows when the row is pointed at, like Delete.
                    let edit = div()
                        .id(("mark-edit", ix))
                        .cursor_pointer()
                        .size(px(22.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(6.0))
                        .opacity(0.0)
                        .group_hover("mark-row", |s| s.opacity(1.0))
                        .hover(|d| d.bg(st.c(|c| c.raised)))
                        .tip("Edit its text")
                        .child(
                            svg()
                                .path(icon("edit"))
                                .size(px(12.0))
                                .text_color(st.c(|c| c.muted)),
                        )
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            r.update(cx, |r, cx| r.edit_file_annot(page, index, true, window, cx));
                        });
                    // Under the "Text changed" line, so the row's buttons
                    // don't narrow its text.
                    let r = reader.clone();
                    let revert = changed.then(|| {
                        div()
                            .id(("mark-revert", ix))
                            .cursor_pointer()
                            .text_size(px(11.5))
                            .text_color(st.c(|c| c.accent))
                            .hover(|d| d.underline())
                            .child("Keep its own text")
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                r.update(cx, |r, cx| r.revert_file_annot_text(page, index, cx));
                            })
                    });
                    (Some(edit), revert)
                }
                _ => (None, None),
            };
            // Long text shows its first lines, and all of it on request. The
            // panel fits about 35 characters a line, so past ~90 it's more
            // than three lines.
            let source = row.source;
            let expanded = reader.read(cx).is_mark_expanded(source);
            let long = row
                .text
                .as_deref()
                .is_some_and(|t| t.chars().count() > 90 || t.lines().count() > 3);
            let more = long.then(|| {
                let r = reader.clone();
                div()
                    .id(("mark-more", ix))
                    .cursor_pointer()
                    .text_size(px(11.5))
                    .text_color(st.c(|c| c.accent))
                    .hover(|d| d.underline())
                    .child(if expanded { "Show less" } else { "Show more" })
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        r.update(cx, |r, cx| r.toggle_mark_expanded(source, cx));
                    })
            });
            let delete = match row.source {
                crate::reader::MarkSource::Kitab(local) => {
                    let r = reader.clone();
                    Some(
                        div()
                            .id(("mark-del", ix))
                            .cursor_pointer()
                            .size(px(22.0))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(6.0))
                            // Shows when the row is pointed at.
                            .opacity(0.0)
                            .group_hover("mark-row", |s| s.opacity(1.0))
                            .hover(|d| d.bg(st.c(|c| c.raised)))
                            .tip("Delete  Ctrl+Z brings it back")
                            .child(
                                svg()
                                    .path(icon("close"))
                                    .size(px(12.0))
                                    .text_color(st.c(|c| c.muted)),
                            )
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                r.update(cx, |r, cx| r.delete_mark(local, cx));
                            }),
                    )
                }
                crate::reader::MarkSource::File { page, index } => {
                    let r = reader.clone();
                    let gone = reader.read(cx).is_annot_deleted(page, index);
                    Some(
                        div()
                            .id(("mark-del", ix))
                            .cursor_pointer()
                            .size(px(22.0))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(6.0))
                            .opacity(if gone { 1.0 } else { 0.0 })
                            .group_hover("mark-row", |s| s.opacity(1.0))
                            .hover(|d| d.bg(st.c(|c| c.raised)))
                            .tip(if gone {
                                "Keep it after all"
                            } else {
                                "Delete from the PDF (on save)"
                            })
                            .child(
                                svg()
                                    .path(icon(if gone { "undo" } else { "trash" }))
                                    .size(px(12.0))
                                    .text_color(st.c(|c| c.muted)),
                            )
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                r.update(cx, |r, cx| {
                                    if gone {
                                        r.restore_file_annot(page, index, cx)
                                    } else {
                                        r.delete_file_annot(page, index, cx)
                                    }
                                });
                            }),
                    )
                }
            };
            col = col.child(
                div()
                    .id(("mark-row", ix))
                    .cursor_pointer()
                    .group("mark-row")
                    .flex()
                    .items_start()
                    .gap(px(8.0))
                    .px(px(8.0))
                    .py(px(6.0))
                    .rounded(st.px(|m| m.control_radius))
                    .hover(|d| d.bg(st.hover_bg()))
                    .on_click(move |_, _, cx| jump.update(cx, |r, cx| r.jump_to(page, cx)))
                    .child(
                        div()
                            .mt(px(4.0))
                            .size(px(10.0))
                            .flex_none()
                            .rounded_full()
                            .bg(dot),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .text_size(st.px(|m| m.ui_text))
                                    .text_color(st.c(|c| c.text))
                                    .child(row.kind.clone())
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(st.c(|c| c.faint))
                                            .child(format!("{}", page + 1)),
                                    ),
                            )
                            .children(row.text.map(|t| {
                                div()
                                    .text_size(px(12.0))
                                    .text_color(st.c(|c| c.muted))
                                    .line_height(px(MARK_TEXT_LINE))
                                    // Three lines by height, not `line_clamp`:
                                    // gpui caches wrapped text without its
                                    // line limit, so after a clamp "Show
                                    // more" would get the clamped layout back.
                                    .when(!expanded, |d| {
                                        d.max_h(px(MARK_TEXT_LINE * 3.0)).overflow_hidden()
                                    })
                                    .child(t)
                            }))
                            .children(more)
                            .children(pending.map(|p| {
                                div()
                                    .text_size(px(11.0))
                                    .text_color(st.c(|c| c.faint))
                                    .child(p)
                            }))
                            .children(revert),
                    )
                    .children(edit)
                    .children(delete),
            );
        }
        col.into_any_element()
    }

    /// The Bookmarks pane: one row per bookmarked page.
    fn bookmarks_pane(
        &mut self,
        reader: &Entity<Reader>,
        st: &Style,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let query = self.side_search.query.clone();
        let (all, current, can) = {
            let r = reader.read(cx);
            (
                r.bookmarks().to_vec(),
                r.current_page() as u32,
                r.can_bookmark(),
            )
        };
        let rows: Vec<_> = all
            .iter()
            .filter(|b| side_search::matches(&b.title, &query))
            .cloned()
            .collect();
        let mut col = div().flex().flex_col().gap(px(1.0)).p(px(8.0));
        if rows.is_empty() && !all.is_empty() {
            col = col.child(
                div()
                    .px(px(8.0))
                    .py(px(6.0))
                    .text_size(st.px(|m| m.ui_text))
                    .text_color(st.c(|c| c.faint))
                    .child("No bookmarks match."),
            );
        }
        if all.is_empty() {
            let hint = if can {
                "No bookmarks. Press Ctrl+D on a page to add one."
            } else {
                "Books that re-flow don't take bookmarks yet."
            };
            col = col.child(
                div()
                    .px(px(8.0))
                    .py(px(6.0))
                    .text_size(st.px(|m| m.ui_text))
                    .text_color(st.c(|c| c.faint))
                    .child(hint),
            );
        }
        for (ix, b) in rows.into_iter().enumerate() {
            let page = b.page;
            let on = page == current;
            let (jump, del) = (reader.clone(), reader.clone());
            col = col.child(
                div()
                    .id(("bm-row", ix))
                    .group("bm-row")
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .h(st.px(|m| m.list_row))
                    .px(px(8.0))
                    .rounded(st.px(|m| m.control_radius))
                    .text_size(st.px(|m| m.ui_text))
                    .text_color(if on {
                        st.c(|c| c.text)
                    } else {
                        st.c(|c| c.muted)
                    })
                    .when(on, |d| d.bg(st.c(|c| c.raised)).shadow(st.elev()))
                    .hover(|d| {
                        d.bg(if on { st.raised_hover() } else { st.hover_bg() })
                            .text_color(st.c(|c| c.text))
                    })
                    .on_click(move |_, _, cx| jump.update(cx, |r, cx| r.jump_to(page, cx)))
                    .child(
                        svg()
                            .path(icon("bookmark"))
                            .size(px(13.0))
                            .flex_none()
                            .text_color(st.c(|c| c.accent)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .when(b.title.trim().is_empty(), |d| {
                                d.italic().text_color(st.c(|c| c.faint))
                            })
                            .child(untitled(b.title, "Untitled bookmark")),
                    )
                    .child(
                        div()
                            .id(("bm-del", ix))
                            .size(px(22.0))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(6.0))
                            .opacity(0.0)
                            .group_hover("bm-row", |s| s.opacity(1.0))
                            .hover(|d| d.bg(st.c(|c| c.raised)))
                            .tip("Remove bookmark")
                            .child(
                                svg()
                                    .path(icon("close"))
                                    .size(px(12.0))
                                    .text_color(st.c(|c| c.muted)),
                            )
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                del.update(cx, |r, cx| r.remove_bookmark(page, cx));
                            }),
                    ),
            );
        }
        col.into_any_element()
    }

    /// Save the marks as Markdown or CSV next to the document.
    fn export_marks(&mut self, reader: &Entity<Reader>, csv: bool, cx: &mut Context<Self>) {
        let (content, name, dir) = reader.update(cx, |r, cx| {
            let content = if csv {
                r.marks_csv(cx)
            } else {
                r.marks_markdown(cx)
            };
            let stem = r
                .path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "marks".into());
            let ext = if csv { "csv" } else { "md" };
            let dir = r.path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
            (content, format!("{stem} - marks.{ext}"), dir)
        });
        let rx = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn(async move |this, cx| {
            let picked = rx.await;
            // The picker couldn't open (Linux without a desktop portal): say so.
            if matches!(picked, Ok(Err(_)) | Err(_)) {
                let _ = this.update(cx, |ws, cx| ws.picker_failed(cx));
            }
            let Ok(Ok(Some(out))) = picked else {
                return;
            };
            let written = cx
                .background_spawn({
                    let out = out.clone();
                    async move {
                        std::fs::write(&out, content)
                            .map(|_| out)
                            .map_err(|e| e.to_string())
                    }
                })
                .await;
            let _ = this.update(cx, |ws, cx| ws.report(written, "Exported", cx));
        })
        .detach();
    }

    /// The sidebar: with tabs in the sidebar, a header (sidebar, Home, open)
    /// and the open documents; then Contents when a document is showing.
    fn sidebar_frame(
        &mut self,
        tabs_panel: Option<AnyElement>,
        contents: Option<AnyElement>,
        st: &Style,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let heading = |text: &'static str| {
            div()
                .flex()
                .items_center()
                .h(px(32.0))
                .px(px(16.0))
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(st.c(|c| c.muted))
                .child(text)
        };
        let has_tabs = tabs_panel.is_some();
        // The Signatures pane shows for a signed PDF only.
        let signed = self
            .active_reader()
            .and_then(|r| r.read(cx).signatures().map(|s| !s.is_empty()))
            .unwrap_or(false);
        let chapters = self.has_chapters(cx);
        div()
            .id("sidebar")
            .w(px(self.sidebar_w))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .relative()
            .bg(st.c(|c| c.panel))
            .border_r_1()
            .border_color(st.c(|c| c.line))
            .child(self.sidebar_edge(st, cx))
            .when(has_tabs, |d| {
                d.child(
                    div()
                        .id("sidebar-head")
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(4.0))
                        .h(px(crate::reader::TOP_INSET))
                        .pl(lead(8.0))
                        .pr(px(8.0))
                        .child(
                            icon_button("side-sidebar", "sidebar", true, st)
                                .tip("Sidebar  Ctrl+B")
                                .on_click(cx.listener(|ws, _, _, cx| ws.toggle_sidebar(cx))),
                        )
                        .child(
                            icon_button("side-home", "home", self.active.is_none(), st)
                                .tip("Home  Ctrl+Shift+H")
                                .on_click(
                                    cx.listener(|ws, _, window, cx| ws.show_home(window, cx)),
                                ),
                        )
                        .child(drag_area(div().id("side-drag").flex_1().h_full()))
                        .child(
                            icon_button("side-open", "plus", false, st)
                                .tip("Open a file  Ctrl+O")
                                .on_click(
                                    cx.listener(|ws, _, window, cx| ws.open_dialog(window, cx)),
                                ),
                        ),
                )
                .child(heading("Open"))
            })
            .children(tabs_panel)
            .when_some(contents, |d, col| {
                // With tabs on top, the Contents header carries the hide
                // button (with tabs in the sidebar it's in the sidebar's head).
                let pane = self.shown_pane(cx);
                let pane_tab = |p: SidePane, icon_name: &'static str, tip: &'static str| {
                    icon_button(icon_name, icon_name, pane == p, st)
                        .tip(tip)
                        .on_click(cx.listener(move |ws, _, _, cx| ws.show_pane(p, cx)))
                };
                // Every pane this document has, in the header's order.
                let mut panes: Vec<(SidePane, &'static str, &'static str)> = Vec::new();
                if chapters {
                    panes.push((SidePane::Chapters, "book", "Chapters"));
                }
                panes.push((SidePane::Contents, "outline", "Contents"));
                panes.push((SidePane::Marks, "highlight", "Marks and annotations"));
                panes.push((SidePane::Pages, "pages", "Page thumbnails"));
                panes.push((SidePane::Bookmarks, "bookmark", "Bookmarks  Ctrl+D"));
                if signed {
                    panes.push((SidePane::Signatures, "shield", "Signatures"));
                }
                // As the sidebar narrows the title goes first, then the
                // buttons fold into ⋯ from the right; the pane on show stays.
                let step = f32::from(st.px(|m| m.icon_button)) + 2.0;
                let hide_w = if has_tabs { 0.0 } else { step };
                let avail = self.sidebar_w - 24.0 - hide_w;
                let title_w = pane.label().chars().count() as f32 * 7.0 + 12.0;
                let active = panes.iter().position(|(p, _, _)| *p == pane);
                let (show_title, shown, folded) =
                    sidebar_size::header_fit(avail, title_w, step, panes.len(), active);
                let title = if show_title { pane.label() } else { "" };
                let folded: Vec<_> = folded.iter().map(|i| panes[*i]).collect();
                let more = (!folded.is_empty()).then(|| {
                    icon_button("side-more", "more", false, st)
                        .tip("More panes")
                        .on_click(cx.listener(move |ws, e: &gpui::ClickEvent, window, cx| {
                            ws.folded_panes_menu(e.position(), folded.clone(), window, cx)
                        }))
                });
                let contents_head = heading(title)
                    .justify_between()
                    .pr(px(8.0))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .gap(px(2.0))
                            .ml_auto()
                            .children(shown.iter().map(|i| {
                                let (p, icon_name, tip) = panes[*i];
                                pane_tab(p, icon_name, tip)
                            }))
                            .children(more),
                    )
                    .when(!has_tabs, |h| {
                        h.child(
                            icon_button("side-hide", "sidebar", false, st)
                                .tip("Hide sidebar  Ctrl+B")
                                .on_click(cx.listener(|ws, _, _, cx| ws.toggle_sidebar(cx))),
                        )
                    });
                // Switching panes: the new one rises in, as Settings sections do.
                d.child(contents_head).child(motion::enter(
                    div()
                        .id("toc-scroll")
                        .relative()
                        .flex_1()
                        .overflow_y_scroll()
                        .track_scroll(&self.side_scroll)
                        .on_scroll_wheel(cx.listener(
                            |ws, e: &gpui::ScrollWheelEvent, window, cx| {
                                ws.wheel_sidebar(e, window, cx);
                            },
                        ))
                        .child(col),
                    ElementId::NamedInteger("side-pane".into(), pane as u64),
                    st.animations,
                    motion::From::Below(6.0),
                    motion::BASE,
                    Duration::ZERO,
                ))
            })
            .into_any_element()
    }

    /// Open documents as a list (tabs in the sidebar): title, the page you are
    /// on, a close button on hover. Middle-click closes, right-click is the tab menu.
    fn vertical_tabs(&mut self, st: &Style, cx: &mut Context<Self>) -> AnyElement {
        let mut list = div().flex().flex_col().gap(px(2.0)).px(px(8.0)).pb(px(8.0));
        for (ix, tab) in self.tabs.iter().enumerate() {
            let on = self.active == Some(ix);
            let is_pin = ix < self.pinned_n;
            if ix > 0 && ix == self.pinned_n {
                list = list.child(
                    div()
                        .h(px(1.0))
                        .mx(px(6.0))
                        .my(px(4.0))
                        .bg(st.c(|c| c.line)),
                );
            }
            let side = !on && self.tools.split.as_ref() == Some(tab);
            let r = tab.read(cx);
            let title = r.title();
            let vdirty = r.has_unsaved_edits();
            let where_ = (r.status == crate::reader::Status::Open)
                .then(|| format!("{}/{}", r.current_page() + 1, r.page_count()));
            list = list.child(
                div()
                    .id(("vtab", ix))
                    .group("vtab")
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .h(st.px(|m| m.list_row))
                    .pl(px(10.0))
                    .pr(px(6.0))
                    .rounded(st.px(|m| m.control_radius))
                    .text_size(st.px(|m| m.ui_text))
                    .text_color(if on {
                        st.c(|c| c.text)
                    } else {
                        st.c(|c| c.muted)
                    })
                    .when(on, |d| d.bg(st.c(|c| c.raised)).shadow(st.elev()))
                    .when(side, |d| d.bg(st.selected_bg()))
                    .hover(|d| {
                        d.bg(if on { st.raised_hover() } else { st.hover_bg() })
                            .text_color(st.c(|c| c.text))
                    })
                    .on_click(cx.listener(move |ws, _, window, cx| ws.activate(ix, window, cx)))
                    .on_mouse_up(
                        MouseButton::Middle,
                        cx.listener(move |ws, _, window, cx| ws.close_tab(ix, window, cx)),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |ws, e: &MouseDownEvent, window, cx| {
                            ws.tab_menu(ix, e.position, window, cx)
                        }),
                    )
                    .child(
                        svg()
                            .path(icon(if is_pin { "pin" } else { tab_icon_for(&r.path) }))
                            .size(px(14.0))
                            .text_color(if on {
                                st.c(|c| c.accent)
                            } else {
                                st.c(|c| c.faint)
                            }),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(title))
                    .children(where_.map(|w| {
                        div()
                            .flex_none()
                            .text_size(px(11.0))
                            .text_color(st.c(|c| c.faint))
                            .group_hover("vtab", |d| d.invisible())
                            .child(w)
                    }))
                    .child(
                        div()
                            .id(("vclose", ix))
                            .absolute()
                            .right(px(6.0))
                            .size(px(18.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(5.0))
                            .invisible()
                            .when(vdirty, |d| d.visible())
                            .group_hover("vtab", |d| d.visible())
                            .children(vdirty.then(|| unsaved_dot("vtab", st)))
                            .hover(|d| d.bg(st.c(|c| c.raised)))
                            .tip("Close tab  Ctrl+W")
                            .on_click(cx.listener(move |ws, _, window, cx| {
                                cx.stop_propagation();
                                ws.close_tab(ix, window, cx)
                            }))
                            .child(
                                svg()
                                    .path(icon("close"))
                                    .size(px(11.0))
                                    .text_color(st.c(|c| c.faint))
                                    .when(vdirty, |d| {
                                        d.invisible().group_hover("vtab", |d| d.visible())
                                    }),
                            ),
                    ),
            );
        }
        if self.tabs.is_empty() {
            list = list.child(
                div()
                    .px(px(8.0))
                    .py(px(4.0))
                    .text_size(st.px(|m| m.ui_text))
                    .text_color(st.c(|c| c.faint))
                    .child("No documents open"),
            );
        }
        div()
            .id("vtabs")
            .flex_none()
            .max_h(px(300.0))
            .overflow_y_scroll()
            .border_b_1()
            .border_color(st.c(|c| c.line))
            .mb(px(4.0))
            .child(list)
            .into_any_element()
    }

    /// Tabs in the sidebar: a transparent strip over the top of the page area
    /// to drag the window, with the window buttons (and, when the sidebar is
    /// closed, the sidebar and Home buttons).
    /// The pointer moved in focus mode: show it and the corner buttons again,
    /// and look once it could have gone still.
    fn note_pointer(&mut self, cx: &mut Context<Self>) {
        let was_resting = self.pointer_moved.elapsed() >= FOCUS_POINTER_IDLE;
        self.pointer_moved = std::time::Instant::now();
        if was_resting {
            cx.notify();
        }
        if !self.pointer_timer {
            self.pointer_timer = true;
            self.look_for_rest(FOCUS_POINTER_IDLE, cx);
        }
    }

    /// After `after`, hide the pointer if it hasn't moved since; if it has,
    /// wait out the rest of the time from its last move.
    fn look_for_rest(&mut self, after: Duration, cx: &mut Context<Self>) {
        let timer = cx.background_executor().timer(after);
        cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |ws, cx| {
                let still = ws.pointer_moved.elapsed();
                if still >= FOCUS_POINTER_IDLE {
                    ws.pointer_timer = false;
                    if Style::get(cx).minimal {
                        cx.notify();
                    }
                } else {
                    ws.look_for_rest(FOCUS_POINTER_IDLE - still, cx);
                }
            });
        })
        .detach();
    }

    /// Focus mode's way back, in the bottom-right corner: the sidebar
    /// (contents and bookmarks) and Exit focus mode. Faint until pointed at,
    /// so it doesn't pull the eye while reading.
    /// `resting`: the pointer is still, so the corner fades out of the way.
    fn focus_corner(&self, st: &Style, resting: bool, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("focus-corner")
            .absolute()
            .bottom(px(12.0))
            .right(px(12.0))
            .flex()
            .items_center()
            .gap(px(2.0))
            .p(px(3.0))
            .rounded(px(10.0))
            .bg(st.c(|c| c.raised))
            .shadow(st.float())
            .opacity(if resting { 0.0 } else { 0.55 })
            .hover(|d| d.opacity(1.0))
            .child(
                icon_button("focus-sidebar", "sidebar", self.focus_sidebar, st)
                    .tip("Contents and bookmarks  Ctrl+B")
                    .on_hover(cx.listener(|ws, on: &bool, _, cx| {
                        ws.peek_hover(side_peek::Spot::Button, *on, cx)
                    }))
                    .on_click(cx.listener(|ws, _, _, cx| ws.toggle_sidebar(cx))),
            )
            .child(
                icon_button("focus-exit", "focus", false, st)
                    .tip("Exit focus mode  F11")
                    .on_click(cx.listener(|ws, _, window, cx| ws.toggle_minimal(window, cx))),
            )
            .into_any_element()
    }

    fn top_strip(&mut self, st: &Style, cx: &mut Context<Self>) -> AnyElement {
        let bare = !self.sidebar && !Style::get(cx).minimal;
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(crate::reader::TOP_INSET))
            .flex()
            .items_center()
            .gap(px(4.0))
            .when(bare, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .h_full()
                        .pl(lead(6.0))
                        .pr(px(6.0))
                        .rounded_br(px(10.0))
                        .bg(st.c(|c| c.bg))
                        .shadow(st.elev())
                        .child(
                            icon_button("strip-sidebar", "sidebar", false, st)
                                .tip("Sidebar  Ctrl+B")
                                .on_hover(cx.listener(|ws, on: &bool, _, cx| {
                                    ws.peek_hover(side_peek::Spot::Button, *on, cx)
                                }))
                                .on_click(cx.listener(|ws, _, _, cx| ws.toggle_sidebar(cx))),
                        )
                        .child(
                            icon_button("strip-home", "home", self.active.is_none(), st)
                                .tip("Home  Ctrl+Shift+H")
                                .on_click(
                                    cx.listener(|ws, _, window, cx| ws.show_home(window, cx)),
                                ),
                        ),
                )
            })
            .child(drag_area(div().id("strip-drag").flex_1().h_full()))
            // On a solid corner tab, so they read over any page. A Mac has
            // nothing here outside focus mode: its window buttons are top left.
            .when(self.own_buttons || Style::get(cx).minimal, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .h_full()
                        .when(Style::get(cx).minimal, |d| {
                            d.pl(px(6.0)).child(
                                div()
                                    .id("exit-minimal")
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .h(px(26.0))
                                    .px(px(10.0))
                                    .rounded(px(7.0))
                                    .text_size(px(12.0))
                                    .text_color(st.c(|c| c.muted))
                                    .hover(|d| d.bg(st.hover_bg()).text_color(st.c(|c| c.text)))
                                    .tip("Show everything again  F11")
                                    .on_click(cx.listener(|ws, _, window, cx| {
                                        ws.toggle_minimal(window, cx)
                                    }))
                                    .child(
                                        svg()
                                            .path(icon("focus"))
                                            .size(px(14.0))
                                            .text_color(st.c(|c| c.muted)),
                                    )
                                    .child("Exit focus mode"),
                            )
                        })
                        .rounded_bl(px(10.0))
                        .overflow_hidden()
                        .bg(st.c(|c| c.bg))
                        .shadow(st.elev())
                        .when(self.own_buttons, |d| d.children(window_buttons(st))),
                )
            })
            .into_any_element()
    }

    fn home(&mut self, st: &Style, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        // Home's two buttons, alike: an icon and a word each; just the icon
        // when Home is narrow (a small window, or a large interface size).
        let narrow = self.home.width > 0.0 && self.home.width < 640.0;
        let button = |id: &'static str, name: &str, label: &'static str| {
            crate::kbd::stop_solid(div().id(id), st)
                .flex()
                .items_center()
                .justify_center()
                .gap(px(8.0))
                .h(st.px(|m| m.control_height))
                .when(narrow, |d| d.w(st.px(|m| m.control_height)).tip(label))
                .when(!narrow, |d| d.px(px(14.0)))
                .rounded(st.px(|m| m.control_radius))
                .bg(st.c(|c| c.raised))
                .shadow(st.elev())
                .text_size(st.px(|m| m.ui_text))
                .text_color(st.c(|c| c.text))
                .hover(|d| d.bg(st.raised_hover()))
                .child(
                    svg()
                        .path(icon(name))
                        .size(px(15.0))
                        .text_color(st.c(|c| c.muted)),
                )
                .when(!narrow, |d| d.child(label))
        };
        let open_button = button("open", "folder-open", "Open file…")
            .on_click(cx.listener(|ws, _, window, cx| ws.open_dialog(window, cx)));
        let settings_button = button("home-settings", "settings", "Settings")
            .tip("Settings  Ctrl+,")
            .on_click(cx.listener(|ws, _, window, cx| ws.open_settings(window, cx)));

        if self.recent.is_empty() && self.shelves.library_size == 0 {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(10.0))
                .bg(st.c(|c| c.bg))
                .child(
                    svg()
                        .path(icon("book"))
                        .size(px(64.0))
                        .text_color(st.c(|c| c.ring)),
                )
                .child(
                    div()
                        .text_size(px(22.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(st.c(|c| c.text))
                        .child("No books yet"),
                )
                .child(
                    div()
                        .text_size(st.px(|m| m.ui_text))
                        .text_color(st.c(|c| c.muted))
                        .child("Drop a PDF here, or press Ctrl+O. Kitab remembers where you stop."),
                )
                .child(div().mt(px(14.0)).child(self.welcome_card(st, cx)))
                .child(
                    div()
                        .mt(px(14.0))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(open_button)
                        .child(settings_button),
                )
                .into_any_element();
        }

        // Pinned: the title, search and buttons, and the shelf chips; the
        // cards scroll beneath them (a virtual list, home_ui.rs).
        let header = div()
            .flex_none()
            .bg(st.c(|c| c.bg))
            // Room under the chips, and a hairline once cards pass beneath,
            // so the pinned part ends cleanly instead of cutting them off.
            .pb(px(14.0))
            .border_b_1()
            .border_color(if self.home.scrolled() {
                st.c(|c| c.line)
            } else {
                st.c(|c| c.bg)
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .px(px(40.0))
                    .pt(px(32.0))
                    .child(
                        div()
                            .flex_none()
                            .pr(px(16.0))
                            .flex()
                            .items_baseline()
                            .gap(px(14.0))
                            .child(
                                div()
                                    .text_size(px(22.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(st.c(|c| c.text))
                                    .child("Home"),
                            )
                            .when(self.shelves.scanning, |d| {
                                d.child(
                                    div()
                                        .text_size(px(12.5))
                                        .text_color(st.c(|c| c.muted))
                                        .child("Looking in your folders…"),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .justify_end()
                            .items_center()
                            .gap(px(8.0))
                            .child(self.search_field(st))
                            .child(settings_button.flex_none())
                            .child(open_button.flex_none()),
                    ),
            )
            .child(self.shelf_chips(st, cx));
        let body = if !self.lib.query.trim().is_empty() {
            div()
                .id("home-search")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(self.search_results(st, cx))
                .into_any_element()
        } else {
            self.home_list(st, window, cx)
        };
        div()
            .id("home")
            .size_full()
            .flex()
            .flex_col()
            .bg(st.c(|c| c.bg))
            .child(header)
            .child(body)
            .into_any_element()
    }

    fn continue_card(
        &mut self,
        i: usize,
        item: RecentItem,
        st: &Style,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let item = st.as_shown(item);
        let path = item.path.clone();
        let menu_path = item.path.clone();
        div()
            .id(("continue", i))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |ws, e: &MouseDownEvent, window, cx| {
                    ws.card_menu_flags(menu_path.clone(), e.position, window, cx)
                }),
            )
            .flex()
            .gap(px(14.0))
            .w(px(320.0))
            .p(px(12.0))
            .rounded(px(12.0))
            .bg(st.c(|c| c.raised))
            .shadow(st.elev())
            .hover(|d| d.bg(st.raised_hover()))
            .on_click(cx.listener(move |ws, _, window, cx| ws.open_tab(path.clone(), window, cx)))
            .child(self.book_cover(usize::MAX - i, &item, 56.0, st, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(st.c(|c| c.text))
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(item.title.clone()),
                    )
                    .children(item.author.clone().map(|a| {
                        div()
                            .text_size(px(12.0))
                            .text_color(st.c(|c| c.muted))
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(a)
                    }))
                    .child(div().flex_1())
                    .child(progress_bar(item.progress, st))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(st.c(|c| c.faint))
                            .child(format!("{} % read", (item.progress * 100.0).round() as u32)),
                    ),
            )
            .into_any_element()
    }

    /// The guide on a new Home: a short PDF about Kitab, to try it on.
    fn welcome_card(&self, st: &Style, cx: &mut Context<Self>) -> AnyElement {
        crate::kbd::stop_solid(div().id("welcome-card"), st)
            .w(px(420.0))
            .flex()
            .items_center()
            .gap(px(16.0))
            .p(px(12.0))
            .rounded(px(14.0))
            .bg(st.c(|c| c.raised))
            .shadow(st.elev())
            .cursor_pointer()
            .hover(|d| d.bg(st.raised_hover()))
            .on_click(cx.listener(|ws, _, window, cx| ws.open_welcome(window, cx)))
            .child(div().flex_none().child(cover("Welcome to Kitab", 64.0, st)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(st.c(|c| c.text))
                            .child("Welcome to Kitab"),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(st.c(|c| c.muted))
                            .child("A four-page guide to try Kitab on: finding your way, marking up, themes and focus mode."),
                    )
                    .child(
                        div()
                            .pt(px(2.0))
                            .text_size(px(12.0))
                            .text_color(st.c(|c| c.accent))
                            .child("Open the guide"),
                    ),
            )
            .into_any_element()
    }

    pub(crate) fn open_welcome_later(&mut self, cx: &mut Context<Self>) {
        self.welcome_pending = true;
        cx.notify();
    }

    /// Write the guide into Kitab's folder (again if this version's differs)
    /// and open it.
    pub(crate) fn open_welcome(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        const GUIDE: &[u8] = include_bytes!("../../../assets/sample/welcome.pdf");
        let Some(dir) = kitab_os::data_dir() else {
            self.toast(
                "Kitab has no folder of its own to keep the guide in.",
                true,
                None,
                cx,
            );
            return;
        };
        let path = dir.join("Welcome to Kitab.pdf");
        let current = std::fs::metadata(&path).is_ok_and(|m| m.len() == GUIDE.len() as u64);
        if !current
            && let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, GUIDE))
        {
            self.toast(format!("Couldn't write the guide: {e}"), true, None, cx);
            return;
        }
        self.open_tab(path, window, cx);
    }

    fn recent_card(
        &mut self,
        i: usize,
        item: RecentItem,
        st: &Style,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let item = st.as_shown(item);
        let path = item.path.clone();
        let menu_path = item.path.clone();
        let missing = item.missing;
        let picked = self.is_picked(&item.path);
        crate::kbd::stop(div().id(("recent", i)), st)
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |ws, e: &MouseDownEvent, window, cx| {
                    ws.card_menu_flags(menu_path.clone(), e.position, window, cx)
                }),
            )
            .flex()
            .flex_col()
            .gap(px(8.0))
            .w(px(st.cover_size.width()))
            .when(missing, |d| d.opacity(0.5))
            .on_click(cx.listener(move |ws, e: &gpui::ClickEvent, window, cx| {
                if !ws.pick_click(&path, e, cx) && !missing {
                    ws.open_tab(path.clone(), window, cx)
                }
            }))
            .on_hover(cx.listener(move |ws, over: &bool, _, cx| ws.card_hover(i, *over, cx)))
            .child(
                div()
                    .relative()
                    .child(self.book_cover(i, &item, st.cover_size.width(), st, cx))
                    // Picked (GitHub #84): ringed, with a tick.
                    .when(picked, |d| {
                        d.child(
                            div()
                                .absolute()
                                .inset_0()
                                .rounded(px(8.0))
                                .border_2()
                                .border_color(st.c(|c| c.accent)),
                        )
                        .child(
                            div()
                                .absolute()
                                .bottom(px(8.0))
                                .left(px(8.0))
                                .size(px(22.0))
                                .rounded_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .bg(st.c(|c| c.accent))
                                .child(
                                    svg()
                                        .path(icon("check"))
                                        .size(px(13.0))
                                        .text_color(st.c(|c| c.bg)),
                                ),
                        )
                    })
                    // A favourite wears a ribbon over the cover's top edge.
                    .when(item.favourite, |d| {
                        d.child(
                            svg()
                                .absolute()
                                .top(px(-1.0))
                                .left(px(16.0))
                                .w(px(16.0))
                                .h(px(22.0))
                                .path(icon("ribbon"))
                                .text_color(RIBBON),
                        )
                    })
                    .child(
                        div()
                            .absolute()
                            .top(px(8.0))
                            .right(px(8.0))
                            .px(px(6.0))
                            .py(px(1.0))
                            .rounded(px(5.0))
                            .bg(st.ca(|c| c.bg, 0.85))
                            .text_size(px(10.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(st.c(|c| c.muted))
                            .child(format!("{:?}", item.format).to_uppercase()),
                    ),
            )
            // Every card the same height: the title always takes two lines
            // (longer ones end in …, the whole title in the tooltip) and the
            // author line is kept even when there is none.
            .child(
                div()
                    .id(("recent-title", i))
                    .h(px(36.0))
                    .text_size(px(13.0))
                    .line_height(px(18.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(st.c(|c| c.text))
                    .overflow_hidden()
                    .line_clamp(2)
                    .text_ellipsis()
                    .tip(item.title.clone())
                    .child(item.title.clone()),
            )
            .child(
                div()
                    .h(px(16.0))
                    .text_size(px(12.0))
                    .line_height(px(16.0))
                    .text_color(st.c(|c| c.muted))
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    // A missing file says so in the author's place, so the
                    // card keeps its height without a gap under the title.
                    .child(if missing {
                        "File not found".into()
                    } else {
                        item.author.clone().unwrap_or_default()
                    }),
            )
            .child(if missing {
                div().h(px(4.0)).w_full().into_any_element()
            } else {
                home_progress_bar(item.progress, st)
            })
            .into_any_element()
    }
}

impl Workspace {
    /// Home's list layout: one book per row, with a small cover, the title
    /// and author, the format and how far you've read.
    pub(super) fn recent_row(
        &mut self,
        i: usize,
        item: RecentItem,
        st: &Style,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let item = st.as_shown(item);
        let path = item.path.clone();
        let menu_path = item.path.clone();
        let missing = item.missing;
        let percent = (item.progress * 100.0).round() as u32;
        let picked = self.is_picked(&item.path);
        crate::kbd::stop(div().id(("recent-row", i)), st)
            .flex()
            .items_center()
            .gap(px(14.0))
            .px(px(10.0))
            .py(px(8.0))
            .rounded(px(10.0))
            .cursor_pointer()
            .hover(|d| d.bg(st.hover_bg()))
            .when(picked, |d| {
                d.bg(st.c(|c| c.raised))
                    .border_1()
                    .border_color(st.c(|c| c.accent))
            })
            .when(missing, |d| d.opacity(0.5))
            .on_click(cx.listener(move |ws, e: &gpui::ClickEvent, window, cx| {
                if !ws.pick_click(&path, e, cx) && !missing {
                    ws.open_tab(path.clone(), window, cx)
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |ws, e: &MouseDownEvent, window, cx| {
                    ws.card_menu_flags(menu_path.clone(), e.position, window, cx)
                }),
            )
            .child(
                div()
                    .flex_none()
                    .child(self.book_cover(usize::MAX - i, &item, 40.0, st, cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .when(item.favourite, |d| {
                                d.child(
                                    svg()
                                        .flex_none()
                                        .w(px(10.0))
                                        .h(px(14.0))
                                        .path(icon("ribbon"))
                                        .text_color(RIBBON),
                                )
                            })
                            .child(
                                div()
                                    .min_w_0()
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(st.c(|c| c.text))
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(item.title.clone()),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(st.c(|c| c.muted))
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(item.author.clone().unwrap_or_default()),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .px(px(6.0))
                    .py(px(1.0))
                    .rounded(px(5.0))
                    .bg(st.c(|c| c.raised))
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(st.c(|c| c.muted))
                    .child(format!("{:?}", item.format).to_uppercase()),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(150.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(if missing {
                        div()
                            .text_size(px(11.5))
                            .text_color(st.c(|c| c.faint))
                            .child("File not found")
                            .into_any_element()
                    } else {
                        div()
                            .flex_1()
                            .child(home_progress_bar(item.progress, st))
                            .into_any_element()
                    })
                    .when(!missing && st.home_progress, |d| {
                        d.child(
                            div()
                                .w(px(36.0))
                                .text_size(px(11.5))
                                .text_color(st.c(|c| c.faint))
                                .child(format!("{percent} %")),
                        )
                    }),
            )
            .into_any_element()
    }
}

/// Keep the window's place in settings.json. `now` writes before returning
/// (the window is closing and the app may exit next); otherwise the file is
/// written off the UI thread. Nothing is written when nothing changed.
fn save_window_place(place: crate::settings::WindowPlace, now: bool, cx: &mut App) {
    // A minimised window parked off screen (-32000 on Windows) isn't a place.
    if place.x < -10_000.0 || place.y < -10_000.0 || place.w < 100.0 || place.h < 100.0 {
        return;
    }
    if Style::get(cx).window == Some(place) {
        return;
    }
    cx.global_mut::<Style>().window = Some(place);
    let json = Style::get(cx).settings().to_json();
    if cx.has_global::<SettingsSink>() {
        let sink = cx.global::<SettingsSink>().0.clone();
        if now {
            sink(json);
        } else {
            cx.background_spawn(async move { sink(json) }).detach();
        }
    }
}

/// The favourite ribbon's red, the same on every theme and cover.
const RIBBON: gpui::Hsla = gpui::Hsla {
    h: 355.0 / 360.0,
    s: 0.72,
    l: 0.52,
    a: 1.0,
};

fn section_title(text: &str, st: &Style) -> AnyElement {
    div()
        .px(px(40.0))
        .pt(px(28.0))
        .text_size(px(13.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(st.c(|c| c.muted))
        .child(text.to_string())
        .into_any_element()
}

/// The bar under a book on Home's covers and list rows, or the same
/// space left empty when Settings › Home › Reading progress is off (so the
/// cards and rows keep their height and line up as before).
fn home_progress_bar(progress: f32, st: &Style) -> AnyElement {
    if st.home_progress {
        progress_bar(progress, st)
    } else {
        div().h(px(4.0)).w_full().into_any_element()
    }
}

fn progress_bar(progress: f32, st: &Style) -> AnyElement {
    div()
        .h(px(4.0))
        .w_full()
        .rounded_full()
        .bg(st.c(|c| c.hover))
        .child(
            div()
                .h_full()
                .w(gpui::relative(progress.clamp(0.0, 1.0)))
                .rounded_full()
                .bg(st.c(|c| c.accent)),
        )
        .into_any_element()
}

/// A generated cover (DESIGN.md § Covers): a muted hue from the title's hash, the
/// title's initial, and a spine shadow. Real covers arrive with the library.
fn cover(title: &str, width: f32, st: &Style) -> AnyElement {
    let hash = title.bytes().fold(2166136261u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(16777619)
    });
    let hue = (hash % 360) as f32 / 360.0;
    let dark = st.theme.appearance != kitab_theme::Appearance::Light;
    let fill = gpui::Hsla {
        h: hue,
        s: 0.28,
        l: if dark { 0.30 } else { 0.72 },
        a: 1.0,
    };
    let ink = gpui::Hsla {
        h: hue,
        s: 0.35,
        l: if dark { 0.82 } else { 0.25 },
        a: 1.0,
    };
    let spine = gpui::Hsla {
        h: hue,
        s: 0.3,
        l: if dark { 0.22 } else { 0.6 },
        a: 1.0,
    };
    let initial = title
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default();
    div()
        .w(px(width))
        .h(px(width * 1.5))
        .flex_none()
        .flex()
        .rounded(px(4.0))
        .overflow_hidden()
        .bg(fill)
        .shadow(st.elev())
        .child(div().w(px((width * 0.035).max(3.0))).h_full().bg(spine))
        .child(
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(width * 0.42))
                .font_family("Georgia")
                .text_color(ink)
                .child(initial),
        )
        .into_any_element()
}

/// What the contents list shows: when any of it changes, the list is built
/// again; otherwise last frame's is reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TocKey {
    reader: gpui::EntityId,
    /// The outline's titles, pages and shape (loaded later, reloaded, a
    /// Markdown heading edited).
    outline: u64,
    /// The ringed entry (not the page: that changes far more often).
    active: Option<usize>,
    markdown: bool,
    folds: u64,
    serial: u64,
    style: u64,
    /// The sidebar search's text.
    query: u64,
}

/// The contents list's current entry: the furthest on whose heading has
/// reached `at` (a page, and how far down it the top of the view is; none
/// while the page's top is in view). Entries with no spot on their page
/// count as its top. Of entries at the same spot, and of a page's entries
/// while its top is in view, the first: a page that starts three chapters
/// is in the first of them until you scroll past it (#73).
fn toc_active(entries: &[Option<(u32, Option<f32>)>], at: (u32, Option<f32>)) -> Option<usize> {
    let (page, down) = at;
    let spot = |e: (u32, Option<f32>)| (e.0, e.1.unwrap_or(0.0));
    // Top of the page in view: as far as its first entry.
    let down = down.unwrap_or_else(|| {
        entries
            .iter()
            .flatten()
            .filter(|e| e.0 == page)
            .map(|&e| spot(e).1)
            .fold(f32::INFINITY, f32::min)
            .max(0.0)
    });
    let mut best: Option<(usize, (u32, f32))> = None;
    for (ix, e) in entries.iter().enumerate() {
        let Some(e) = *e else { continue };
        let (p, y) = spot(e);
        if p > page || (p == page && y > down) {
            continue;
        }
        if best.is_none_or(|(_, b)| (p, y) > b) {
            best = Some((ix, (p, y)));
        }
    }
    best.map(|(ix, _)| ix)
}

/// An outline entry without the entries under it, for a row of the list
/// (`..it.clone()` would copy the whole subtree only to drop it).
pub(super) fn shallow(it: &OutlineItem) -> OutlineItem {
    OutlineItem {
        title: it.title.clone(),
        page: it.page,
        y: it.y,
        uri: it.uri.clone(),
        open: it.open,
        children: Vec::new(),
    }
}

/// A fingerprint of an outline: titles, pages and nesting.
fn outline_hash(items: &[OutlineItem]) -> u64 {
    use std::hash::{Hash, Hasher};
    fn walk(items: &[OutlineItem], h: &mut std::collections::hash_map::DefaultHasher) {
        items.len().hash(h);
        for i in items {
            i.title.hash(h);
            i.page.hash(h);
            walk(&i.children, h);
        }
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    walk(items, &mut h);
    h.finish()
}

/// The sidebar's contents list as its own view (see `Workspace::toc_view`).
pub(crate) struct TocView {
    ws: gpui::WeakEntity<Workspace>,
}

impl Render for TocView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ws
            .update(cx, |ws, cx| ws.toc_list(cx))
            .unwrap_or_else(|_| div().into_any_element())
    }
}

/// Debug builds: `KITAB_DEBUG_PANIC=n` panics the first `n` frames, to try
/// the frame guard and crash recovery by hand. Not in release builds.
#[cfg(debug_assertions)]
fn debug_panic() {
    use std::sync::atomic::{AtomicI64, Ordering};
    static LEFT: AtomicI64 = AtomicI64::new(-1);
    if LEFT.load(Ordering::Relaxed) < 0 {
        let n = std::env::var("KITAB_DEBUG_PANIC")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        LEFT.store(n, Ordering::Relaxed);
    }
    if LEFT.load(Ordering::Relaxed) > 0 {
        LEFT.fetch_sub(1, Ordering::Relaxed);
        panic!("KITAB_DEBUG_PANIC: a test panic in the window's frame");
    }
}

/// Frames in a row that may panic before the window gives up and asks to
/// restart (a panic can leave GPUI without an entity it lent out).
const PANICS_BEFORE_RESTART: u32 = 3;

impl Render for Workspace {
    /// The frame guard: a panic while drawing doesn't take Kitab down. The
    /// panic hook has written the unsaved work by then (`recovery`); the
    /// window says so and carries on, and after a few panics in a row it
    /// offers a restart instead of crashing.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.crashed {
            return self.crashed_view(cx);
        }
        let frame = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.render_frame(window, cx).into_any_element()
        }));
        match frame {
            Ok(el) => {
                self.panics_in_row = 0;
                el
            }
            Err(_) => {
                self.panics_in_row += 1;
                if self.panics_in_row >= PANICS_BEFORE_RESTART {
                    self.crashed = true;
                    return self.crashed_view(cx);
                }
                self.toast(
                    "Something went wrong drawing the window. Your unsaved changes are kept.",
                    true,
                    None,
                    cx,
                );
                cx.notify();
                div()
                    .size_full()
                    .bg(Style::get(cx).c(|c| c.bg))
                    .into_any_element()
            }
        }
    }
}

impl Workspace {
    /// After too many panics: only a way to restart. The unsaved work is on
    /// disk and offered back when Kitab opens again.
    fn crashed_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let st = Style::get(cx).clone();
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(14.0))
            .bg(st.c(|c| c.bg))
            .text_color(st.c(|c| c.text))
            .child(
                div()
                    .text_size(px(18.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Kitab ran into a problem"),
            )
            .child(
                div()
                    .max_w(px(460.0))
                    .text_center()
                    .text_size(st.px(|m| m.ui_text))
                    .text_color(st.c(|c| c.muted))
                    .child("It has to start again. Changes you hadn't saved are kept, and Kitab offers them back when it opens."),
            )
            .child(
                div()
                    .id("crash-restart")
                    .px(px(16.0))
                    .h(st.px(|m| m.control_height))
                    .flex()
                    .items_center()
                    .rounded(st.px(|m| m.control_radius))
                    .bg(st.c(|c| c.accent))
                    .text_color(st.c(|c| c.bg))
                    .cursor_pointer()
                    .child("Restart Kitab")
                    .on_click(|_, _, cx| {
                        if let Err(e) = kitab_os::relaunch() {
                            log::warn!("could not start Kitab again: {e}");
                        }
                        cx.quit();
                    }),
            )
            .into_any_element()
    }

    fn render_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(debug_assertions)]
        debug_panic();
        self.own_buttons = own_window_buttons(window);
        let st = Style::get(cx).clone();
        kitab_os::trace::mark("frame");
        if let Some(last) = &self.ui_trace {
            let now = std::time::Instant::now();
            eprintln!(
                "ui gap us={}",
                now.duration_since(last.replace(now)).as_micros()
            );
        }
        // Home has nothing to wait for; and no tab keeps the splash up for
        // more than a few seconds.
        if (self.active.is_none() && !self.restoring)
            || self.born.elapsed() > Duration::from_millis(2900)
        {
            crate::fire_first_paint(window, cx);
        }
        // The width the reader gave the sidebar (or is dragging it to); in a
        // narrow window it gives way, to half the width, at least 180 px.
        let win_w = f32::from(window.viewport_size().width);
        let want = self.side_drag.map_or(st.sidebar_width, |d| d.width);
        self.sidebar_w = want.min(sidebar_size::cap(win_w));
        // Presenting: the page alone, full screen.
        if let Some(reader) = self
            .active_reader()
            .filter(|r| {
                let r = r.read(cx);
                r.presenting() || r.present_pending()
            })
            .cloned()
        {
            // Messages still show: the next book's offer comes while presenting.
            let toast = self.toast_view(&st, cx);
            return div()
                .id("workspace")
                .key_context(WORKSPACE)
                .size_full()
                .relative()
                .bg(gpui::black())
                .on_action(cx.listener(|ws, _: &MoveToTrash, window, cx| ws.trash_key(window, cx)))
                .on_action(
                    cx.listener(|ws, _: &MoveToTrashAsk, window, cx| ws.trash_asked(window, cx)),
                )
                .on_action(cx.listener(|ws, _: &Present, window, cx| ws.toggle_present(window, cx)))
                .on_action(cx.listener(|ws, _: &Print, window, cx| ws.open_print(window, cx)))
                .on_action(
                    cx.listener(|ws, _: &PdfPassword, window, cx| ws.open_password(window, cx)),
                )
                .on_action(cx.listener(|ws, _: &SignPdf, window, cx| ws.open_sign(window, cx)))
                .on_action(
                    cx.listener(|ws, _: &PageTools, window, cx| ws.open_page_tools(window, cx)),
                )
                .child(reader)
                .children(toast)
                .into_any_element();
        }
        let side_tabs = st.tabs == TabsAt::Sidebar;
        let title_bar = (!side_tabs && st.shows_tabs()).then(|| self.title_bar(&st, window, cx));
        // Under the title bar, and away with it in focus mode.
        let menu_bar = title_bar.as_ref().and_then(|_| self.menu_bar(&st, cx));
        // A data or text file in its editor has no contents or pages to
        // list: no sidebar (unless the tabs live in it).
        let code_tab = self.active_reader().is_some_and(|r| r.read(cx).is_code());
        let show_sidebar = !(code_tab && !side_tabs)
            && ((self.sidebar && st.shows_sidebar()) || (st.minimal && self.focus_sidebar));
        let body = match self.active_reader().cloned() {
            Some(reader) => {
                // Split view: the other document beside this one; a click there
                // makes it the active pane.
                let side_pane = self.tools.split.clone().map(|side| {
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .border_l_1()
                        .border_color(st.c(|c| c.line))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|ws, _, window, cx| ws.focus_split(window, cx)),
                        )
                        .child(side)
                });
                let side = if show_sidebar {
                    let inner = self.sidebar_view(Some(&reader), &st, cx);
                    Some(self.sidebar_slide(inner, &st))
                } else {
                    None
                };
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .children(side)
                    .child(div().flex_1().min_w_0().h_full().child(reader))
                    .children(side_pane)
                    .into_any_element()
            }
            None => {
                let side_w = if side_tabs && show_sidebar {
                    self.sidebar_w
                } else {
                    0.0
                };
                self.home.width = win_w - side_w;
                let home = self.home(&st, window, cx);
                // Tabs in the sidebar: the open documents stay listed on Home.
                let side = (side_tabs && show_sidebar).then(|| {
                    let inner = self.sidebar_view(None, &st, cx);
                    self.sidebar_slide(inner, &st)
                });
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .children(side)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            // Under the floating strip, also in focus mode:
                            // the strip's window buttons and drag area would
                            // cover the top of Home's Settings and Open file.
                            .pt(px(if side_tabs || st.minimal {
                                crate::reader::TOP_INSET
                            } else {
                                0.0
                            }))
                            .child(home),
                    )
                    .into_any_element()
            }
        };
        let body = self.with_side_peek(body, show_sidebar, code_tab, &st, cx);
        let floating_strip = side_tabs && !st.minimal;
        let body = if floating_strip || st.minimal {
            // The drag strip and window buttons float over the page area. In
            // minimal mode they show only while the pointer is at the top edge.
            let peeking = !st.minimal || self.peek;
            let strip = self.top_strip(&st, cx);
            // Focus mode with the pointer resting: no pointer over the page
            // and no corner buttons, only the page. Moving it brings both back.
            let resting = st.minimal
                && !self.peek
                && !self.focus_sidebar
                && self.pointer_moved.elapsed() >= FOCUS_POINTER_IDLE;
            // Hidden for good when asked (GitHub #66), unless the sidebar is
            // open from it: then it's still the way to close the sidebar.
            let corner = (st.minimal && (!st.minimal_hides.corner || self.focus_sidebar))
                .then(|| self.focus_corner(&st, resting, cx));
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .relative()
                .when(st.minimal, |d| {
                    d.on_mouse_move(
                        cx.listener(|ws, _: &gpui::MouseMoveEvent, _, cx| ws.note_pointer(cx)),
                    )
                })
                .child(body)
                .children(corner)
                // Over everything, the hidden pointer; it takes no clicks
                // or hovers from what's under it.
                .when(resting, |d| {
                    d.child(
                        div()
                            .id("resting-pointer")
                            .absolute()
                            .inset_0()
                            .cursor(gpui::CursorStyle::None),
                    )
                })
                .when(peeking, |d| {
                    d.child(
                        div()
                            .id("top-strip")
                            .absolute()
                            .top_0()
                            .right_0()
                            .left(px(if show_sidebar && side_tabs {
                                self.sidebar_w
                            } else {
                                0.0
                            }))
                            .h(px(crate::reader::TOP_INSET))
                            .on_hover(cx.listener(|ws, over: &bool, _, cx| {
                                if !over && ws.peek {
                                    ws.peek = false;
                                    cx.notify();
                                }
                            }))
                            .child(strip),
                    )
                })
                // Minimal mode: a thin edge at the top brings the strip back.
                .when(st.minimal && !self.peek, |d| {
                    d.child(
                        div()
                            .id("peek-edge")
                            .absolute()
                            .top_0()
                            .left_0()
                            .right_0()
                            .h(px(6.0))
                            .on_hover(cx.listener(|ws, over: &bool, _, cx| {
                                if *over {
                                    ws.peek = true;
                                    cx.notify();
                                }
                            })),
                    )
                })
                .into_any_element()
        } else {
            body
        };
        if self.tools.split.is_some() && self.tools.split.as_ref() == self.active_reader() {
            self.tools.split = None;
        }
        self.home.free_dropped(window);
        if std::mem::take(&mut self.welcome_pending) {
            let ws = cx.entity();
            window.defer(cx, move |window, cx| {
                ws.update(cx, |ws, cx| {
                    ws.close_settings(window, cx);
                    ws.open_welcome(window, cx);
                });
            });
        }
        let overlays = self.overlays(&st, window, cx);
        self.booted = true;
        if std::mem::take(&mut self.focus_check) {
            // The click may have focused a button that is no tab stop any
            // more; then the keys go back to the page.
            let ws = cx.weak_entity();
            window.on_next_frame(move |window, cx| {
                let _ = ws.update(cx, |ws, cx| {
                    if !ws.focus.contains_focused(window, cx) {
                        ws.refocus(window, cx);
                    }
                });
            });
        }
        div()
            .id("workspace")
            .key_context(WORKSPACE)
            .track_focus(&self.focus)
            // Any input means someone is reading (reading time, library_ui.rs).
            .capture_key_down(cx.listener(|ws, _: &gpui::KeyDownEvent, _, _| ws.note_input()))
            .on_action(cx.listener(|ws, _: &FocusNext, window, cx| ws.move_focus(true, window, cx)))
            .on_action(
                cx.listener(|ws, _: &FocusPrev, window, cx| ws.move_focus(false, window, cx)),
            )
            // A click ends keyboard navigation: no ring, no tab stops.
            .capture_any_mouse_down(cx.listener(|ws, _: &MouseDownEvent, _, cx| {
                if crate::kbd::on() {
                    crate::kbd::set(false);
                    ws.focus_check = true;
                    cx.notify();
                }
            }))
            .on_mouse_move(cx.listener(|ws, _: &gpui::MouseMoveEvent, _, _| ws.note_input()))
            // The menu bar: Alt and a letter opens a menu, and the letters
            // show while Alt is held.
            .on_key_down(cx.listener(Self::bar_key))
            .on_key_down(cx.listener(Self::keep_from_os_menu))
            .on_key_down(cx.listener(Self::home_pick_key))
            .on_action(cx.listener(|ws, _: &menu_bar::Quit, window, cx| ws.quit(window, cx)))
            // Esc that nothing on the page wanted: out of Focus mode.
            .on_action(
                cx.listener(|ws, _: &crate::actions::ClearSelection, window, cx| {
                    if ws.side_peek.close() {
                        cx.notify();
                    } else if Style::get(cx).minimal {
                        ws.toggle_minimal(window, cx);
                    }
                }),
            )
            .on_modifiers_changed(cx.listener(|ws, e: &gpui::ModifiersChangedEvent, _, cx| {
                let alt = e.modifiers.alt && !e.modifiers.control;
                if alt != ws.alt_down {
                    ws.alt_down = alt;
                    if Style::get(cx).menu_bar {
                        cx.notify();
                    }
                }
            }))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(st.c(|c| c.bg))
            .text_color(st.c(|c| c.text))
            .font_family("Segoe UI")
            .on_action(cx.listener(|ws, _: &OpenFile, window, cx| ws.open_dialog(window, cx)))
            .on_action(cx.listener(|ws, _: &ImagesToPdf, window, cx| ws.images_to_pdf(window, cx)))
            .on_action(cx.listener(|ws, _: &MoveToTrash, window, cx| ws.trash_key(window, cx)))
            .on_action(cx.listener(|ws, _: &MoveToTrashAsk, window, cx| ws.trash_asked(window, cx)))
            .on_action(cx.listener(|ws, _: &CopyFilePath, _, cx| {
                if let Some(path) = ws.active_reader().map(|r| r.read(cx).path.clone()) {
                    copy_path(&path, cx);
                    ws.toast("Copied the file's path", false, None, cx);
                }
            }))
            .on_action(cx.listener(|ws, _: &DocumentInfo, window, cx| {
                if let Some(r) = ws.active_reader().cloned() {
                    ws.open_doc_info(r, window, cx);
                }
            }))
            .on_action(cx.listener(|ws, _: &ShowInFolder, _, cx| {
                if let Some(r) = ws.active_reader() {
                    reveal_in_folder(r.read(cx).path.clone(), cx);
                }
            }))
            .on_action(cx.listener(|ws, _: &CloseTab, window, cx| {
                if let Some(i) = ws.active {
                    ws.close_tab(i, window, cx)
                }
            }))
            .on_action(cx.listener(|ws, _: &NextTab, window, cx| {
                if !ws.tabs.is_empty() {
                    let next = ws.active.map_or(0, |i| (i + 1) % ws.tabs.len());
                    ws.activate(next, window, cx)
                }
            }))
            .on_action(cx.listener(|ws, _: &PrevTab, window, cx| {
                if !ws.tabs.is_empty() {
                    let n = ws.tabs.len();
                    let prev = ws.active.map_or(n - 1, |i| (i + n - 1) % n);
                    ws.activate(prev, window, cx)
                }
            }))
            .on_action(cx.listener(|ws, _: &SaveCopyWithMarks, window, cx| {
                ws.save_copy_with_marks(window, cx)
            }))
            .on_action(cx.listener(|ws, _: &MoveTabLeft, _, cx| ws.move_active_tab(-1, cx)))
            .on_action(cx.listener(|ws, _: &PinTab, _, cx| ws.toggle_pin_active(cx)))
            .on_action(
                cx.listener(|ws, _: &TogglePrivate, window, cx| ws.toggle_private(window, cx)),
            )
            .on_action(cx.listener(|ws, _: &MoveTabRight, _, cx| ws.move_active_tab(1, cx)))
            .on_action(cx.listener(|ws, _: &ShowHome, window, cx| ws.show_home(window, cx)))
            .on_action(cx.listener(|ws, _: &ToggleSidebar, _, cx| ws.toggle_sidebar(cx)))
            .on_action(cx.listener(|ws, _: &FoldContents, _, cx| ws.fold_contents(false, cx)))
            .on_action(cx.listener(|ws, _: &UnfoldContents, _, cx| ws.fold_contents(true, cx)))
            .on_action(cx.listener(|ws, _: &TogglePageColour, _, cx| ws.toggle_page_colour(cx)))
            .on_action(cx.listener(|ws, _: &ToggleFileInfo, _, cx| {
                // Show or hide the status bar, remembered across launches
                // (settings.json `file_info_chip`).
                ws.change_style(&|st: &mut Style| st.file_info = !st.file_info, cx);
            }))
            .on_action(cx.listener(|ws, _: &CycleMdFace, _, cx| {
                // System, Serif, Mono, then the user's own font if they
                // chose one, and round again.
                ws.change_style(
                    &|st: &mut Style| {
                        if st.md_custom {
                            st.md_custom = false;
                            st.md_face = crate::settings::MdFace::System;
                        } else if st.md_face == crate::settings::MdFace::Mono
                            && !st.md_font.trim().is_empty()
                        {
                            st.md_custom = true;
                        } else {
                            st.md_face = st.md_face.next();
                        }
                    },
                    cx,
                );
            }))
            .on_action(cx.listener(|ws, _: &ToggleDock, _, cx| ws.toggle_dock(cx)))
            .on_action(cx.listener(|ws, _: &OpenSettings, window, cx| ws.open_settings(window, cx)))
            .on_action(
                cx.listener(|ws, _: &ShowShortcuts, window, cx| ws.show_shortcuts(window, cx)),
            )
            .on_action(cx.listener(|ws, _: &ToggleSplit, _, cx| ws.toggle_split(cx)))
            .on_action(cx.listener(|ws, _: &ExtractPages, window, cx| {
                if let Some(r) = ws.active_reader().cloned()
                    && r.read(cx).is_pdf()
                {
                    ws.open_extract(r, window, cx);
                }
            }))
            .on_action(cx.listener(|ws, _: &ExportMarkdown, _, cx| {
                if let Some(r) = ws.active_reader().cloned() {
                    ws.export_document(r, crate::ExportKind::Markdown, cx);
                }
            }))
            .on_action(cx.listener(|ws, _: &SaveAsPdf, _, cx| {
                if let Some(r) = ws.active_reader().cloned() {
                    ws.save_markdown_pdf(r, cx);
                }
            }))
            .on_action(cx.listener(|ws, _: &ExportText, _, cx| {
                if let Some(r) = ws.active_reader().cloned() {
                    ws.export_document(r, crate::ExportKind::Text, cx);
                }
            }))
            .on_action(cx.listener(|ws, _: &ExportImages, window, cx| {
                if let Some(r) = ws.active_reader().cloned()
                    && r.read(cx).is_pdf()
                {
                    ws.open_export_images(r, window, cx);
                }
            }))
            .on_action(cx.listener(|ws, _: &CompressPdf, window, cx| {
                ws.open_page_tools_on_compress(window, cx)
            }))
            .on_action(
                cx.listener(|ws, _: &ReopenClosedTab, window, cx| ws.reopen_closed(window, cx)),
            )
            .on_action(cx.listener(|ws, _: &SelectTab1, window, cx| ws.select_tab(0, window, cx)))
            .on_action(cx.listener(|ws, _: &SelectTab2, window, cx| ws.select_tab(1, window, cx)))
            .on_action(cx.listener(|ws, _: &SelectTab3, window, cx| ws.select_tab(2, window, cx)))
            .on_action(cx.listener(|ws, _: &SelectTab4, window, cx| ws.select_tab(3, window, cx)))
            .on_action(cx.listener(|ws, _: &SelectTab5, window, cx| ws.select_tab(4, window, cx)))
            .on_action(cx.listener(|ws, _: &SelectTab6, window, cx| ws.select_tab(5, window, cx)))
            .on_action(cx.listener(|ws, _: &SelectTab7, window, cx| ws.select_tab(6, window, cx)))
            .on_action(cx.listener(|ws, _: &SelectTab8, window, cx| ws.select_tab(7, window, cx)))
            .on_action(cx.listener(|ws, _: &SelectLastTab, window, cx| {
                let last = ws.tabs.len().saturating_sub(1);
                ws.select_tab(last, window, cx)
            }))
            .on_action(cx.listener(|ws, _: &CycleTheme, _, cx| ws.cycle_theme(cx)))
            .on_action(cx.listener(|ws, _: &OpenKeymap, _, cx| ws.edit_keymap(cx)))
            // Their keys (Ctrl+P and the keymap's) need the window to listen
            // too, not only Presenting: the menus call them directly.
            .on_action(cx.listener(|ws, _: &Print, window, cx| ws.open_print(window, cx)))
            .on_action(cx.listener(|ws, _: &PdfPassword, window, cx| ws.open_password(window, cx)))
            .on_action(cx.listener(|ws, _: &CustomZoom, window, cx| ws.open_zoom(window, cx)))
            .on_action(cx.listener(|ws, _: &SignPdf, window, cx| ws.open_sign(window, cx)))
            .on_action(cx.listener(|ws, _: &PageTools, window, cx| ws.open_page_tools(window, cx)))
            .on_action(cx.listener(|ws, _: &Present, window, cx| ws.toggle_present(window, cx)))
            .on_action(
                cx.listener(|ws, _: &CommandPalette, window, cx| ws.open_palette(window, cx)),
            )
            .on_action(cx.listener(|ws, _: &CheckForUpdates, window, cx| {
                ws.set_settings_section(Section::About, cx);
                ws.open_settings(window, cx);
                ws.check_for_updates(true, cx);
            }))
            .on_action(cx.listener(|_, _: &OpenGuide, _, cx| cx.open_url(kitab_os::update::DOCS)))
            .on_action(cx.listener(|_, _: &OpenRepo, _, cx| cx.open_url(kitab_os::update::REPO)))
            .on_action(
                cx.listener(|_, _: &ReportIssue, _, cx| cx.open_url(kitab_os::update::NEW_ISSUE)),
            )
            .on_action(
                cx.listener(|ws, _: &ToggleMinimal, window, cx| ws.toggle_minimal(window, cx)),
            )
            .on_drop(cx.listener(|ws, paths: &ExternalPaths, window, cx| {
                for p in paths.paths() {
                    ws.open_tab(p.clone(), window, cx);
                }
            }))
            .children(title_bar)
            .children(menu_bar)
            .child(body)
            .children(overlays)
            // Over everything while the sidebar's edge is dragged.
            .children(self.sidebar_drag_cover(&st, cx))
            .into_any_element()
    }
}

/// A menu at least `width` wide, wider when a row needs it: labels in other
/// languages are often longer than the English the widths were set for
/// (German, Hindi, Arabic), and a cut label loses its end. Never wider than
/// the window allows.
fn menu_width_for(items: &[MenuItem], width: f32, window: &mut Window, cx: &App) -> f32 {
    let st = Style::get(cx);
    let font = window.text_style().font();
    let ui = f32::from(st.px(|m| m.ui_text));
    let measure = |text: &str, size: f32| -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let run = gpui::TextRun {
            len: text.len(),
            font: font.clone(),
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let shaped = window.text_system().shape_line(
            SharedString::from(text.to_string()),
            px(size),
            &[run],
            None,
        );
        f32::from(shaped.width)
    };
    let mut need: f32 = 0.0;
    for item in items {
        if let MenuItem::Row {
            label, shortcut, ..
        } = item
        {
            let keys = shortcut
                .map(|k| measure(&crate::shortcuts::for_os(k), 11.0) + 10.0)
                .unwrap_or(0.0);
            // Menu padding 4 + row padding 10, each side; the icon (16) and
            // the gaps (10) around the label.
            need = need.max(measure(label, ui) + keys + 16.0 + 10.0 + 28.0 + 8.0);
        }
    }
    let most = (f32::from(window.viewport_size().width) - 32.0).max(width);
    width.max(need.ceil()).min(most)
}

// ── settings, menus and motion ───────────────────────────────────────────

impl Workspace {
    /// Change the look, redraw, and save settings.json off the UI thread.
    pub(crate) fn change_style(&mut self, f: &dyn Fn(&mut Style), cx: &mut Context<Self>) {
        let scale_before = Style::get(cx).ui_scale;
        let language_before = Style::get(cx).language.clone();
        let voice_before = {
            let r = &Style::get(cx).read_aloud;
            (r.voice.clone(), r.rate, r.pitch)
        };
        f(cx.global_mut::<Style>());
        crate::library::set_private(Style::get(cx).private);
        // A new voice, speed or tone while a document reads: heard at once
        // (the sentence being read starts again with it).
        let voice_now = {
            let r = &Style::get(cx).read_aloud;
            (r.voice.clone(), r.rate, r.pitch)
        };
        if voice_now != voice_before {
            for t in self.tabs.clone() {
                t.update(cx, |r, cx| r.read_aloud_settings_changed(cx));
            }
        }
        if Style::get(cx).language != language_before {
            crate::i18n::set_language(&Style::get(cx).language);
            #[cfg(target_os = "macos")]
            init_native_menu(cx);
        }
        let scale = Style::get(cx).ui_scale;
        if scale != scale_before {
            // A new interface size: the windows take it now. The message is
            // sent once this update is over (the window answers it at once).
            gpui::kitab_set_ui_scale(f32::from(scale) / 100.0);
            let windows: Vec<_> = cx.windows();
            cx.spawn(async move |_, cx| {
                for w in windows {
                    let hwnd = w
                        .update(cx, |_, window, _| crate::hwnd_of(window))
                        .ok()
                        .flatten();
                    if let Some(hwnd) = hwnd {
                        kitab_os::refresh_window_scale(hwnd);
                    }
                }
            })
            .detach();
        }
        let json = Style::get(cx).settings().to_json();
        if cx.has_global::<SettingsSink>() {
            let sink = cx.global::<SettingsSink>().0.clone();
            cx.background_spawn(async move { sink(json) }).detach();
        }
        cx.refresh_windows();
    }

    /// Run `f` after `delay` (exit animations remove their element this way).
    fn after(
        &mut self,
        delay: Duration,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        let timer = cx.background_executor().timer(delay);
        cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |ws, cx| {
                f(ws, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Give keyboard focus back to the page (or Home) after an overlay closes.
    fn refocus(&self, window: &mut Window, cx: &mut Context<Self>) {
        match self.active_reader() {
            Some(r) => window.focus(&r.focus_handle(cx)),
            None => window.focus(&self.focus),
        }
    }

    /// Settings › Reading › Default app: register the file types for this
    /// user (off the UI thread), then open the system's default-apps page.
    pub(crate) fn make_default(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async { kitab_os::assoc::register() })
                .await;
            let _ = this.update(cx, |ws, cx| match result {
                Ok(()) => {
                    let page = kitab_os::assoc::DEFAULTS_PAGE;
                    if !page.is_empty() {
                        cx.open_url(page);
                    }
                    ws.toast(
                        "Kitab is set up for its file types. Pick it in Default apps.",
                        false,
                        None,
                        cx,
                    );
                    ws.load_system_info(Section::FileTypes, cx);
                }
                Err(e) => ws.toast(format!("Couldn't register Kitab: {e}"), true, None, cx),
            });
        })
        .detach();
    }

    /// F5: present the active document full screen, or stop.
    fn toggle_present(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(reader) = self.active_reader().cloned() else {
            return;
        };
        self.menu = None;
        reader.update(cx, |r, cx| {
            if r.presenting() {
                r.stop_presenting(cx)
            } else {
                r.start_presenting(cx)
            }
        });
        window.focus(&reader.focus_handle(cx));
    }

    /// The window follows presentation mode in and out of full screen; a
    /// window that was full screen already stays so.
    fn set_presenting(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        if on && std::mem::take(&mut self.present_carried) {
            // The next book, presented on from the last (GitHub #9): the
            // window was full screen for that one, and leaving goes back to
            // how it was before.
        } else if on {
            self.was_fullscreen = window.is_fullscreen();
            if !self.was_fullscreen {
                window.toggle_fullscreen();
            }
        } else if !self.was_fullscreen && window.is_fullscreen() {
            window.toggle_fullscreen();
        }
        cx.notify();
    }

    /// F11: hide what Settings › Reading › Minimal mode lists, or show it again.
    /// With "Match the system" on, the light or dark theme picked for the
    /// system's current mode.
    pub(crate) fn follow_system_theme(&mut self, window: &Window, cx: &mut Context<Self>) {
        let st = Style::get(cx);
        if !st.system_theme {
            return;
        }
        let dark = matches!(
            window.appearance(),
            gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark
        );
        let want = if dark {
            st.dark_theme.clone()
        } else {
            st.light_theme.clone()
        };
        if st.theme.id == want {
            return;
        }
        if let Some(theme) = crate::themes::find(&want) {
            self.change_style(&move |s: &mut Style| s.set_theme(theme.clone()), cx);
        }
    }

    /// Pin tab `ix`: it joins the end of the pinned group at the front of
    /// the strip, where it stays in view. At most `MAX_PINNED`.
    pub(crate) fn pin_tab(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix >= self.tabs.len() || ix < self.pinned_n || self.pinned_n >= MAX_PINNED {
            return;
        }
        let to = self.pinned_n;
        self.move_tab(ix, to);
        self.pinned_n += 1;
        self.reveal_tab = true;
        self.save_session(cx);
        cx.notify();
    }

    /// Unpin tab `ix`: it goes back to the strip, first after the pinned ones.
    pub(crate) fn unpin_tab(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix >= self.pinned_n {
            return;
        }
        let to = self.pinned_n - 1;
        self.move_tab(ix, to);
        self.pinned_n -= 1;
        self.reveal_tab = true;
        self.save_session(cx);
        cx.notify();
    }

    /// The tab showing, pinned or unpinned (the command palette's Pin tab).
    pub(crate) fn toggle_pin_active(&mut self, cx: &mut Context<Self>) {
        let Some(ix) = self.active else { return };
        if ix < self.pinned_n {
            self.unpin_tab(ix, cx);
        } else if self.pinned_n >= MAX_PINNED {
            self.toast(
                format!("Up to {MAX_PINNED} tabs can be pinned. Unpin one first."),
                false,
                None,
                cx,
            );
        } else {
            self.pin_tab(ix, cx);
        }
    }

    /// Tab `from` moves to place `to`; the tab showing keeps showing.
    fn move_tab(&mut self, from: usize, to: usize) {
        if from == to || from >= self.tabs.len() || to >= self.tabs.len() {
            return;
        }
        let t = self.tabs.remove(from);
        self.tabs.insert(to, t);
        self.active = self.active.map(|a| moved_index(a, from, to));
    }

    /// Ctrl+Shift+PgUp / PgDn: the tab showing moves one place along.
    fn move_active_tab(&mut self, by: i32, cx: &mut Context<Self>) {
        let Some(ix) = self.active else { return };
        let to = ix as i64 + i64::from(by);
        if to < 0 || to as usize >= self.tabs.len() {
            return;
        }
        let to = to as usize;
        // Pinned tabs move among themselves, the others among theirs.
        if (ix < self.pinned_n) != (to < self.pinned_n) {
            return;
        }
        self.tabs.swap(ix, to);
        self.active = Some(to);
        self.reveal_tab = true;
        self.save_session(cx);
        cx.notify();
    }

    pub(crate) fn toggle_minimal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let style = cx.global_mut::<Style>();
        style.minimal = !style.minimal;
        let entering = style.minimal;
        let fill = style.minimal_hides.full_screen;
        // Settings › Reading › Focus mode › Fill the whole screen: over the
        // taskbar too, as F11 does in a browser (GitHub #46).
        if entering {
            if fill && !window.is_fullscreen() {
                window.toggle_fullscreen();
                self.focus_fullscreen = true;
            }
        } else if std::mem::take(&mut self.focus_fullscreen) && window.is_fullscreen() {
            window.toggle_fullscreen();
        }
        self.peek = false;
        self.focus_sidebar = false;
        // Shown when focus mode starts, then hidden once the pointer rests.
        self.note_pointer(cx);
        if entering {
            // The way out isn't on screen any more: say it once.
            self.toast("Focus mode. Press Esc or F11 to leave.", false, None, cx);
        }
        cx.refresh_windows();
    }

    /// Every Contents entry with entries under it folded (`open` false) or
    /// open (GitHub #78), and the Contents shown.
    fn fold_contents(&mut self, open: bool, cx: &mut Context<Self>) {
        let Some(reader) = self.active_reader().cloned() else {
            return;
        };
        let r = reader.read(cx);
        let mut set = HashSet::new();
        toggles_for(r.outline(), 0, &mut Vec::new(), open, &mut set);
        self.toc_toggled.insert(r.path.clone(), set);
        self.toc_folds += 1;
        self.side_pane = SidePane::Contents;
        if !self.sidebar || self.sidebar_closing {
            self.toggle_sidebar(cx);
        }
        cx.notify();
    }

    fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        // Peeking, the click (or Ctrl+B) keeps it: the ordinary sidebar
        // takes its place.
        let peeked = self.side_peek.close();
        // Focus mode hides the sidebar: Ctrl+B brings it back for now,
        // without leaving focus mode or changing the saved setting.
        let st = Style::get(cx);
        if st.minimal && st.minimal_hides.sidebar {
            self.focus_sidebar = !self.focus_sidebar;
            cx.notify();
            return;
        }
        // Remembered across launches (settings.json `sidebar_open`).
        let open = !(self.sidebar && !self.sidebar_closing);
        // Shown already: open without the slide.
        if peeked && open {
            self.change_style(&move |st: &mut Style| st.sidebar_open = true, cx);
            self.sidebar = true;
            self.sidebar_closing = false;
            cx.notify();
            return;
        }
        self.change_style(&move |st: &mut Style| st.sidebar_open = open, cx);
        let animate = Style::get(cx).animations;
        if self.sidebar && !self.sidebar_closing {
            if animate {
                self.sidebar_closing = true;
                let serial = self.sidebar_serial;
                self.after(motion::EXIT_BASE, cx, move |ws, _| {
                    if ws.sidebar_closing && ws.sidebar_serial == serial {
                        ws.sidebar = false;
                        ws.sidebar_closing = false;
                    }
                });
            } else {
                self.sidebar = false;
            }
        } else {
            self.sidebar = true;
            self.sidebar_closing = false;
            self.sidebar_serial += 1;
        }
        cx.notify();
    }

    /// The pointer came onto or left one of the peek's spots (GitHub #62).
    fn peek_hover(&mut self, spot: side_peek::Spot, on: bool, cx: &mut Context<Self>) {
        if !Style::get(cx).sidebar_peek {
            return;
        }
        // Open for good already: the buttons only close it.
        if spot != side_peek::Spot::Panel && !self.side_peek.shown() && self.sidebar_shown(cx) {
            return;
        }
        let arm = self.side_peek.hover(spot, on);
        self.peek_arm(arm, cx);
    }

    fn peek_arm(&mut self, arm: side_peek::Arm, cx: &mut Context<Self>) {
        let Some((delay, serial)) = arm else { return };
        self.after(delay, cx, move |ws, cx| {
            // A menu opened from the sidebar holds it open.
            let (changed, next) = if ws.side_peek.shown() && ws.menu.is_some() {
                (false, ws.side_peek.hold())
            } else {
                ws.side_peek.timer_ended(serial)
            };
            ws.peek_arm(next, cx);
            if changed {
                cx.notify();
            }
        });
    }

    /// The sidebar is open in the layout (not peeking).
    fn sidebar_shown(&self, cx: &App) -> bool {
        let st = Style::get(cx);
        (self.sidebar && !self.sidebar_closing && st.shows_sidebar())
            || (st.minimal && self.focus_sidebar)
    }

    /// With Settings › Appearance › Sidebar › Show the sidebar when you point
    /// at it: a thin edge at the window's left that brings it, and the
    /// sidebar over the page while it peeks. The page doesn't move.
    fn with_side_peek(
        &mut self,
        body: AnyElement,
        show_sidebar: bool,
        code_tab: bool,
        st: &Style,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let reader = self.active_reader().cloned();
        let side_tabs = st.tabs == TabsAt::Sidebar;
        // Wherever the ordinary sidebar would have something to show.
        let can = st.sidebar_peek
            && !show_sidebar
            && !(code_tab && !side_tabs)
            && (reader.is_some() || side_tabs);
        // (Switching to another window closes it too: the activation
        // observer in `new`.)
        if !can {
            self.side_peek.close();
        }
        if !can {
            return body;
        }
        let panel = self.side_peek.shown().then(|| {
            let inner = self.sidebar_view(reader.as_ref(), st, cx);
            let frame = div()
                .id("sidebar-peek")
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .w(px(self.sidebar_w))
                .bg(st.c(|c| c.bg))
                .border_r_1()
                .border_color(st.c(|c| c.line))
                .shadow(st.float())
                .on_hover(cx.listener(|ws, on: &bool, _, cx| {
                    ws.peek_hover(side_peek::Spot::Panel, *on, cx)
                }))
                // A click on the page puts it away.
                .on_mouse_down_out(cx.listener(|ws, _, _, cx| {
                    if ws.menu.is_none() && ws.side_peek.close() {
                        cx.notify();
                    }
                }))
                .child(inner);
            motion::enter(
                frame,
                ElementId::NamedInteger("sidebar-peek-in".into(), self.side_peek.shows),
                st.animations,
                motion::From::Left(12.0),
                motion::BASE,
                Duration::ZERO,
            )
        });
        let edge =
            (!self.side_peek.shown()).then(|| {
                div()
                    .id("sidebar-peek-edge")
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left_0()
                    .w(px(6.0))
                    .on_hover(cx.listener(|ws, on: &bool, _, cx| {
                        ws.peek_hover(side_peek::Spot::Edge, *on, cx)
                    }))
            });
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .relative()
            .child(body)
            .children(edge)
            .children(panel)
            .into_any_element()
    }

    /// The sidebar keeps its full width while it shows (the page reflows once,
    /// not every frame) and its content fades and slides 12 px (DESIGN.md:
    /// never animate layout sizes).
    fn sidebar_slide(&self, inner: AnyElement, st: &Style) -> AnyElement {
        let frame = div()
            .relative()
            .w(px(self.sidebar_w))
            .h_full()
            .flex_none()
            .child(inner);
        if self.sidebar_closing {
            motion::exit(
                frame,
                ElementId::NamedInteger("sidebar-out".into(), self.sidebar_serial),
                motion::From::Left(12.0),
                motion::EXIT_BASE,
            )
        } else {
            motion::enter(
                frame,
                ElementId::NamedInteger("sidebar-in".into(), self.sidebar_serial),
                st.animations && self.sidebar_serial > 0,
                motion::From::Left(12.0),
                motion::BASE,
                Duration::ZERO,
            )
        }
    }

    /// Home cards rise in, one after another, each time Home is shown.
    fn card_enter(&self, card: AnyElement, name: &str, ix: usize, st: &Style) -> AnyElement {
        motion::enter(
            div().relative().child(card),
            ElementId::NamedInteger(format!("{name}-{}", self.home_serial).into(), ix as u64),
            st.animations && self.home_serial > 0,
            motion::From::Below(10.0),
            motion::BASE,
            motion::stagger(ix),
        )
    }

    /// Settings, open at `section`.
    pub(crate) fn open_settings_at(
        &mut self,
        section: crate::settings_view::Section,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.settings_section = section;
        self.open_settings(window, cx);
    }

    pub(crate) fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Read each time, so a theme file just added or fixed shows.
        self.reload_themes();
        self.menu = None;
        self.menu_closing = None;
        self.settings = Some(self.settings_section);
        self.settings_closing = None;
        self.settings_serial += 1;
        self.system.confirm_clear = false;
        self.system.confirm_unwatch = None;
        self.load_system_info(self.settings_section, cx);
        window.focus(&self.overlay_focus);
        self.new_settings_search(window, cx);
        self.keys_search(cx);
        cx.notify();
    }

    /// An empty search field for Settings. Typing lists the matches; Enter
    /// opens the first; Esc clears it, or closes Settings when it's empty.
    fn new_settings_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field =
            cx.new(|cx| crate::text_field::TextField::new("", false, "Search settings", cx));
        let sub = cx.subscribe_in(
            &field,
            window,
            |ws, field, e: &crate::text_field::FieldEvent, window, cx| {
                use crate::text_field::FieldEvent;
                let text = field.read(cx).text();
                match e {
                    FieldEvent::Changed => cx.notify(),
                    FieldEvent::Submit => {
                        if let Some((s, title)) = crate::settings_view::first_match(&text) {
                            ws.pick_setting(s, title, window, cx);
                        }
                    }
                    FieldEvent::Cancel => {
                        if text.is_empty() {
                            ws.close_settings(window, cx);
                        } else {
                            ws.new_settings_search(window, cx);
                            window.focus(&ws.overlay_focus);
                            cx.notify();
                        }
                    }
                }
            },
        );
        self.settings_search = Some((field, sub));
    }

    /// A search result picked: its section, and the search cleared.
    pub(crate) fn pick_setting(
        &mut self,
        section: Section,
        title: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.new_settings_search(window, cx);
        window.focus(&self.overlay_focus);
        self.set_settings_section(section, cx);
        // Scroll to it and make it glow; the glow ends on its own.
        let serial = self.settings_found.as_ref().map_or(0, |f| f.serial) + 1;
        self.settings_found = Some(crate::settings_view::Found {
            title,
            serial,
            scroll: self.settings_scroll.clone(),
            pending: std::rc::Rc::new(std::cell::Cell::new(true)),
        });
        self.after(std::time::Duration::from_millis(1700), cx, move |ws, cx| {
            if ws
                .settings_found
                .as_ref()
                .is_some_and(|f| f.serial == serial)
            {
                ws.settings_found = None;
                cx.notify();
            }
        });
    }

    pub(crate) fn close_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.keys_cancel(cx);
        if let Some(section) = self.settings.take() {
            if Style::get(cx).animations {
                self.settings_closing = Some(section);
                let serial = self.settings_serial;
                self.after(motion::EXIT_BASE, cx, move |ws, _| {
                    if ws.settings_serial == serial {
                        ws.settings_closing = None;
                    }
                });
            }
            self.refocus(window, cx);
            cx.notify();
        }
    }

    fn show_shortcuts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings_section = Section::Shortcuts;
        self.open_settings(window, cx);
    }

    pub(crate) fn edit_hex(
        &mut self,
        target: settings_view::HexTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let st = Style::get(cx);
        let current = match target {
            settings_view::HexTarget::Accent => match st.accent {
                Accent::Custom(c) => c.to_string(),
                Accent::Preset(_) => String::new(),
            },
            settings_view::HexTarget::PageColour => st.page_colour_custom.clone(),
        };
        self.hex.edit = Some(current.trim_start_matches('#').to_uppercase());
        self.hex.target = target;
        window.focus(&self.hex.focus);
        cx.notify();
    }

    /// Typing in the hex field: hex digits, Backspace, Enter to finish. Six
    /// digits apply at once.
    pub(crate) fn hex_key(
        &mut self,
        e: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(text) = self.hex.edit.as_mut() else {
            return;
        };
        let k = &e.keystroke;
        if k.key == "enter" {
            self.hex.edit = None;
            window.focus(&self.overlay_focus);
        } else if k.key == "backspace" {
            text.pop();
        } else if let Some(ch) = k.key_char.as_ref() {
            let ch = ch.trim_start_matches('#');
            if !k.modifiers.control
                && ch.chars().all(|c| c.is_ascii_hexdigit())
                && text.len() + ch.len() <= 6
            {
                text.push_str(&ch.to_uppercase());
            }
        }
        let typed = self.hex.edit.clone().unwrap_or_default();
        if typed.len() == 6 {
            match self.hex.target {
                settings_view::HexTarget::Accent => {
                    if let Some(Accent::Custom(c)) = Accent::parse(&format!("#{typed}")) {
                        self.change_style(
                            &move |s: &mut Style| s.set_accent(Accent::Custom(c)),
                            cx,
                        );
                    }
                }
                settings_view::HexTarget::PageColour => {
                    let hex = format!("#{typed}");
                    if kitab_theme::markup::parse_hex(&hex).is_some() {
                        self.change_style(
                            &move |s: &mut Style| s.page_colour_custom = hex.clone(),
                            cx,
                        );
                    }
                }
            }
        }
        cx.stop_propagation();
        cx.notify();
    }

    pub(crate) fn set_settings_section(&mut self, section: Section, cx: &mut Context<Self>) {
        if section != self.settings_section {
            self.settings_scroll
                .set_offset(gpui::point(px(0.0), px(0.0)));
        }
        self.settings_section = section;
        if self.settings.is_some() {
            self.settings = Some(section);
        }
        if section == Section::Shortcuts {
            self.keys_search(cx);
        } else {
            self.keys_cancel(cx);
        }
        self.system.confirm_clear = false;
        self.system.confirm_unwatch = None;
        self.load_system_info(section, cx);
        cx.notify();
    }

    fn open_menu(
        &mut self,
        at: Point<Pixels>,
        align_right: bool,
        width: f32,
        items: Vec<MenuItem>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.menu_serial += 1;
        self.menu_closing = None;
        let width = menu_width_for(&items, width, window, cx);
        self.menu = Some(OpenMenu {
            at,
            align_right,
            items,
            serial: self.menu_serial,
            width,
            hi: None,
        });
        window.focus(&self.overlay_focus);
        cx.notify();
    }

    /// Up and Down pick a row of the open menu, Enter or Space runs it.
    fn menu_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(m) = self.menu.as_mut() else {
            return;
        };
        match key {
            "down" | "up" => {
                m.hi = m.step(key == "down");
                cx.stop_propagation();
                cx.notify();
            }
            // In a menu of the menu bar: the menu beside it.
            "left" | "right" => {
                if self.bar_step(key == "right", window, cx) {
                    cx.stop_propagation();
                }
            }
            "enter" | "space" => {
                if let Some(run) = m.picked() {
                    cx.stop_propagation();
                    self.close_menu(window, cx);
                    // Outside this update: the row's action may update us.
                    window.defer(cx, move |window, cx| run(window, cx));
                }
            }
            _ => {}
        }
    }

    /// Tab and Shift+Tab: the first press shows the focus ring and makes
    /// buttons tab stops (`kbd`), so it moves focus on the next frame.
    fn move_focus(&mut self, next: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(m) = self.menu.as_mut() {
            m.hi = m.step(next);
            cx.notify();
            return;
        }
        let step = move |window: &mut Window| {
            if next {
                window.focus_next()
            } else {
                window.focus_prev()
            }
        };
        if crate::kbd::on() {
            step(window);
        } else {
            crate::kbd::set(true);
            cx.notify();
            // Frame callbacks run before that frame draws: wait for the one
            // drawn with the tab stops.
            window.on_next_frame(move |window, _| {
                window.on_next_frame(move |window, _| step(window));
                window.refresh();
            });
        }
        window.refresh();
    }

    pub(crate) fn close_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.bar_open = None;
        if let Some(m) = self.menu.take() {
            if Style::get(cx).animations {
                let serial = m.serial;
                self.menu_closing = Some(m);
                self.after(motion::EXIT_FAST, cx, move |ws, _| {
                    if ws.menu_closing.as_ref().is_some_and(|m| m.serial == serial) {
                        ws.menu_closing = None;
                    }
                });
            }
            self.refocus(window, cx);
            cx.notify();
        }
    }

    fn close_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tools.extract.is_some() {
            self.close_extract(window, cx);
        } else if self.tools.combine.is_some() {
            self.close_combine(window, cx);
        } else if self.arrange.is_some() {
            self.close_arrange(window, cx);
        } else if self.export_images.is_some() {
            self.close_export_images(window, cx);
        } else if self.tools.save.is_some() {
            self.close_save_page(window, cx);
        } else if self.tools.diagram.is_some() {
            self.close_save_diagram(window, cx);
        } else if self.menu.is_some() {
            self.close_menu(window, cx);
        } else if self.card.is_open() {
            self.close_lookup(window, cx);
        } else {
            self.close_settings(window, cx);
        }
    }

    /// A handler that runs `f` on the workspace from a menu row.
    fn on_ws(
        &self,
        cx: &mut Context<Self>,
        f: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> impl Fn(&mut Window, &mut App) + 'static {
        let ws = cx.weak_entity();
        move |window, cx| {
            let _ = ws.update(cx, |ws, cx| f(ws, window, cx));
        }
    }

    /// The ⋯ menu: theme and density rows, the contents panel, Settings.
    /// The ⋯ menu, opened from the dock's button at `at` (or the top-right corner).
    fn more_menu(
        &mut self,
        at: Option<Point<Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.themes.is_empty() {
            self.reload_themes();
        }
        let vp = window.viewport_size();
        let st = Style::get(cx).clone();
        let at = at.unwrap_or(point(vp.width - px(12.0), px(st.m().title_bar + 8.0)));
        // Open towards the middle of the window from wherever the button is.
        let align_right = at.x > vp.width / 2.0;
        let ws = cx.weak_entity();
        let themes = self.themes.clone();
        let theme_row = {
            let ws = ws.clone();
            MenuItem::Custom(Rc::new(move |st: &Style, _cx: &mut App| {
                // Ten themes don't fit one row of the menu: they wrap.
                let mut row = div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.0))
                    .px(px(10.0))
                    .py(px(6.0));
                for t in &themes {
                    let selected = t.id == st.theme.id;
                    let theme = t.clone();
                    let ws = ws.clone();
                    row = row.child(
                        div()
                            .id(SharedString::from(format!("swatch-{}", t.id)))
                            .size(px(26.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .cursor_pointer()
                            .bg(crate::style::hsla(t.colors.bg))
                            .border_2()
                            .border_color(if selected {
                                st.c(|c| c.accent)
                            } else {
                                crate::style::hsla(t.colors.line)
                            })
                            .tip(t.name.clone())
                            .on_click(move |_, _, cx| {
                                let theme = theme.clone();
                                let _ = ws.update(cx, |ws, cx| {
                                    ws.change_style(
                                        &move |s: &mut Style| s.set_theme(theme.clone()),
                                        cx,
                                    )
                                });
                            })
                            .child(
                                div()
                                    .size(px(8.0))
                                    .rounded_full()
                                    .bg(crate::style::hsla(t.colors.accent)),
                            ),
                    );
                }
                row.into_any_element()
            }))
        };
        let density_row = {
            let ws = ws.clone();
            MenuItem::Custom(Rc::new(move |st: &Style, _cx: &mut App| {
                let mut group = div()
                    .mx(px(10.0))
                    .my(px(4.0))
                    .p(px(2.0))
                    .flex()
                    .gap(px(2.0))
                    .rounded(st.px(|m| m.control_radius))
                    .bg(st.c(|c| c.hover))
                    .shadow(st.well());
                for (ix, (d, label, glyph)) in [
                    (kitab_theme::Density::Dense, "Dense", "density-dense"),
                    (kitab_theme::Density::Compact, "Compact", "density-compact"),
                    (
                        kitab_theme::Density::Standard,
                        "Standard",
                        "density-standard",
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    let on = st.density == d;
                    let ws = ws.clone();
                    group = group.child(
                        div()
                            .id(("density-opt", ix))
                            .flex_1()
                            .h(px(26.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(5.0))
                            .rounded(px(6.0))
                            .text_size(px(12.0))
                            .text_color(if on {
                                st.c(|c| c.text)
                            } else {
                                st.c(|c| c.muted)
                            })
                            .when(on, |e| e.bg(st.c(|c| c.raised)).shadow(st.elev()))
                            .when(!on, |e| e.hover(|e| e.text_color(st.c(|c| c.text))))
                            .on_click(move |_, _, cx| {
                                let _ = ws.update(cx, |ws, cx| {
                                    ws.change_style(&move |s: &mut Style| s.density = d, cx)
                                });
                            })
                            .child(svg().path(icon(glyph)).size(px(13.0)).text_color(if on {
                                st.c(|c| c.accent)
                            } else {
                                st.c(|c| c.muted)
                            }))
                            .child(label),
                    );
                }
                group.into_any_element()
            }))
        };
        let accent_row = {
            let ws = ws.clone();
            MenuItem::Custom(Rc::new(move |st: &Style, _cx: &mut App| {
                let mut row = div().flex().gap(px(6.0)).px(px(10.0)).py(px(6.0));
                for (ix, p) in AccentPreset::ALL.into_iter().enumerate() {
                    let selected = st.accent == Accent::Preset(p);
                    let color = Accent::Preset(p).resolve(st.base_theme());
                    let ws = ws.clone();
                    row = row.child(
                        div()
                            .id(("accent-dot", ix))
                            .size(px(22.0))
                            .p(px(2.0))
                            .rounded_full()
                            .cursor_pointer()
                            .border_2()
                            .border_color(if selected {
                                st.c(|c| c.text)
                            } else {
                                st.ca(|c| c.line, 0.0)
                            })
                            .tip(p.name())
                            .on_click(move |_, _, cx| {
                                let _ = ws.update(cx, |ws, cx| {
                                    ws.change_style(
                                        &move |s: &mut Style| s.set_accent(Accent::Preset(p)),
                                        cx,
                                    )
                                });
                            })
                            .child(
                                div()
                                    .size_full()
                                    .rounded_full()
                                    .bg(crate::style::hsla(color)),
                            ),
                    );
                }
                row.into_any_element()
            }))
        };
        let items = vec![
            MenuItem::Heading("Theme".into()),
            theme_row,
            MenuItem::Heading("Accent".into()),
            accent_row,
            MenuItem::Heading("Density".into()),
            density_row,
            MenuItem::Separator,
            MenuItem::new(
                "Contents",
                self.on_ws(cx, |ws, _, cx| ws.toggle_sidebar(cx)),
            )
            .icon("sidebar")
            .key("F12")
            .checked(self.sidebar && !self.sidebar_closing),
            MenuItem::new(
                "Go to page…",
                self.on_ws(cx, |ws, window, cx| {
                    if let Some(r) = ws.active_reader().cloned() {
                        r.update(cx, |r, cx| r.edit_page(window, cx));
                    }
                }),
            )
            .icon("hash")
            .key("Ctrl+G")
            .disabled(self.active.is_none()),
            MenuItem::Separator,
            MenuItem::new(
                "Focus mode",
                self.on_ws(cx, |ws, window, cx| ws.toggle_minimal(window, cx)),
            )
            .icon("focus")
            .key("F11")
            .checked(Style::get(cx).minimal),
            {
                let reader = self.active_reader().cloned();
                let can = reader.as_ref().is_some_and(|r| r.read(cx).can_read_aloud());
                let reading = reader.as_ref().and_then(|r| r.read(cx).reading_aloud());
                MenuItem::new(
                    match reading {
                        None => "Read aloud",
                        Some(false) => "Pause reading",
                        Some(true) => "Carry on reading",
                    },
                    move |_, cx: &mut App| {
                        if let Some(r) = &reader {
                            r.update(cx, |r, cx| r.toggle_read_aloud(cx));
                        }
                    },
                )
                .icon(match reading {
                    None => "speaker",
                    Some(false) => "pause",
                    Some(true) => "play",
                })
                .key("Ctrl+Shift+U")
                .disabled(!can)
            },
            MenuItem::new(
                "Print…",
                self.on_ws(cx, |ws, window, cx| ws.open_print(window, cx)),
            )
            .icon("print")
            .key("Ctrl+P")
            .disabled(self.active.is_none()),
            MenuItem::new(
                "Save as PDF…",
                self.on_ws(cx, |ws, _, cx| {
                    if let Some(r) = ws.active_reader().cloned() {
                        ws.save_markdown_pdf(r, cx);
                    }
                }),
            )
            .icon("download")
            .disabled(
                !self
                    .active_reader()
                    .is_some_and(|r| r.read(cx).is_markdown()),
            ),
            MenuItem::new(
                "Page tools…",
                self.on_ws(cx, |ws, window, cx| ws.open_page_tools(window, cx)),
            )
            .icon("pages")
            .disabled(!self.active_reader().is_some_and(|r| r.read(cx).is_pdf())),
            MenuItem::new(
                "Sign…",
                self.on_ws(cx, |ws, window, cx| ws.open_sign(window, cx)),
            )
            .icon("shield")
            .disabled(!self.active_reader().is_some_and(|r| r.read(cx).is_pdf())),
            MenuItem::new(
                "Password…",
                self.on_ws(cx, |ws, window, cx| ws.open_password(window, cx)),
            )
            .icon("lock")
            .disabled(!self.active_reader().is_some_and(|r| r.read(cx).is_pdf())),
            MenuItem::new(
                "Command palette",
                self.on_ws(cx, |ws, window, cx| ws.open_palette(window, cx)),
            )
            .icon("search")
            .key("Ctrl+K"),
            MenuItem::new(
                "Keyboard shortcuts",
                self.on_ws(cx, |ws, window, cx| ws.show_shortcuts(window, cx)),
            )
            .icon("keyboard")
            .key("Ctrl+/"),
            MenuItem::new(
                "Guide",
                self.on_ws(cx, |_, _, cx| cx.open_url(kitab_os::update::DOCS)),
            )
            .icon("book"),
            MenuItem::new(
                "Settings…",
                self.on_ws(cx, |ws, window, cx| ws.open_settings(window, cx)),
            )
            .icon("settings")
            .key("Ctrl+,"),
        ];
        self.open_menu(at, align_right, 280.0, items, window, cx);
    }

    /// Right click on a page.
    fn page_menu(
        &mut self,
        reader: Entity<Reader>,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // In the editor: an editor's menu, not the page's.
        if reader.read(cx).editor_menu_at(at) {
            self.editor_menu(reader, at, window, cx);
            return;
        }
        // A right-click on a diagram or an image: its items come first.
        let target = reader.update(cx, |r, _| r.take_menu_target());
        let r = reader.read(cx);
        let path = r.path.clone();
        let (page, has_doc) = (r.current_page(), r.status == crate::reader::Status::Open);
        let (sel_preview, may_copy) = (r.selection_preview(), r.may_copy());
        let mode = r.zoom_mode();
        // Markdown has sections, not pages: no page items, fit modes or rotate.
        let md = r.is_markdown();
        // One toolbar row (back/forward, zoom, rotate) that reads the reader's
        // state each frame and keeps the menu open, so it can be pressed again;
        // everything else is an ordinary row (DESIGN.md § Menus).
        let tool_row = {
            let reader = reader.clone();
            MenuItem::Custom(Rc::new(move |st: &Style, cx: &mut App| {
                let r = reader.read(cx);
                let (back, forward, percent) =
                    (r.can_go_back(), r.can_go_forward(), r.zoom_percent());
                let go = |f: fn(&mut Reader, &mut Context<Reader>)| {
                    let reader = reader.clone();
                    move |_: &mut Window, cx: &mut App| reader.update(cx, f)
                };
                let mut groups = vec![
                    vec![
                        Tool::new(
                            "arrow-left",
                            "Back (Alt+Left)",
                            go(|r, cx| r.history(true, cx)),
                        )
                        .disabled(!back),
                        Tool::new(
                            "arrow-right",
                            "Forward (Alt+Right)",
                            go(|r, cx| r.history(false, cx)),
                        )
                        .disabled(!forward),
                    ],
                    vec![
                        Tool::new(
                            "minus",
                            "Zoom out (Ctrl+-)",
                            go(|r, cx| r.zoom_step(false, cx)),
                        ),
                        Tool::new(
                            "plus",
                            "Zoom in (Ctrl+=)",
                            go(|r, cx| r.zoom_step(true, cx)),
                        ),
                    ],
                ];
                if !md {
                    groups.push(vec![
                        Tool::new(
                            "rotate-left",
                            "Rotate counter-clockwise (Ctrl+Shift+-)",
                            go(|r, cx| r.rotate(false, cx)),
                        ),
                        Tool::new(
                            "rotate",
                            "Rotate clockwise (Ctrl+Shift+=)",
                            go(|r, cx| r.rotate(true, cx)),
                        ),
                    ]);
                }
                menu::tool_row(
                    "menu-tools",
                    groups,
                    Some(1),
                    Some(format!("{percent} %").into()),
                    st,
                )
            }))
        };
        let zoom = |label: &'static str, key: &'static str, m: ZoomMode| {
            let reader = reader.clone();
            MenuItem::new(label, move |_, cx: &mut App| {
                reader.update(cx, |r, cx| r.set_zoom_mode(m, cx))
            })
            .key(key)
            .checked(mode == m)
            .pref("zoom")
        };
        // With text selected, the menu is about the selection: copy, find
        // and mark it. Zoom, pages and the file stay in the plain menu.
        let selecting = sel_preview.is_some();
        let mut items = if selecting {
            Vec::new()
        } else {
            // The toolbar row stays at the top (DESIGN.md § Menus).
            let shows = |id| crate::menu_prefs::shows(&Style::get(cx).page_menu_hidden, id);
            let mut first = if shows("tools") {
                vec![tool_row, MenuItem::Separator]
            } else {
                Vec::new()
            };
            if let Some(t) = target {
                use crate::reader::MenuTarget;
                // Pictures have a switch for each row; the rest one for all.
                let id = match &t {
                    MenuTarget::Diagram { .. } => Some("diagram"),
                    MenuTarget::Image(_) => Some("image"),
                    MenuTarget::Link { .. } => Some("link"),
                    MenuTarget::Picture { .. } => None,
                };
                let media = self.media_items(&reader, t, cx);
                first.extend(match id {
                    Some(id) => crate::menu_prefs::tag(media, id),
                    None => media,
                });
            }
            first
        };
        if !md && !selecting {
            items.extend([
                zoom("Fit width", "Ctrl+2", ZoomMode::FitWidth),
                zoom("Fit page", "Ctrl+0", ZoomMode::FitPage),
                zoom("Actual size", "Ctrl+1", ZoomMode::ActualSize),
                MenuItem::new(
                    "Custom zoom…",
                    self.on_ws(cx, |ws, window, cx| ws.open_zoom(window, cx)),
                )
                .key("Ctrl+Shift+Y")
                .checked(matches!(mode, ZoomMode::Custom(_)))
                .pref("zoom"),
                MenuItem::Separator,
            ]);
            if reader.read(cx).can_spread() {
                let now = reader.read(cx).spread();
                let spread = |label: &'static str, key: &'static str, s: crate::reader::Spread| {
                    let reader = reader.clone();
                    MenuItem::new(label, move |_, cx: &mut App| {
                        reader.update(cx, |r, cx| r.set_spread(s, cx))
                    })
                    .key(key)
                    .checked(now == s)
                    .pref("spread")
                };
                items.extend([
                    spread("Single page", "Ctrl+6", crate::reader::Spread::Single),
                    spread("Two pages", "Ctrl+7", crate::reader::Spread::Two),
                    spread("Book view", "Ctrl+8", crate::reader::Spread::Book),
                    MenuItem::Separator,
                ]);
            }
            items.extend([MenuItem::new("Go to page…", {
                let reader = reader.clone();
                move |window: &mut Window, cx: &mut App| {
                    reader.update(cx, |r, cx| r.edit_page(window, cx))
                }
            })
            .icon("hash")
            .key("Ctrl+G")
            .pref("go-to-page")]);
        }
        if !selecting {
            items.extend([{
                let marked = reader.read(cx).is_bookmarked(page as u32);
                let label = match (marked, md) {
                    (true, _) => "Remove bookmark",
                    (false, true) => "Bookmark this section",
                    (false, false) => "Bookmark this page",
                };
                MenuItem::new(label, {
                    let reader = reader.clone();
                    move |_, cx: &mut App| {
                        reader.update(cx, |r, cx| {
                            r.jump_to(page as u32, cx);
                            r.toggle_bookmark(cx)
                        })
                    }
                })
                .icon("bookmark")
                .key("Ctrl+D")
                .disabled(!reader.read(cx).can_bookmark())
                .pref("bookmark")
            }]);
            // A note pinned where the page was right-clicked (where markup
            // is on and the file can take it).
            if reader.read(cx).can_markup(cx) {
                items.push(
                    MenuItem::new("Add a note here", {
                        let reader = reader.clone();
                        move |window: &mut Window, cx: &mut App| {
                            reader.update(cx, |r, cx| r.add_note_at(at, window, cx))
                        }
                    })
                    .icon("note")
                    .pref("note-here"),
                );
            }
            items.push(MenuItem::Separator);
        }
        if !selecting && reader.read(cx).can_read_aloud() {
            match reader.read(cx).reading_aloud() {
                None => items.push(
                    MenuItem::new("Read aloud from here", {
                        let reader = reader.clone();
                        move |_, cx: &mut App| reader.update(cx, |r, cx| r.read_aloud_at(at, cx))
                    })
                    .icon("speaker")
                    .key("Ctrl+Shift+U")
                    .pref("read-aloud"),
                ),
                Some(paused) => {
                    items.push(
                        MenuItem::new(
                            if paused {
                                "Carry on reading"
                            } else {
                                "Pause reading"
                            },
                            {
                                let reader = reader.clone();
                                move |_, cx: &mut App| {
                                    reader.update(cx, |r, cx| r.toggle_read_aloud(cx))
                                }
                            },
                        )
                        .icon(if paused { "play" } else { "pause" })
                        .key("Ctrl+Shift+U")
                        .pref("read-aloud"),
                    );
                    items.push(
                        MenuItem::new("Stop reading", {
                            let reader = reader.clone();
                            move |_, cx: &mut App| reader.update(cx, |r, cx| r.stop_read_aloud(cx))
                        })
                        .icon("stop")
                        .pref("read-aloud"),
                    );
                }
            }
            items.push(MenuItem::Separator);
        }
        if let Some(preview) = sel_preview {
            items.push(
                MenuItem::new("Copy", {
                    let reader = reader.clone();
                    move |_, cx: &mut App| reader.update(cx, |r, cx| r.copy_selection(cx))
                })
                .icon("copy")
                .key("Ctrl+C")
                .disabled(!may_copy)
                .pref("copy"),
            );
            items.push(
                MenuItem::new(
                    if md {
                        "Copy with title"
                    } else {
                        "Copy with title and page"
                    },
                    {
                        let reader = reader.clone();
                        move |_, cx: &mut App| reader.update(cx, |r, cx| r.copy_selection_cited(cx))
                    },
                )
                .icon("copy")
                .disabled(!may_copy)
                .pref("copy-cited"),
            );
            // Headings, lists and bold or italic words, from the fonts. A
            // Markdown document's selection is its text already.
            if !md {
                items.push(
                    MenuItem::new("Copy as Markdown", {
                        let reader = reader.clone();
                        move |_, cx: &mut App| {
                            reader.update(cx, |r, cx| r.copy_selection_markdown(cx))
                        }
                    })
                    .icon("markdown")
                    .disabled(!may_copy)
                    .pref("copy-markdown"),
                );
            }
            items.push(
                MenuItem::new(format!("Find “{preview}”"), {
                    let reader = reader.clone();
                    move |window: &mut Window, cx: &mut App| {
                        reader.update(cx, |r, cx| r.find_selection(window, cx))
                    }
                })
                .icon("search")
                .key("Ctrl+F")
                .pref("find"),
            );
            if reader.read(cx).can_read_aloud() {
                items.push(
                    MenuItem::new("Read the selection aloud", {
                        let reader = reader.clone();
                        move |_, cx: &mut App| reader.update(cx, |r, cx| r.read_selection_aloud(cx))
                    })
                    .icon("speaker")
                    .pref("read-selection"),
                );
            }
            // Text markup from the selection (when markup is on here).
            if reader.read(cx).can_markup(cx) {
                for (label, kind, icon_name, key) in [
                    ("Highlight", "highlight", "highlight", Some("H")),
                    ("Underline", "underline", "minus", None),
                    ("Strike through", "strike", "line", None),
                ] {
                    let item = MenuItem::new(label, {
                        let reader = reader.clone();
                        move |_, cx: &mut App| reader.update(cx, |r, cx| r.mark_selection(kind, cx))
                    })
                    .icon(icon_name)
                    .pref("markup");
                    items.push(match key {
                        Some(k) => item.key(k),
                        None => item,
                    });
                }
                items.push(
                    MenuItem::new("Add a note", {
                        let reader = reader.clone();
                        move |window: &mut Window, cx: &mut App| {
                            reader.update(cx, |r, cx| r.add_note_at(at, window, cx))
                        }
                    })
                    .icon("note")
                    .pref("note-selection"),
                );
            }
            // Look up: each site turned on in Settings opens in the browser
            // with the selection. Not where the document forbids copying.
            let st = Style::get(cx);
            let sites = crate::lookup::enabled(&st.lookup_sites);
            if st.lookup && may_copy && !sites.is_empty() {
                let lang = crate::lookup::language(&st.lookup_lang);
                items.push(MenuItem::Separator);
                items.push(MenuItem::Heading("Look up".into()));
                let in_kitab = st.lookup_in_kitab;
                for site in sites {
                    let ws = cx.weak_entity();
                    items.push(
                        MenuItem::new(site.label(), {
                            let reader = reader.clone();
                            move |window: &mut Window, cx: &mut App| {
                                let Some(text) = reader.read(cx).selection_text() else {
                                    return;
                                };
                                if in_kitab && site.in_kitab() {
                                    let _ = ws.update(cx, |ws, cx| {
                                        ws.open_lookup(site, text, lang, at, window, cx)
                                    });
                                } else {
                                    cx.open_url(&site.url(&text, lang));
                                }
                            }
                        })
                        .logo(site.logo()),
                    );
                }
            }
            self.open_page_menu(at, items, window, cx);
            return;
        }
        if md {
            {
                let editing = reader.read(cx).editor_lines().is_some();
                items.push(
                    MenuItem::new(if editing { "Done editing" } else { "Edit" }, {
                        let reader = reader.clone();
                        move |window: &mut Window, cx: &mut App| {
                            reader.update(cx, |r, cx| r.toggle_edit(window, cx))
                        }
                    })
                    .icon("edit")
                    .key("Ctrl+E")
                    .pref("edit"),
                );
            }
            items.push(
                MenuItem::new("Print…", {
                    let reader = reader.clone();
                    let _ = reader;
                    // The menu is for the tab in front, which Print prints.
                    self.on_ws(cx, move |ws, window, cx| ws.open_print(window, cx))
                })
                .icon("print")
                .key("Ctrl+P")
                .pref("print-md"),
            );
            items.push(
                MenuItem::new("Save as PDF…", {
                    let reader = reader.clone();
                    self.on_ws(cx, move |ws, _, cx| {
                        ws.save_markdown_pdf(reader.clone(), cx)
                    })
                })
                .icon("download")
                .pref("print-md"),
            );
            items.push(MenuItem::Separator);
            items.push(self.doc_info_item(&reader, cx));
            items.push(file_item_copy(&path));
            items.push(file_item_reveal(&path));
            self.open_page_menu(at, items, window, cx);
            return;
        }
        items.extend([
            MenuItem::new(format!("Copy text of page {}", page + 1), {
                let reader = reader.clone();
                move |_, cx: &mut App| reader.update(cx, |r, cx| r.copy_page_text(page, cx))
            })
            .icon("text")
            .disabled(!has_doc)
            .pref("page-text"),
            MenuItem::new(format!("Copy page {} as image", page + 1), {
                let reader = reader.clone();
                move |_, cx: &mut App| reader.update(cx, |r, cx| r.copy_page_image(page, cx))
            })
            .icon("image")
            .disabled(!has_doc)
            .pref("page-image"),
            MenuItem::Separator,
            MenuItem::new("Save page as…", {
                let reader = reader.clone();
                self.on_ws(cx, move |ws, window, cx| {
                    ws.open_save_page(reader.clone(), page, window, cx)
                })
            })
            .icon("file")
            .disabled(!has_doc)
            .pref("save-page"),
            MenuItem::new("Save page as image…", {
                let reader = reader.clone();
                self.on_ws(cx, move |ws, _, cx| {
                    ws.save_page_image(reader.clone(), page, cx)
                })
            })
            .icon("image")
            .disabled(!has_doc)
            .pref("save-page-image"),
        ]);
        // A .txt reading as a book: edit it as text.
        if reader.read(cx).is_text_book() {
            items.extend([
                MenuItem::Separator,
                MenuItem::new("Edit", {
                    let reader = reader.clone();
                    move |window: &mut Window, cx: &mut App| {
                        reader.update(cx, |r, cx| r.toggle_edit(window, cx))
                    }
                })
                .icon("edit")
                .key("Ctrl+E")
                .pref("edit"),
            ]);
        }
        if let Some(next) = self.next_chapter(cx) {
            items.extend([
                MenuItem::Separator,
                MenuItem::new("Next chapter", {
                    let reader = reader.clone();
                    self.on_ws(cx, move |ws, window, cx| {
                        ws.open_in_place(&reader, next.clone(), window, cx)
                    })
                })
                .icon("skip-forward")
                .pref("next-chapter"),
            ]);
        }
        if self.has_chapters(cx) {
            items.push(
                MenuItem::new("Chapters", self.on_ws(cx, |ws, _, cx| ws.show_chapters(cx)))
                    .icon("outline")
                    .pref("chapters"),
            );
        }
        items.extend(self.pdf_tool_items(&reader, cx));
        if reader.read(cx).is_pdf() {
            items.extend([
                MenuItem::new(
                    "Sign…",
                    self.on_ws(cx, |ws, window, cx| ws.open_sign(window, cx)),
                )
                .icon("shield")
                .pref("sign"),
                MenuItem::new(
                    "Password…",
                    self.on_ws(cx, |ws, window, cx| ws.open_password(window, cx)),
                )
                .icon("lock")
                .pref("password"),
            ]);
        }
        items.push(MenuItem::Separator);
        items.push(self.doc_info_item(&reader, cx));
        items.push(file_item_copy(&path));
        items.push(file_item_reveal(&path));
        self.open_page_menu(at, items, window, cx);
    }

    /// The page menu, opened: "Customize this menu…" last, then the items
    /// turned off in Settings › Right-click menu taken out.
    fn open_page_menu(
        &mut self,
        at: Point<Pixels>,
        mut items: Vec<MenuItem>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        items.push(MenuItem::Separator);
        items.push(
            MenuItem::new(
                "Customize this menu…",
                self.on_ws(cx, |ws, window, cx| {
                    let section = crate::settings_view::Section::RightClick;
                    ws.open_settings_at(section, window, cx);
                }),
            )
            .icon("settings")
            .pref("customize"),
        );
        let hidden = Style::get(cx).page_menu_hidden.clone();
        let items = crate::menu_prefs::prune(items, &hidden);
        if items.is_empty() {
            return;
        }
        self.open_menu(at, false, 300.0, items, window, cx);
    }

    /// Document info… for `reader`'s file (the page and tab menus).
    fn doc_info_item(&self, reader: &Entity<Reader>, cx: &mut Context<Self>) -> MenuItem {
        let open = reader.read(cx).status == crate::reader::Status::Open;
        let reader = reader.clone();
        MenuItem::new(
            "Document info…",
            self.on_ws(cx, move |ws, window, cx| {
                ws.open_doc_info(reader.clone(), window, cx)
            }),
        )
        .icon("info")
        .disabled(!open)
        .pref("doc-info")
    }

    /// Hide the dock, or show it again (Ctrl+., its arrow, its handle).
    fn toggle_dock(&mut self, cx: &mut Context<Self>) {
        // Remembered across launches (settings.json `dock_hidden`).
        self.change_style(&|st: &mut Style| st.dock_hidden = !st.dock_hidden, cx);
        crate::reader::note_dock_toggle();
        // Coming back, it slides in whole: not in its faded, idle state.
        if let Some(r) = self.active_reader().cloned() {
            r.update(cx, |r, cx| r.wake_dock(cx));
        }
    }

    /// The editor's right-click menu: undo and redo, the clipboard, select
    /// all, JSON's folds, and the file.
    fn editor_menu(
        &mut self,
        reader: Entity<Reader>,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let r = reader.read(cx);
        let path = r.path.clone();
        let m = r.editor_menu_state();
        let selected = m.selected;
        let on = |f: fn(&mut Reader, &mut Window, &mut Context<Reader>)| {
            let reader = reader.clone();
            move |window: &mut Window, cx: &mut App| reader.update(cx, |r, cx| f(r, window, cx))
        };
        let mut items = vec![
            MenuItem::new("Undo", on(|r, w, cx| r.editor_undo(false, w, cx)))
                .icon("undo")
                .key("Ctrl+Z"),
            MenuItem::new("Redo", on(|r, w, cx| r.editor_undo(true, w, cx)))
                .icon("redo")
                .key("Ctrl+Y"),
            MenuItem::Separator,
            MenuItem::new("Cut", on(|r, w, cx| r.editor_cut(w, cx)))
                .icon("cut")
                .key("Ctrl+X")
                .disabled(!selected),
            MenuItem::new("Copy", on(|r, w, cx| r.editor_copy(w, cx)))
                .icon("copy")
                .key("Ctrl+C")
                .disabled(!selected),
            MenuItem::new("Paste", on(|r, w, cx| r.editor_paste(w, cx)))
                .icon("paste")
                .key("Ctrl+V"),
            MenuItem::new("Select all", on(|r, w, cx| r.select_all(w, cx)))
                .icon("select-all")
                .key("Ctrl+A"),
            MenuItem::Separator,
            MenuItem::new("Find…", on(|r, w, cx| r.open_find(w, cx)))
                .icon("search")
                .key("Ctrl+F")
                .pref("ed-find"),
            MenuItem::new(
                "Go to line…",
                self.on_ws(cx, |ws, window, cx| ws.open_go_to_line(window, cx)),
            )
            .icon("hash")
            .key("Ctrl+G")
            .pref("go-to-line"),
        ];
        // What this kind of file has of its own.
        let mut own: Vec<MenuItem> = Vec::new();
        match m.lang {
            Some(Lang::Json) => {
                own.extend([
                    MenuItem::new("Format JSON", on(|r, _, cx| r.editor_json_layout(true, cx)))
                        .icon("braces")
                        .disabled(m.json_error)
                        .pref("json-format"),
                    MenuItem::new(
                        "Minify JSON",
                        on(|r, _, cx| r.editor_json_layout(false, cx)),
                    )
                    .icon("minus")
                    .disabled(m.json_error)
                    .pref("json-format"),
                    MenuItem::new(
                        "Copy path to here",
                        on(|r, _, cx| r.editor_copy_json_path(cx)),
                    )
                    .icon("copy")
                    .pref("json-path"),
                ]);
                if m.json_error {
                    own.push(
                        MenuItem::new(
                            "Go to the error",
                            on(|r, w, cx| r.editor_go_to_json_error(w, cx)),
                        )
                        .icon("alert")
                        .pref("json-error"),
                    );
                }
            }
            Some(Lang::Csv | Lang::Tsv) => {
                let sep = m.separator().unwrap_or(',');
                own.push(
                    MenuItem::new("Copy as Markdown table", {
                        let reader = reader.clone();
                        move |_: &mut Window, cx: &mut App| {
                            reader.update(cx, |r, cx| r.editor_copy_table(sep, cx))
                        }
                    })
                    .icon("copy")
                    .pref("csv-table"),
                );
            }
            Some(Lang::Log) if m.is_subtitles() => own.push(
                MenuItem::new(
                    "Copy text without timings",
                    on(|r, _, cx| r.editor_copy_subtitle_text(cx)),
                )
                .icon("copy")
                .pref("subtitle-text"),
            ),
            Some(Lang::Log) => own.extend([
                MenuItem::new("Follow the end", on(|r, _, cx| r.editor_follow(cx)))
                    .icon("arrow-down")
                    .checked(m.follow)
                    .pref("log-follow"),
                MenuItem::new(
                    "Next error",
                    on(|r, w, cx| r.editor_next_problem(false, w, cx)),
                )
                .icon("alert")
                .pref("log-next"),
                MenuItem::new(
                    "Next error or warning",
                    on(|r, w, cx| r.editor_next_problem(true, w, cx)),
                )
                .icon("alert")
                .pref("log-next"),
            ]),
            _ => {}
        }
        if m.lang == Some(Lang::Env) {
            own.push(
                MenuItem::new("Copy keys only", on(|r, _, cx| r.editor_copy_env_keys(cx)))
                    .icon("copy")
                    .pref("env-keys"),
            );
        }
        if let Some(mark) = m.comment_mark() {
            own.push(
                MenuItem::new(
                    if selected {
                        "Comment or uncomment lines"
                    } else {
                        "Comment or uncomment line"
                    },
                    {
                        let reader = reader.clone();
                        move |_: &mut Window, cx: &mut App| {
                            reader.update(cx, |r, cx| r.editor_toggle_comment(mark, cx))
                        }
                    },
                )
                .icon("hash")
                .pref("comment"),
            );
        }
        if !own.is_empty() {
            items.push(MenuItem::Separator);
            items.extend(own);
        }
        if m.can_fold {
            items.push(MenuItem::Separator);
            items.push(
                MenuItem::new("Fold all", on(|r, _, cx| r.editor_fold_all(true, cx)))
                    .icon("chevron-right"),
            );
            items.push(
                MenuItem::new("Unfold all", on(|r, _, cx| r.editor_fold_all(false, cx)))
                    .icon("chevron-down"),
            );
        }
        items.push(MenuItem::Separator);
        items.push(
            MenuItem::new("Save", on(|r, _, cx| r.save_markdown(cx)))
                .icon("save")
                .key("Ctrl+S"),
        );
        if m.from_book {
            items.push(
                MenuItem::new("Back to book", on(|r, w, cx| r.editor_back_to_book(w, cx)))
                    .icon("book")
                    .key("Ctrl+E"),
            );
        } else if m.lang.is_none() {
            // The Markdown editor: back to the page as it reads.
            items.push(
                MenuItem::new("Done editing", on(|r, w, cx| r.toggle_edit(w, cx)))
                    .icon("book")
                    .key("Ctrl+E")
                    .pref("edit"),
            );
        }
        if m.lang.is_some() {
            items.push(
                MenuItem::new("Reload from disk", on(|r, _, cx| r.editor_reload(cx)))
                    .icon("refresh")
                    .disabled(m.dirty)
                    .pref("reload"),
            );
            let open = path.clone();
            items.push(
                MenuItem::new(
                    if m.separator().is_some() {
                        "Open in spreadsheet app"
                    } else {
                        "Open with default app"
                    },
                    move |_: &mut Window, cx: &mut App| cx.open_with_system(&open),
                )
                .icon("external")
                .pref("open-default"),
            );
        }
        items.push(MenuItem::Separator);
        items.push(self.doc_info_item(&reader, cx));
        items.push(file_item_copy(&path));
        items.push(file_item_reveal(&path));
        self.open_page_menu(at, items, window, cx);
    }

    /// Markdown's typography panel from the dock: the typeface (System,
    /// Serif, Mono) and the text size. Its rows read the current values each
    /// frame and keep the panel open, so either can be pressed again.
    fn type_menu(
        &mut self,
        reader: Entity<Reader>,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if reader.read(cx).is_code() {
            self.text_type_menu(at, window, cx);
            return;
        }
        let ws = cx.weak_entity();
        let faces = MenuItem::Custom(Rc::new(move |st: &Style, _cx: &mut App| {
            let choices = crate::settings::MdFace::ALL
                .into_iter()
                .map(|f| {
                    let ws = ws.clone();
                    let click: crate::settings_view::Click = Box::new(move |_, cx| {
                        let _ = ws.update(cx, |ws, cx| {
                            ws.change_style(
                                &|s: &mut Style| {
                                    s.md_face = f;
                                    s.md_custom = false;
                                },
                                cx,
                            )
                        });
                    });
                    (SharedString::from(f.label()), st.md_face_is(f), click)
                })
                .collect::<Vec<_>>();
            // The user's own font (Settings › Reading), once they chose one.
            let mut choices = choices;
            let own = st.md_font.trim().to_string();
            if !own.is_empty() {
                let ws = ws.clone();
                let click: crate::settings_view::Click = Box::new(move |_, cx| {
                    let _ = ws.update(cx, |ws, cx| {
                        ws.change_style(&|s: &mut Style| s.md_custom = true, cx)
                    });
                });
                let label = if own.chars().count() > 12 {
                    format!("{}…", own.chars().take(11).collect::<String>())
                } else {
                    own
                };
                choices.push((SharedString::from(label), st.md_custom, click));
            }
            div()
                .px(px(6.0))
                .py(px(4.0))
                .flex()
                .child(crate::settings_view::segmented_fill(choices, st))
                .into_any_element()
        }));
        let size = {
            let reader = reader.clone();
            MenuItem::Custom(Rc::new(move |st: &Style, cx: &mut App| {
                let percent = reader.read(cx).zoom_percent();
                let go = |up: bool| {
                    let reader = reader.clone();
                    move |_: &mut Window, cx: &mut App| {
                        reader.update(cx, |r, cx| r.zoom_step(up, cx))
                    }
                };
                menu::stepper(
                    "type-size",
                    Tool::new("minus", "Smaller text (Ctrl+-)", go(false)),
                    Tool::new("plus", "Bigger text (Ctrl+=)", go(true)),
                    format!("{percent} %").into(),
                    st,
                )
            }))
        };
        let reset = {
            let reader = reader.clone();
            MenuItem::new("Default size", move |_, cx: &mut App| {
                reader.update(cx, |r, cx| r.set_zoom_mode(ZoomMode::FitWidth, cx))
            })
            // An icon like the menu's other rows, so its text lines up.
            .icon("scale")
            .key("Ctrl+2")
        };
        let items = vec![
            MenuItem::Heading("Typeface".into()),
            faces,
            MenuItem::Heading("Text size".into()),
            size,
            reset,
        ];
        // Above the button when the dock is low in the window, below it
        // when it's high; lined up with the button's right edge.
        let h = f32::from(window.viewport_size().height);
        let at = if f32::from(at.y) > h / 2.0 {
            point(at.x + px(14.0), at.y - px(TYPE_MENU_H + 22.0))
        } else {
            point(at.x + px(14.0), at.y + px(22.0))
        };
        self.open_menu(at, true, 260.0, items, window, cx);
    }

    /// The dock's speaker: read aloud's controls (play, pause, a sentence
    /// back or on, stop), its speed, tone and voice, and whether the page
    /// follows the voice. Changes are heard at once while reading.
    fn speech_menu(
        &mut self,
        reader: Entity<Reader>,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let controls = {
            let reader = reader.clone();
            MenuItem::Custom(Rc::new(move |st: &Style, cx: &mut App| {
                let state = reader.read(cx).reading_aloud();
                let act = |f: fn(&mut Reader, &mut Context<Reader>)| {
                    let reader = reader.clone();
                    move |_: &mut Window, cx: &mut App| reader.update(cx, f)
                };
                let (play_icon, play_tip) = match state {
                    Some(false) => ("pause", "Pause  Ctrl+Shift+U"),
                    Some(true) => ("play", "Carry on  Ctrl+Shift+U"),
                    None => ("play", "Read aloud  Ctrl+Shift+U"),
                };
                let reading = state.is_some();
                menu::tool_row(
                    "speech-controls",
                    vec![
                        vec![
                            Tool::new(
                                "skip-back",
                                "Previous sentence",
                                act(|r, cx| r.skip_sentence(-1, cx)),
                            )
                            .disabled(!reading),
                            Tool::new(play_icon, play_tip, act(|r, cx| r.toggle_read_aloud(cx)))
                                .on(state == Some(false)),
                            Tool::new(
                                "skip-forward",
                                "Next sentence",
                                act(|r, cx| r.skip_sentence(1, cx)),
                            )
                            .disabled(!reading),
                        ],
                        vec![
                            Tool::new(
                                "stop",
                                "Stop reading  Esc",
                                act(|r, cx| r.stop_read_aloud(cx)),
                            )
                            .disabled(!reading),
                        ],
                    ],
                    None,
                    None,
                    st,
                )
            }))
        };
        let ws = cx.weak_entity();
        let speeds = {
            let ws = ws.clone();
            MenuItem::Custom(Rc::new(move |st: &Style, _cx: &mut App| {
                let now = st.read_aloud.rate;
                let choices = crate::settings::ReadAloud::SPEEDS
                    .into_iter()
                    .map(|v| {
                        let ws = ws.clone();
                        let click: crate::settings_view::Click = Box::new(move |_, cx| {
                            let _ = ws.update(cx, |ws, cx| {
                                ws.change_style(&|s: &mut Style| s.read_aloud.rate = v, cx)
                            });
                        });
                        (
                            SharedString::from(format!("{v}\u{d7}")),
                            (now - v).abs() < 0.01,
                            click,
                        )
                    })
                    .collect();
                div()
                    .px(px(6.0))
                    .py(px(4.0))
                    .flex()
                    .child(crate::settings_view::segmented(choices, st))
                    .into_any_element()
            }))
        };
        let tones = {
            let ws = ws.clone();
            MenuItem::Custom(Rc::new(move |st: &Style, _cx: &mut App| {
                let now = st.read_aloud.pitch;
                let choices = crate::settings::ReadAloud::TONES
                    .into_iter()
                    .map(|(name, v)| {
                        let ws = ws.clone();
                        let click: crate::settings_view::Click = Box::new(move |_, cx| {
                            let _ = ws.update(cx, |ws, cx| {
                                ws.change_style(&|s: &mut Style| s.read_aloud.pitch = v, cx)
                            });
                        });
                        (SharedString::from(name), (now - v).abs() < 0.01, click)
                    })
                    .collect();
                div()
                    .px(px(6.0))
                    .py(px(4.0))
                    .flex()
                    .child(crate::settings_view::segmented(choices, st))
                    .into_any_element()
            }))
        };
        let voice_name = {
            let r = &Style::get(cx).read_aloud;
            if r.voice.is_empty() || r.voice_name.is_empty() {
                "System default".to_string()
            } else {
                r.voice_name.clone()
            }
        };
        let voice = MenuItem::new(
            format!("Voice: {voice_name}"),
            self.on_ws(cx, move |ws, window, cx| ws.voice_menu(at, window, cx)),
        )
        .icon("speaker");
        let follow = MenuItem::new(
            "Follow the voice",
            self.on_ws(cx, |ws, _, cx| {
                ws.change_style(
                    &|s: &mut Style| s.read_aloud.follow = !s.read_aloud.follow,
                    cx,
                )
            }),
        )
        .checked(Style::get(cx).read_aloud.follow);
        let settings = MenuItem::new(
            "More in Settings",
            self.on_ws(cx, |ws, window, cx| {
                ws.open_settings_at(crate::settings_view::Section::Reading, window, cx)
            }),
        )
        .icon("settings");
        let items = vec![
            MenuItem::Heading("Read aloud".into()),
            controls,
            MenuItem::Heading("Speed".into()),
            speeds,
            MenuItem::Heading("Tone".into()),
            tones,
            MenuItem::Separator,
            voice,
            follow,
            settings,
        ];
        // Above the button when the dock is low in the window, below it
        // when it's high; lined up with the button's right edge.
        let h = f32::from(window.viewport_size().height);
        let at = if f32::from(at.y) > h / 2.0 {
            point(at.x + px(14.0), at.y - px(SPEECH_MENU_H + 22.0))
        } else {
            point(at.x + px(14.0), at.y + px(22.0))
        };
        self.open_menu(at, true, 300.0, items, window, cx);
    }

    /// Settings › Reading › Code font: the system's monospace fonts (by
    /// name: "Mono", "Code" and the well-known ones), each shown in itself.
    /// Settings › Appearance › Language: System first (with the language it
    /// follows), then every language by its own name, the current one checked.
    pub(crate) fn language_menu(
        &mut self,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = Style::get(cx).language.clone();
        let pick = |code: &'static str| {
            move |ws: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                ws.change_style(&move |s: &mut Style| s.language = code.to_string(), cx)
            }
        };
        let mut items = vec![
            MenuItem::new(
                crate::settings_view::language_label(crate::i18n::SYSTEM),
                self.on_ws(cx, pick(crate::i18n::SYSTEM)),
            )
            .checked(current == crate::i18n::SYSTEM),
            MenuItem::Separator,
        ];
        for lang in crate::i18n::languages() {
            items.push(
                MenuItem::new(lang.name, self.on_ws(cx, pick(lang.code)))
                    .checked(current == lang.code),
            );
        }
        self.open_menu(at, false, 240.0, items, window, cx);
    }

    /// Settings › Reading › Look up › Language: the computer's own, then
    /// every language the sites are offered in.
    pub(crate) fn lookup_language_menu(
        &mut self,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = Style::get(cx).lookup_lang.clone();
        let pick = |code: &'static str| {
            move |ws: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                ws.change_style(&move |s: &mut Style| s.lookup_lang = code.to_string(), cx)
            }
        };
        let mut items = vec![
            MenuItem::new(crate::lookup::language_label(""), self.on_ws(cx, pick("")))
                .checked(current.is_empty()),
            MenuItem::Separator,
        ];
        for (code, name) in crate::lookup::LANGUAGES {
            items.push(MenuItem::new(*name, self.on_ws(cx, pick(code))).checked(current == *code));
        }
        self.open_menu(at, false, 240.0, items, window, cx);
    }

    /// Settings › File types › Icon style: each style, its icons beside it.
    pub(crate) fn icon_style_menu(
        &mut self,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use kitab_os::assoc::IconStyle;
        let current = Style::get(cx).doc_icons;
        let items = IconStyle::ALL
            .into_iter()
            .map(|s| {
                MenuItem::new(
                    s.name(),
                    self.on_ws(cx, move |ws, _, cx| ws.set_doc_icons(s, cx)),
                )
                .checked(current == s)
                .trail(move |st, _| crate::settings_view::doc_icon_strip(s, 24, st))
            })
            .collect();
        self.open_menu(at, false, 300.0, items, window, cx);
    }

    /// The toolbar editor's +: every tool not on `bar`, by group, saying
    /// where it is now. Picking one puts it at the end of `bar`.
    pub(crate) fn toolbar_add_menu(
        &mut self,
        bar: crate::toolbar::Bar,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::toolbar::{Bar, ToolGroup};
        let toolbar = Style::get(cx).toolbar.clone();
        let mut items = Vec::new();
        for group in ToolGroup::ALL {
            let tools: Vec<_> = toolbar
                .missing_from(bar)
                .filter(|t| t.group() == group)
                .collect();
            if tools.is_empty() {
                continue;
            }
            if !items.is_empty() {
                items.push(MenuItem::Separator);
            }
            items.push(MenuItem::Heading(group.label().into()));
            for tool in tools {
                let mut item = MenuItem::new(
                    tool.label(),
                    self.on_ws(cx, move |ws, _, cx| {
                        ws.toolbar_sel = Some(tool);
                        ws.change_style(&|s: &mut Style| s.toolbar.put(tool, bar, None), cx);
                    }),
                )
                .icon(tool.icon());
                if let Some((now, _)) = toolbar.place(tool) {
                    item = item.key(match now {
                        Bar::Title => "Title bar",
                        Bar::Dock => "Dock",
                    });
                }
                items.push(item);
            }
        }
        self.toolbar_sel = None;
        self.open_menu(at, false, 260.0, items, window, cx);
    }

    pub(crate) fn code_font_menu(
        &mut self,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.code_font_list(at, false, false, window, cx);
    }

    /// Settings › Text file font: the same list, for text and data files.
    pub(crate) fn text_font_menu(
        &mut self,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.code_font_list(at, false, true, window, cx);
    }

    /// A text or data file's typography panel (the dock's button): its text
    /// size, then its typeface from the fonts that look monospace (or every
    /// font). Both are kept for all such files.
    fn text_type_menu(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let ws = cx.weak_entity();
        let size = MenuItem::Custom(Rc::new(move |st: &Style, _cx: &mut App| {
            let go = |up: bool| {
                let ws = ws.clone();
                move |_: &mut Window, cx: &mut App| {
                    let _ = ws.update(cx, |ws, cx| {
                        ws.change_style(
                            &move |s: &mut Style| {
                                let step = if up { 1.0 } else { -1.0 };
                                s.text_size = (s.text_size.round() + step).clamp(
                                    crate::settings::TEXT_SIZE_MIN,
                                    crate::settings::TEXT_SIZE_MAX,
                                );
                            },
                            cx,
                        )
                    });
                }
            };
            menu::stepper(
                "text-size",
                Tool::new("minus", "Smaller text", go(false)),
                Tool::new("plus", "Bigger text", go(true)),
                format!("{:.0} px", st.text_size).into(),
                st,
            )
        }));
        let reset = MenuItem::new(
            "Default size",
            self.on_ws(cx, |ws, _, cx| {
                ws.change_style(
                    &|s: &mut Style| s.text_size = crate::settings::TEXT_SIZE,
                    cx,
                )
            }),
        )
        .icon("scale");
        let mut items = vec![MenuItem::Heading("Text size".into()), size, reset];
        items.push(MenuItem::Heading("Typeface".into()));
        items.extend(self.font_items(at, false, true, cx));
        let h = f32::from(window.viewport_size().height);
        let at = if f32::from(at.y) > h / 2.0 {
            point(at.x + px(14.0), at.y - px(TYPE_MENU_H + 22.0))
        } else {
            point(at.x + px(14.0), at.y + px(22.0))
        };
        self.open_menu(at, true, 280.0, items, window, cx);
    }

    /// The code font menu: the fonts that look monospace by name, or (`all`,
    /// from its "Show all fonts") every font, for one named otherwise.
    /// `text`: the font for text and data files instead of code.
    fn code_font_list(
        &mut self,
        at: Point<Pixels>,
        all: bool,
        text: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let items = self.font_items(at, all, text, cx);
        self.open_menu(at, false, 280.0, items, window, cx);
    }

    /// The rows of a font list (see `code_font_list`).
    fn font_items(
        &mut self,
        at: Point<Pixels>,
        all: bool,
        text: bool,
        cx: &mut Context<Self>,
    ) -> Vec<MenuItem> {
        const KNOWN: [&str; 14] = [
            "mono",
            "code",
            "consolas",
            "courier",
            "menlo",
            "monaco",
            "inconsolata",
            "hack",
            "fira",
            "cascadia",
            "iosevka",
            "terminal",
            "fixed",
            "source code",
        ];
        let names: Vec<String> = font_names(cx)
            .into_iter()
            .filter(|n| {
                let l = n.to_lowercase();
                all || KNOWN.iter().any(|k| l.contains(k))
            })
            .collect();
        let st = Style::get(cx);
        let current = if text {
            st.text_font.clone()
        } else {
            st.code_font.clone()
        };
        let first = if text {
            format!("Same as code ({})", st.code_font())
        } else {
            format!("System default ({})", crate::style::default_code_font())
        };
        let mut items = vec![
            MenuItem::new(
                first,
                self.on_ws(cx, move |ws, _, cx| {
                    ws.change_style(
                        &move |s: &mut Style| {
                            if text {
                                s.text_font = String::new();
                            } else {
                                s.code_font = String::new();
                            }
                        },
                        cx,
                    )
                }),
            )
            .checked(current.trim().is_empty()),
            MenuItem::Separator,
        ];
        for name in names {
            let checked = name == current;
            let pick = name.clone();
            items.push(
                MenuItem::new(
                    name,
                    self.on_ws(cx, move |ws, _, cx| {
                        let pick = pick.clone();
                        ws.change_style(
                            &move |s: &mut Style| {
                                if text {
                                    s.text_font = pick.clone();
                                } else {
                                    s.code_font = pick.clone();
                                }
                            },
                            cx,
                        )
                    }),
                )
                .checked(checked),
            );
        }
        if !all {
            items.push(MenuItem::Separator);
            items.push(MenuItem::new(
                "Show all fonts",
                self.on_ws(cx, move |ws, window, cx| {
                    ws.code_font_list(at, true, text, window, cx)
                }),
            ));
        }
        items
    }

    /// Settings › Reading › Markdown typeface › Other font: every font on the
    /// computer. Names are listed in the interface's font: drawing each in
    /// its own would load hundreds of fonts just to open the list.
    pub(crate) fn md_font_menu(
        &mut self,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let st = Style::get(cx);
        let current = st.md_custom.then(|| st.md_font.clone());
        let mut items = Vec::new();
        for name in font_names(cx) {
            let checked = current.as_deref() == Some(name.as_str());
            let pick = name.clone();
            items.push(
                MenuItem::new(
                    name,
                    self.on_ws(cx, move |ws, _, cx| {
                        let pick = pick.clone();
                        ws.change_style(
                            &move |s: &mut Style| {
                                s.md_font = pick.clone();
                                s.md_custom = true;
                            },
                            cx,
                        )
                    }),
                )
                .checked(checked),
            );
        }
        self.open_menu(at, false, 280.0, items, window, cx);
    }

    /// Settings › Reading › Read aloud › Voice: the system's voices by
    /// language (loaded off the UI thread the first time).
    pub(crate) fn voice_menu(
        &mut self,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(Ok(list)) = crate::reader::voices() {
            self.open_voice_menu(at, list, window, cx);
            return;
        }
        cx.spawn_in(window, async move |this, cx| {
            let got = cx
                .background_spawn(async { crate::reader::load_voices() })
                .await;
            let _ = this.update_in(cx, |ws, window, cx| match got {
                Ok(list) => ws.open_voice_menu(at, list, window, cx),
                Err(e) => ws.toast(format!("No voices to read aloud with: {e}"), true, None, cx),
            });
        })
        .detach();
    }

    fn open_voice_menu(
        &mut self,
        at: Point<Pixels>,
        list: Vec<kitab_speech::Voice>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = Style::get(cx).read_aloud.voice.clone();
        let mut items = vec![
            MenuItem::new(
                "System default",
                self.on_ws(cx, |ws, _, cx| {
                    ws.set_voice(String::new(), String::new(), cx)
                }),
            )
            .checked(current.is_empty()),
        ];
        let mut language: Option<String> = None;
        for v in list {
            if language.as_deref() != Some(v.language.as_str()) {
                items.push(MenuItem::Separator);
                let heading = if v.language.is_empty() {
                    "Other".to_string()
                } else {
                    v.language.clone()
                };
                items.push(MenuItem::Heading(heading.into()));
                language = Some(v.language.clone());
            }
            let checked = v.id == current;
            let (id, name) = (v.id, v.name);
            items.push(
                MenuItem::new(
                    name.clone(),
                    self.on_ws(cx, move |ws, _, cx| {
                        ws.set_voice(id.clone(), name.clone(), cx)
                    }),
                )
                .checked(checked),
            );
        }
        self.open_menu(at, false, 300.0, items, window, cx);
    }

    /// Pick a voice, and say something in it.
    fn set_voice(&mut self, id: String, name: String, cx: &mut Context<Self>) {
        self.change_style(
            &|s: &mut Style| {
                s.read_aloud.voice = id.clone();
                s.read_aloud.voice_name = name.clone();
            },
            cx,
        );
        crate::reader::preview_voice(&Style::get(cx).read_aloud);
    }

    /// Every open tab, the active one checked; the menu scrolls when long.
    fn all_tabs_menu(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let items: Vec<MenuItem> = self
            .tabs
            .iter()
            .enumerate()
            .map(|(ix, t)| {
                MenuItem::new(
                    t.read(cx).title(),
                    self.on_ws(cx, move |ws, window, cx| ws.activate(ix, window, cx)),
                )
                .checked(self.active == Some(ix))
            })
            .collect();
        self.open_menu(at, false, 320.0, items, window, cx);
    }

    fn tab_menu(
        &mut self,
        ix: usize,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = self.tabs.get(ix).map(|t| t.read(cx).path.clone()) else {
            return;
        };
        let n = self.tabs.len();
        // Pinned tabs stay when others close; only Close (or Ctrl+W) closes one.
        let pinned_n = self.pinned_n;
        let pin_item = if ix < pinned_n {
            MenuItem::new(
                "Unpin tab",
                self.on_ws(cx, move |ws, _, cx| ws.unpin_tab(ix, cx)),
            )
            .icon("pin")
        } else if pinned_n >= MAX_PINNED {
            MenuItem::new(
                format!("Pin tab (up to {MAX_PINNED} can be pinned)"),
                self.on_ws(cx, |_, _, _| {}),
            )
            .icon("pin")
            .disabled(true)
        } else {
            MenuItem::new(
                "Pin tab",
                self.on_ws(cx, move |ws, _, cx| ws.pin_tab(ix, cx)),
            )
            .icon("pin")
        };
        let items = vec![
            pin_item,
            MenuItem::Separator,
            MenuItem::new(
                "Close",
                self.on_ws(cx, move |ws, window, cx| ws.close_tab(ix, window, cx)),
            )
            .icon("close")
            .key("Ctrl+W"),
            MenuItem::new(
                "Close other tabs",
                self.on_ws(cx, move |ws, window, cx| {
                    ws.close_where(window, cx, |i| i != ix && i >= pinned_n)
                }),
            )
            .disabled((pinned_n..n).all(|i| i == ix)),
            MenuItem::new(
                "Close tabs to the right",
                self.on_ws(cx, move |ws, window, cx| {
                    ws.close_where(window, cx, |i| i > ix && i >= pinned_n)
                }),
            )
            .disabled((ix + 1).max(pinned_n) >= n),
            MenuItem::Separator,
            MenuItem::new(
                "Reopen closed tab",
                self.on_ws(cx, |ws, window, cx| ws.reopen_closed(window, cx)),
            )
            .key("Ctrl+Shift+T")
            .disabled(self.closed.is_empty()),
            MenuItem::Separator,
        ];
        let mut items = items;
        if let Some(reader) = self.tabs.get(ix).cloned() {
            items.extend(self.pdf_tool_items(&reader, cx));
            items.push(MenuItem::Separator);
            items.push(self.doc_info_item(&reader, cx));
        }
        items.push(file_item_copy(&path));
        items.push(file_item_reveal(&path));
        self.open_menu(at, false, 300.0, items, window, cx);
    }

    fn card_menu(
        &mut self,
        path: PathBuf,
        at: Point<Pixels>,
        flags: Option<(bool, Vec<i64>)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shelf_items = self.shelf_items(&path, flags, cx);
        let exists = path.exists();
        let open = path.clone();
        let items = vec![
            MenuItem::new(
                "Open",
                self.on_ws(cx, move |ws, window, cx| {
                    ws.open_tab(open.clone(), window, cx)
                }),
            )
            .icon("book")
            .disabled(!exists),
            MenuItem::new("Open to the side", {
                let side = path.clone();
                self.on_ws(cx, move |ws, window, cx| {
                    ws.open_to_side(side.clone(), window, cx)
                })
            })
            .icon("sidebar")
            .disabled(!exists || self.tabs.is_empty()),
        ];
        let mut items = items;
        // GitHub #84: the way into picking several without Ctrl+click.
        let pick = path.clone();
        items.push(
            MenuItem::new(
                if self.is_picked(&path) {
                    "Unselect"
                } else {
                    "Select"
                },
                self.on_ws(cx, move |ws, _, cx| ws.pick_toggle(&pick, cx)),
            )
            .icon("select-all"),
        );
        // A series' card (Series and Recent): from its start, and its folder.
        if let Some(series) = self.series_card(&path) {
            let first = series.first.clone();
            items.push(
                MenuItem::new(
                    "Start from chapter 1",
                    self.on_ws(cx, move |ws, window, cx| {
                        ws.open_tab(first.clone(), window, cx)
                    }),
                )
                .icon("book")
                .disabled(series.first == path),
            );
            let root = series.root.clone();
            items.push(
                MenuItem::new("Show series folder", move |_, cx: &mut App| {
                    reveal_in_folder(root.clone(), cx)
                })
                .icon("folder-open"),
            );
            // Nothing that would act on the one chapter (favourite, finish,
            // remove or delete it) on a card that stands for the series.
            self.open_menu(at, false, 240.0, items, window, cx);
            return;
        }
        if !exists {
            // Moved or renamed: show Kitab where it is, and its reading
            // place, bookmarks and marks come along.
            let from = path.clone();
            items.insert(
                0,
                MenuItem::new(
                    "Locate…",
                    self.on_ws(cx, move |ws, window, cx| {
                        ws.locate(from.clone(), window, cx)
                    }),
                )
                .icon("search"),
            );
        }
        items.extend(shelf_items);
        items.push(MenuItem::Separator);
        items.push(file_item_copy(&path));
        items.push(file_item_reveal(&path).disabled(!exists));
        let gone = path.clone();
        items.push(
            MenuItem::new(
                "Remove from Home",
                self.on_ws(cx, move |ws, window, cx| {
                    ws.forget(gone.clone(), window, cx)
                }),
            )
            .icon("trash"),
        );
        // GitHub #17: the file itself, to where it can be put back from.
        let binned = path.clone();
        items.push(
            MenuItem::new(
                format!("Move to {}", kitab_os::trash::TRASH_NAME),
                self.on_ws(cx, move |ws, window, cx| {
                    ws.trash_from_menu(binned.clone(), window, cx)
                }),
            )
            .icon("trash")
            .disabled(!exists),
        );
        self.open_menu(at, false, 240.0, items, window, cx);
    }

    /// Take a book off Home, after asking (what Kitab kept about it goes
    /// too); the file stays where it is.
    fn forget(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let answer = window.prompt(
            gpui::PromptLevel::Warning,
            &format!("Remove {name} from Home?"),
            Some(
                "Kitab forgets its reading place, and the bookmarks and notes it kept for it.                  The file itself isn't touched; opening it again brings it back.",
            ),
            &["Remove", "Cancel"],
            cx,
        );
        let library = self.library.clone();
        cx.spawn(async move |this, cx| {
            if answer.await.ok() != Some(0) {
                return;
            }
            let done = cx
                .background_spawn(async move { library.forget(&path) })
                .await;
            let _ = this.update(cx, |ws, cx| {
                if done {
                    ws.toast(
                        "Removed from Home. The file itself is untouched.",
                        false,
                        None,
                        cx,
                    );
                }
                ws.refresh_recent(cx);
            });
        })
        .detach();
    }

    /// "Locate…" on a missing book: pick the file where it is now.
    fn locate(&mut self, from: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Locate".into()),
        });
        let handle = window.window_handle();
        let library = self.library.clone();
        cx.spawn(async move |this, cx| {
            let picked = rx.await;
            // The picker couldn't open (Linux without a desktop portal): say so.
            if matches!(picked, Ok(Err(_)) | Err(_)) {
                let _ = this.update(cx, |ws, cx| ws.picker_failed(cx));
            }
            let Ok(Ok(Some(paths))) = picked else {
                return;
            };
            let Some(to) = paths.into_iter().next() else {
                return;
            };
            let target = to.clone();
            let lib = library.clone();
            let moved = cx
                .background_spawn(async move {
                    let moved = lib.relocate(&from, &target);
                    // Its folder may have moved with it (a new drive
                    // letter, a restored backup): the others in it too?
                    let others = moved.then(|| lib.moved_with(&from, &target)).flatten();
                    (moved, others)
                })
                .await;
            let (moved, others) = moved;
            let _ = handle.update(cx, |_, window, cx| {
                let _ = this.update(cx, |ws, cx| {
                    if !moved {
                        ws.toast(
                            "That file is already in your library, so it opens as itself.",
                            false,
                            None,
                            cx,
                        );
                    }
                    ws.refresh_recent(cx);
                    ws.open_tab(to, window, cx);
                });
            });
            let Some((old, new, n)) = others else { return };
            let Ok(answer) = handle.update(cx, |_, window, cx| {
                window.prompt(
                    gpui::PromptLevel::Info,
                    &if n == 1 {
                        "1 more missing file is in the new place too. Update it?".to_string()
                    } else {
                        format!("{n} more missing files are in the new place too. Update them?")
                    },
                    Some(&format!(
                        "It looks like {} moved to {}. Their reading places, bookmarks and notes follow them.",
                        old.display(),
                        new.display()
                    )),
                    &["Update", "Not now"],
                    cx,
                )
            }) else {
                return;
            };
            if answer.await.ok() != Some(0) {
                return;
            }
            let updated = cx
                .background_spawn(async move { library.move_folder(&old, &new) })
                .await;
            let _ = this.update(cx, |ws, cx| {
                ws.toast(
                    if updated == 1 {
                        "Updated 1 more file.".to_string()
                    } else {
                        format!("Updated {updated} more files.")
                    },
                    false,
                    None,
                    cx,
                );
                ws.refresh_recent(cx);
                ws.refresh_shelves(cx);
            });
        })
        .detach();
    }

    fn toc_menu(
        &mut self,
        reader: Entity<Reader>,
        page: Option<u32>,
        title: String,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let label = match page {
            Some(p) => format!("Go to page {}", p + 1),
            None => "Go to section".to_string(),
        };
        // Pages as shown (labels where the document has them); Markdown's
        // entries are sections, with no page to name.
        let (shown, list, nested) = {
            let r = reader.read(cx);
            let st = Style::get(cx);
            let md = r.is_markdown();
            let name = |p: u32| (!md).then(|| r.page_label(p as usize, st));
            (
                page.and_then(name),
                crate::cite::outline_markdown(r.outline(), &name),
                r.outline().iter().any(|it| !it.children.is_empty()),
            )
        };
        let mut items = vec![
            MenuItem::new(label, {
                let reader = reader.clone();
                move |_, cx: &mut App| {
                    if let Some(p) = page {
                        reader.update(cx, |r, cx| r.jump_to(p, cx));
                    }
                }
            })
            .icon("chevron-right")
            .disabled(page.is_none()),
            MenuItem::Separator,
            MenuItem::new("Copy title", {
                let title = title.clone();
                move |_, cx: &mut App| {
                    cx.write_to_clipboard(ClipboardItem::new_string(title.clone()))
                }
            })
            .icon("copy"),
        ];
        if let Some(p) = shown {
            let text = crate::cite::title_with_page(&title, Some(&p));
            items.push(
                MenuItem::new("Copy title and page", move |_, cx: &mut App| {
                    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()))
                })
                .icon("copy"),
            );
        }
        items.push(
            MenuItem::new("Copy contents as a list", move |_, cx: &mut App| {
                cx.write_to_clipboard(ClipboardItem::new_string(list.clone()))
            })
            .icon("outline"),
        );
        // Only when some entry has entries under it (GitHub #78).
        if nested {
            let ws = cx.entity().downgrade();
            let ws2 = ws.clone();
            items.push(MenuItem::Separator);
            items.push(
                MenuItem::new("Fold all", move |_, cx: &mut App| {
                    let _ = ws.update(cx, |ws, cx| ws.fold_contents(false, cx));
                })
                .icon("chevron-right"),
            );
            items.push(
                MenuItem::new("Unfold all", move |_, cx: &mut App| {
                    let _ = ws2.update(cx, |ws, cx| ws.fold_contents(true, cx));
                })
                .icon("chevron-down"),
            );
        }
        self.open_menu(at, false, 220.0, items, window, cx);
    }

    fn remember_closed(&mut self, path: PathBuf) {
        self.closed.retain(|p| *p != path);
        self.closed.push(path);
        if self.closed.len() > CLOSED_MAX {
            self.closed.remove(0);
        }
    }

    fn reopen_closed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.closed.pop() {
            self.open_tab(path, window, cx);
        }
    }

    fn select_tab(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix < self.tabs.len() {
            self.activate(ix, window, cx);
        }
    }

    /// A tab leaving the strip: its place saved, its pages' GPU memory
    /// and its document let go, and it can come back with Ctrl+Shift+T.
    fn retire_tab(&mut self, t: &Entity<Reader>, window: &mut Window, cx: &mut Context<Self>) {
        if self.tools.split.as_ref() == Some(t) {
            self.tools.split = None;
        }
        t.update(cx, |r, cx| r.save_now(cx));
        for image in t.update(cx, |r, _| r.release_all()) {
            let _ = window.drop_image(image);
        }
        t.update(cx, |r, cx| r.release_document(cx));
        self.remember_closed(t.read(cx).path.clone());
    }

    /// Close every tab whose index matches `close`, asking first when any
    /// of them has unsaved edits (as closing one tab does).
    fn close_where(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        close: impl Fn(usize) -> bool,
    ) {
        let closing: Vec<Entity<Reader>> = (0..self.tabs.len())
            .filter(|&i| close(i))
            .map(|i| self.tabs[i].clone())
            .collect();
        let dirty: Vec<Entity<Reader>> = closing
            .iter()
            .filter(|t| t.read(cx).has_unsaved_edits())
            .cloned()
            .collect();
        if dirty.is_empty() {
            self.close_these(&closing, window, cx);
            return;
        }
        let names: Vec<String> = dirty
            .iter()
            .map(|r| r.read(cx).title().to_string())
            .collect();
        let answer = window.prompt(
            gpui::PromptLevel::Warning,
            "Save your changes before closing these tabs?",
            Some(&format!(
                "Not saved yet: {}. They will be lost if you don't save them.",
                names.join(", ")
            )),
            &["Save", "Don't save", "Cancel"],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let choice = answer.await.ok();
            if !matches!(choice, Some(0) | Some(1)) {
                return;
            }
            let _ = this.update_in(cx, |ws, window, cx| {
                if choice == Some(0) {
                    for r in &dirty {
                        r.update(cx, |r, cx| r.save_changes(cx));
                    }
                }
                ws.close_these(&closing, window, cx);
            });
        })
        .detach();
    }

    fn close_these(
        &mut self,
        closing: &[Entity<Reader>],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let active = self.active.and_then(|i| self.tabs.get(i).cloned());
        let tabs = std::mem::take(&mut self.tabs);
        for t in tabs {
            if closing.contains(&t) {
                self.retire_tab(&t, window, cx);
            } else {
                self.tabs.push(t);
            }
        }
        let keep = active.and_then(|a| self.tabs.iter().position(|t| *t == a));
        match keep.or(if self.tabs.is_empty() { None } else { Some(0) }) {
            Some(i) => self.activate(i, window, cx),
            None => self.show_home(window, cx),
        }
    }

    /// The open menu and Settings, over everything.
    fn overlays(
        &mut self,
        st: &Style,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut out = Vec::new();
        let ws = cx.weak_entity();
        // The dock stays while a menu is up (it may have opened it).
        crate::reader::set_menu_open(self.menu.is_some() || self.menu_closing.is_some());
        // Toasts go last (see the end): above Settings and every dialog,
        // since what they report often happened there.
        let toast = self.toast_view(st, cx);
        out.extend(self.extract_view(st, window, cx));
        out.extend(self.combine_view(st, window, cx));
        out.extend(self.save_page_view(st, window, cx));
        out.extend(self.save_diagram_view(st, window, cx));
        out.extend(self.palette_view(st, cx));
        out.extend(self.print_view(st, cx));
        out.extend(self.password_view(st, cx));
        out.extend(self.zoom_view(st, cx));
        out.extend(self.doc_info_view(st, cx));
        out.extend(self.sign_view(st, cx));
        out.extend(self.sign_confirm_view(st, cx));
        out.extend(self.page_tools_view(st, cx));
        out.extend(self.arrange_view(st, window, cx));
        out.extend(self.export_images_view(st, window, cx));
        out.extend(self.naming_view(st, cx));

        if let Some(section) = self.settings.or(self.settings_closing) {
            let closing = self.settings.is_none();
            let serial = self.settings_serial;
            let scrim = div().absolute().inset_0().bg(st.c(|c| c.scrim));
            let panel = div().relative().child(settings_view::panel(
                ws.clone(),
                section,
                st,
                &self.themes,
                &self.theme_problems,
                &self.hex,
                &self.system,
                self.settings_search.as_ref().map(|(f, _)| f),
                &self
                    .settings_search
                    .as_ref()
                    .map(|(f, _)| f.read(cx).text())
                    .unwrap_or_default(),
                &self.settings_scroll,
                &self.settings_bar,
                self.settings_found.clone(),
                self.toolbar_sel,
                crate::settings_view::KeysView {
                    ed: &self.keys_ed,
                    user: &self.keymap_user,
                    query: self
                        .keys_ed
                        .search
                        .as_ref()
                        .map(|(f, _)| f.read(cx).text())
                        .unwrap_or_default(),
                },
                window,
            ));
            let (scrim, panel) = if closing {
                (
                    motion::exit(
                        scrim,
                        ElementId::NamedInteger("scrim-out".into(), serial),
                        motion::From::Fade,
                        motion::EXIT_BASE,
                    ),
                    motion::exit(
                        panel,
                        ElementId::NamedInteger("settings-out".into(), serial),
                        motion::From::Below(10.0),
                        motion::EXIT_BASE,
                    ),
                )
            } else {
                (
                    motion::enter(
                        scrim,
                        ElementId::NamedInteger("scrim-in".into(), serial),
                        st.animations,
                        motion::From::Fade,
                        motion::BASE,
                        Duration::ZERO,
                    ),
                    motion::enter(
                        panel,
                        ElementId::NamedInteger("settings-in".into(), serial),
                        st.animations,
                        motion::From::Below(10.0),
                        motion::BASE,
                        Duration::ZERO,
                    ),
                )
            };
            let mut layer = div()
                .id("settings-layer")
                // Nothing under the dialog gets the mouse or the wheel.
                .occlude()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(scrim)
                .child(panel);
            if !closing {
                layer =
                    layer
                        .key_context(OVERLAY)
                        .track_focus(&self.overlay_focus)
                        .on_action(cx.listener(|ws, _: &CloseOverlay, window, cx| {
                            ws.close_overlay(window, cx)
                        }))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|ws, _, window, cx| ws.close_settings(window, cx)),
                        );
            }
            out.push(layer.into_any_element());
        }

        if let Some(m) = self.menu.clone().or_else(|| self.menu_closing.clone()) {
            let closing = self.menu.is_none();
            let close: menu::Handler = {
                let ws = ws.clone();
                Rc::new(move |window, cx| {
                    let _ = ws.update(cx, |ws, cx| ws.close_menu(window, cx));
                })
            };
            // Leave the menu's margin free above and below in a short window.
            let max_h = window.viewport_size().height - px(16.0);
            let panel = div()
                .relative()
                .child(menu::panel(&m, st, close, max_h, cx));
            let panel = if closing {
                motion::exit(
                    panel,
                    ElementId::NamedInteger("menu-out".into(), m.serial),
                    motion::From::Above(4.0),
                    motion::EXIT_FAST,
                )
            } else {
                motion::enter(
                    panel,
                    ElementId::NamedInteger("menu-in".into(), m.serial),
                    st.animations,
                    motion::From::Above(4.0),
                    motion::FAST,
                    Duration::ZERO,
                )
            };
            let positioned = deferred(
                anchored()
                    .position(m.at)
                    .anchor(if m.align_right {
                        gpui::Corner::TopRight
                    } else {
                        gpui::Corner::TopLeft
                    })
                    .snap_to_window_with_margin(px(8.0))
                    .child(panel),
            )
            .with_priority(1);
            let mut layer = div().id("menu-layer").absolute().inset_0().occlude();
            if !closing {
                // A click anywhere else closes the menu (and doesn't reach what's under it).
                layer =
                    layer
                        .key_context(OVERLAY)
                        .track_focus(&self.overlay_focus)
                        .on_action(cx.listener(|ws, _: &CloseOverlay, window, cx| {
                            ws.close_overlay(window, cx)
                        }))
                        .on_key_down(cx.listener(|ws, e: &gpui::KeyDownEvent, window, cx| {
                            ws.menu_key(&e.keystroke.key, window, cx)
                        }))
                        // The pointer takes over from the arrow keys.
                        .on_mouse_move(cx.listener(|ws, e: &gpui::MouseMoveEvent, window, cx| {
                            // Along the menu bar, the menu under the pointer opens.
                            ws.bar_hover(e.position, window, cx);
                            if let Some(m) = ws.menu.as_mut().filter(|m| m.hi.is_some()) {
                                m.hi = None;
                                cx.notify();
                            }
                        }))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|ws, e: &MouseDownEvent, window, cx| {
                                if !ws.bar_press(e.position, window, cx) {
                                    ws.close_menu(window, cx)
                                }
                            }),
                        )
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(|ws, _, window, cx| ws.close_menu(window, cx)),
                        );
            }
            out.push(layer.child(positioned).into_any_element());
        }
        out.extend(self.lookup_card(st, window, cx));
        // Above Settings: About's View update opens it from there.
        out.extend(self.update_dialog(st, cx));
        out.extend(toast);
        out
    }
}

impl Workspace {
    /// The page menu's first items for what was right-clicked: a Mermaid
    /// diagram (open, expand, copy, save, its source) or an image file.
    fn media_items(
        &mut self,
        reader: &Entity<Reader>,
        target: crate::reader::MenuTarget,
        cx: &mut Context<Self>,
    ) -> Vec<MenuItem> {
        use crate::reader::MenuTarget;
        let ws = cx.weak_entity();
        match target {
            MenuTarget::Diagram {
                src,
                ix,
                key,
                title,
                expanded,
            } => vec![
                MenuItem::new("Open larger", {
                    let (reader, src) = (reader.clone(), src.clone());
                    move |window: &mut Window, cx: &mut App| {
                        reader.update(cx, |r, cx| r.open_diagram_at(&src, ix, window, cx))
                    }
                })
                .icon("expand"),
                MenuItem::new(
                    if expanded {
                        "Back to the column"
                    } else {
                        "Expand to the window's width"
                    },
                    {
                        let reader = reader.clone();
                        move |_, cx: &mut App| reader.update(cx, |r, cx| r.toggle_diagram(key, cx))
                    },
                )
                .icon(if expanded { "collapse" } else { "fit-width" }),
                MenuItem::Separator,
                MenuItem::new("Copy image", {
                    let (reader, src) = (reader.clone(), src.clone());
                    move |_, cx: &mut App| reader.update(cx, |r, cx| r.copy_diagram_image(&src, cx))
                })
                .icon("copy"),
                MenuItem::new("Copy Mermaid source", {
                    let src = src.clone();
                    move |_, cx: &mut App| {
                        cx.write_to_clipboard(ClipboardItem::new_string(src.clone()))
                    }
                })
                .icon("code"),
                MenuItem::new("Save diagram as…", {
                    let reader = reader.clone();
                    move |window: &mut Window, cx: &mut App| {
                        let _ = ws.update(cx, |ws, cx| {
                            ws.open_save_diagram(
                                reader.clone(),
                                src.clone(),
                                title.clone(),
                                window,
                                cx,
                            )
                        });
                    }
                })
                .icon("download"),
                MenuItem::Separator,
            ],
            MenuTarget::Picture { page, index } => vec![
                MenuItem::new("View picture", {
                    let reader = reader.clone();
                    move |window: &mut Window, cx: &mut App| {
                        reader.update(cx, |r, cx| r.open_picture(page, index, window, cx))
                    }
                })
                .icon("expand")
                .pref("picture-view"),
                MenuItem::new("Copy picture", {
                    let reader = reader.clone();
                    move |_, cx: &mut App| {
                        reader.update(cx, |r, cx| r.copy_picture(page, index, cx))
                    }
                })
                .icon("copy")
                .pref("picture-copy"),
                MenuItem::new("Save picture as…", {
                    let reader = reader.clone();
                    move |_: &mut Window, cx: &mut App| {
                        let _ = ws.update(cx, |ws, cx| {
                            ws.save_picture(reader.clone(), page, index, cx)
                        });
                    }
                })
                .icon("download")
                .pref("picture-save"),
                MenuItem::Separator,
            ],
            MenuTarget::Image(path) => vec![
                MenuItem::new("Copy image", {
                    let (reader, path) = (reader.clone(), path.clone());
                    move |_, cx: &mut App| {
                        reader.update(cx, |r, cx| r.copy_image_file(path.clone(), cx))
                    }
                })
                .icon("copy"),
                MenuItem::new("Save image as…", {
                    let path = path.clone();
                    move |_: &mut Window, cx: &mut App| {
                        let _ = ws.update(cx, |ws, cx| ws.save_image_copy(path.clone(), cx));
                    }
                })
                .icon("download"),
                MenuItem::new("Open image", {
                    let path = path.clone();
                    move |_, cx: &mut App| cx.open_with_system(&path)
                })
                .icon("external"),
                {
                    let text = path.display().to_string();
                    MenuItem::new("Copy image path", move |_, cx: &mut App| {
                        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()))
                    })
                    .icon("link")
                },
                MenuItem::Separator,
            ],
            // A link out of the document: copy it, as is or as Markdown, or
            // open it as a click would (only the schemes a click opens).
            MenuTarget::Link { uri, text } => {
                let opens = crate::reader::opens_uri(&uri);
                let mail = uri.to_ascii_lowercase().starts_with("mailto:");
                let shown = uri.trim().to_string();
                let markdown = crate::cite::markdown_link(&text, &uri);
                vec![
                    MenuItem::new(
                        if mail {
                            "Open in mail app"
                        } else {
                            "Open link"
                        },
                        {
                            let uri = uri.clone();
                            move |_, cx: &mut App| cx.open_url(&uri)
                        },
                    )
                    .icon("external")
                    .disabled(!opens),
                    MenuItem::new(
                        if mail {
                            "Copy email address"
                        } else {
                            "Copy link"
                        },
                        move |_, cx: &mut App| {
                            let text = match shown.split_once(':') {
                                Some((s, addr)) if s.eq_ignore_ascii_case("mailto") => {
                                    addr.split('?').next().unwrap_or(addr).to_string()
                                }
                                _ => shown.clone(),
                            };
                            cx.write_to_clipboard(ClipboardItem::new_string(text))
                        },
                    )
                    .icon("link"),
                    MenuItem::new("Copy as Markdown link", move |_, cx: &mut App| {
                        cx.write_to_clipboard(ClipboardItem::new_string(markdown.clone()))
                    })
                    .icon("markdown"),
                    MenuItem::Separator,
                ]
            }
        }
    }
}

/// `path` to the clipboard, as text.
fn copy_path(path: &Path, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(path.display().to_string()))
}

/// `path` selected in the file manager (Explorer, Finder, or the folder).
fn reveal_in_folder(path: PathBuf, cx: &mut App) {
    cx.background_spawn(async move {
        if let Err(e) = kitab_os::reveal_in_folder(&path) {
            log::warn!("could not open the file manager: {e}");
        }
    })
    .detach();
}

fn file_item_copy(path: &Path) -> MenuItem {
    let path = path.to_path_buf();
    MenuItem::new("Copy file path", move |_, cx: &mut App| {
        copy_path(&path, cx)
    })
    .icon("copy")
    .pref("copy-path")
}

fn file_item_reveal(path: &Path) -> MenuItem {
    let path = path.to_path_buf();
    MenuItem::new(
        if cfg!(target_os = "macos") {
            "Show in Finder"
        } else {
            "Show in folder"
        },
        move |_, cx: &mut App| reveal_in_folder(path.clone(), cx),
    )
    .icon("folder-open")
    .pref("reveal")
}

/// The tab's icon for a file's format (PDF, Markdown, books, comics, text, XPS).
/// A document's icon by its format (tabs, Settings › File types).
pub(crate) fn format_icon(path: &std::path::Path) -> &'static str {
    tab_icon_for(path)
}

/// A tab's unsaved mark: a dot in its close button's place, gone while the
/// pointer is over the tab (`group`), when the close button shows instead.
fn unsaved_dot(group: &'static str, st: &Style) -> gpui::Div {
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .group_hover(group, |d| d.invisible())
        .child(
            div()
                .size(px(8.0))
                .rounded_full()
                .bg(st.c(|c| c.text).opacity(0.75)),
        )
}

fn tab_icon_for(path: &std::path::Path) -> &'static str {
    use kitab_core::Format;
    // Data files by name: `.env` has no extension as far as Path is concerned.
    if crate::reader::code_lang(path).is_some()
        && let Some(kind) = crate::reader::kinds::file_kind(path)
    {
        return kind.icon;
    }
    let format = path
        .extension()
        .and_then(|e| e.to_str())
        .and_then(Format::from_extension);
    match format {
        Some(Format::Pdf) => "pdf",
        Some(Format::Markdown) => "markdown",
        Some(Format::AsciiDoc) => "asciidoc",
        Some(Format::Epub | Format::Mobi | Format::Fb2) => "book",
        Some(Format::Cbz | Format::Cbr | Format::Cb7) => "image",
        Some(Format::Txt) => "text",
        Some(Format::Xps | Format::Djvu) => "pages",
        _ => "file",
    }
}

/// The computer's fonts by family name, sorted, without the system's hidden
/// ones (".SF NS…"). Asked for only when a font list opens.
fn font_names(cx: &App) -> Vec<String> {
    let mut names: Vec<String> = cx
        .text_system()
        .all_font_names()
        .into_iter()
        .filter(|n| !n.starts_with('.') && !n.trim().is_empty())
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    names.truncate(1000);
    names
}

#[cfg(test)]
mod tab_icon_tests {
    #[test]
    fn each_format_has_its_icon() {
        let icon = |p: &str| super::tab_icon_for(std::path::Path::new(p));
        assert_eq!(icon("a.pdf"), "pdf");
        // A plain archive opens as a comic (GitHub #7).
        assert_eq!(icon("a.zip"), "image");
        assert_eq!(icon("a.docx"), "file");
        assert_eq!(icon("a.MD"), "markdown");
        assert_eq!(icon("a.adoc"), "asciidoc");
        assert_eq!(icon("package.json"), "braces");
        assert_eq!(icon(".env"), "lock");
        assert_eq!(icon("php.ini"), "settings");
        assert_eq!(icon("server.log"), "log");
        assert_eq!(icon("Cargo.toml"), "settings");
        assert_eq!(icon(".gitignore"), "eye-off");
        assert_eq!(icon("data.csv"), "table");
        assert_eq!(icon("events.jsonl"), "braces");
        assert_eq!(icon("notes.txt"), "text");
        assert_eq!(icon("a.epub"), "book");
        assert_eq!(icon("a.fb2"), "book");
        assert_eq!(icon("a.mobi"), "book");
        assert_eq!(icon("a.cbz"), "image");
        assert_eq!(icon("a.cbr"), "image");
        assert_eq!(icon("a.cb7"), "image");
        assert_eq!(icon("a.djvu"), "pages");
        assert_eq!(icon("a.txt"), "text");
        assert_eq!(icon("a.xps"), "pages");
    }
}

/// The most tabs that can be pinned: more would crowd out the strip.
const MAX_PINNED: usize = 3;
/// A pinned tab's width: its icon and the start of its title.
const PIN_TAB_W: f32 = 120.0;

/// Where the tab at `a` is after the tab at `from` moved to `to`.
fn moved_index(a: usize, from: usize, to: usize) -> usize {
    if a == from {
        to
    } else if from < a && a <= to {
        a - 1
    } else if to <= a && a < from {
        a + 1
    } else {
        a
    }
}

#[cfg(test)]
mod pin_tests {
    use super::moved_index;

    #[test]
    fn the_ringed_entry_is_the_last_at_or_before_the_page() {
        use super::toc_active;
        let at = |p| (p, None);
        let pages = [0, 4, 9].map(|p| Some((p, None)));
        let pages = [pages[0], None, pages[1], pages[2]];
        assert_eq!(toc_active(&pages, at(0)), Some(0));
        assert_eq!(toc_active(&pages, at(3)), Some(0));
        assert_eq!(toc_active(&pages, at(4)), Some(2));
        assert_eq!(toc_active(&pages, at(50)), Some(3));
        assert_eq!(toc_active(&[None, Some((2, None))], at(1)), None);
        assert_eq!(toc_active(&[], at(1)), None);
    }

    #[test]
    fn a_page_of_chapters_lights_the_first_until_scrolled_past() {
        use super::toc_active;
        // Chapter 1 on page 2; chapters 2, 3 and 4 down page 5.
        let toc = [
            Some((2, Some(80.0))),
            Some((5, Some(100.0))),
            Some((5, Some(300.0))),
            Some((5, Some(500.0))),
        ];
        // Page 5's top in view: its first chapter, not its last (#73).
        assert_eq!(toc_active(&toc, (5, None)), Some(1));
        // Scrolled down page 5: the last heading above the top of the view.
        assert_eq!(toc_active(&toc, (5, Some(320.0))), Some(2));
        assert_eq!(toc_active(&toc, (5, Some(90.0))), Some(0));
        assert_eq!(toc_active(&toc, (6, None)), Some(3));
        // No spots known: the page's first entry, all the way down it.
        let flat = [Some((5, None)), Some((5, None)), Some((5, None))];
        assert_eq!(toc_active(&flat, (5, None)), Some(0));
        assert_eq!(toc_active(&flat, (5, Some(400.0))), Some(0));
    }

    #[test]
    fn a_row_keeps_its_entry_but_not_the_entries_under_it() {
        use kitab_core::OutlineItem;
        let leaf = |t: &str| OutlineItem {
            title: t.into(),
            page: Some(3),
            y: None,
            uri: None,
            open: false,
            children: Vec::new(),
        };
        let it = OutlineItem {
            title: "Part".into(),
            page: Some(1),
            y: None,
            uri: Some("u".into()),
            open: true,
            children: vec![leaf("a"), leaf("b")],
        };
        let row = super::shallow(&it);
        assert_eq!(
            (row.title.as_str(), row.page, row.uri.as_deref(), row.open),
            ("Part", Some(1), Some("u"), true)
        );
        assert!(row.children.is_empty());
    }

    #[test]
    fn moving_a_tab_keeps_the_others_in_order() {
        // [A B C D]: C (2) pinned to the front (0) gives [C A B D].
        assert_eq!(moved_index(2, 2, 0), 0);
        assert_eq!(moved_index(0, 2, 0), 1);
        assert_eq!(moved_index(1, 2, 0), 2);
        assert_eq!(moved_index(3, 2, 0), 3);
        // [C A B D]: C (0) to place 1 gives [A C B D].
        assert_eq!(moved_index(0, 0, 1), 1);
        assert_eq!(moved_index(1, 0, 1), 0);
        assert_eq!(moved_index(2, 0, 1), 2);
    }
}

#[cfg(test)]
mod toc_stagger_tests {
    use super::toc_stagger_first;

    #[test]
    fn the_stagger_counts_from_one_row_for_a_whole_opening() {
        // GitHub #77: opened with row 0 at the top, then scrolled quickly.
        let mut from = (0, 0);
        assert_eq!(toc_stagger_first(&mut from, 1, 0), 0);
        // Row 5 now first in view: its delay must not drop to nothing.
        assert_eq!(toc_stagger_first(&mut from, 1, 5), 0);
        assert_eq!(
            crate::motion::stagger(5 - toc_stagger_first(&mut from, 1, 40)),
            crate::motion::stagger(5)
        );
        // Opened again further down: counted from there.
        assert_eq!(toc_stagger_first(&mut from, 2, 40), 40);
    }
}
