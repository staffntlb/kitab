# Changelog

All notable changes to Kitab Reader are documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- **Links from one PDF to another open it**: a link to a file beside the PDF (relative, such as `other.pdf` or `../notes/b.pdf`, or a full path) opens that file in a new tab, at the page the link names. Its tooltip says which file. A link to a file on another computer's shared folder is never followed.

## [1.50.1] - 2026-12-17

Smoother scrolling, a scroll bar that keeps its size in Markdown and on Home, double-click and drag to select word by word, and a Microsoft Store package for Windows on Arm.

Closes GitHub #89.

### Added
- **Windows on Arm in the Microsoft Store**: a native ARM64 package beside the x64 one, so Snapdragon and other Arm PCs run Kitab without emulation, with Explorer's Kitab thumbnails and right-click tools. (The MuPDF build gains ARM64 support backported from mupdf-rs#277; x64 builds as before.)

### Fixed
- **Smooth scrolling flows instead of pulsing on a fast turn of the wheel**: each notch used to jump the speed back up, so a quick run of the wheel moved in spurts. Now a notch adds to how far the page goes and the speed picks up and eases off smoothly. One notch takes as long as before.
- **Double-click a word and drag to select word by word** (GitHub #89), either way, in PDFs, books, Markdown and the Markdown editor. Triple-click and drag selects whole lines (whole paragraphs in Markdown).
- **The scroll bar keeps its size in Markdown, AsciiDoc and on Home**: parts not yet laid out are estimated from those that are, instead of counted as empty, so the thumb no longer shrinks and jumps as you scroll, and dragging it lands where you'd expect.
- **Two Settings descriptions (the menu bar and how comics are sized) show in every language again**: their translations had kept the English from before 1.50.0.

## [1.50.0] - 2026-12-16

Text files open in an editor of their own, a right-click menu you can trim to what you use, pictures you can view on their own, pages that fill the window, comics read as series from one card on Home, a sidebar you can resize, and picking several books at once.

Closes GitHub #79, #80, #81, #82, #83, #84, #85, #86, #87 and #88.

### Added
- **Text and data files open in an editor** (GitHub #88): .txt, .json, .csv, .log, .ini, .env, .srt and more, including files with an unknown extension or none, when what's inside is text. Line numbers, find, go to line (Ctrl+G), folding for JSON, and Save. A file that grows on disk (a log) reloads by itself.
- **JSON that won't parse says why** (GitHub #88): "a comma is missing", "an extra comma", "use double quotes, not single", "a closing } is missing" and more, in red, with the line marked and the spot underlined. Saving still works, and comments and trailing commas are allowed.
- **A right-click menu you can trim** (Settings › Right-click menu): a switch for every row, all on by default, with filters by kind of file. "Customize this menu…" at the foot of a menu goes straight there. Rows that only work on PDFs are hidden on other files.
- **Right-click rows for each kind of file**: JSON Format, Minify, Copy path to here and Go to the error; CSV and TSV Copy as Markdown table and Open in spreadsheet app; logs Follow the end and Next error; Comment or uncomment line in config files; .env Copy keys only; subtitles Copy text without timings; Reload from disk and Open with default app for every text file. Edit on Markdown and .txt books, Sign and Password on PDFs, Next chapter and Chapters on comics.
- **Resize the sidebar**: drag its right edge, from 200 to 480 px and never more than half the window; double-click the edge for the usual 260 px. Kitab keeps the width. When it is narrow, the pane title goes first, then pane buttons fold into a ⋯ menu; the pane on show always stays.
- **View picture** (GitHub #81): right-click a picture in an EPUB or any other book, or a figure in a PDF, to see it on its own at full resolution, where the wheel zooms and a drag moves it. Copy picture and Save picture as… sit beside it.
- **Fit page fills the window** (Settings › Reading › Turning pages, off by default, GitHub #80): at Fit page, each page fills the window's height with nothing of the next page showing, so each turn shows one whole page.
- **Comics as one card on Home** (GitHub #86): Recent and Continue reading show a series once, with its first chapter's cover. The sidebar's new Chapters pane lists every chapter and opens one in the same tab.
- **Pick several books on Home** (GitHub #84): Ctrl+click, Shift+click or a card's Select, then favourite, finish, file, remove or bin them all at once.
- **A menu button instead of the menu bar** (Settings › Appearance › Menu bar: Off, Row or Button, GitHub #83): Button puts one menu button before Home that unfolds File to Help.
- **A reading page colour of its own** (GitHub #82): a theme can give books, Markdown and reflowed pages their own page colour, apart from the window around them. The built-in themes keep things as they were.
- **Export as images…** for PDFs (File menu, the page menu, Ctrl+K, and Kitab's right-click tools in File Explorer, Finder and Linux file managers): each page becomes a PNG or JPEG in a new folder. Pick the pages in a grid of previews or type them ("1-5, 8"), at Original, 300, 150 or 96 dpi. Exporting shows a progress bar.
- **Save page as image…** on the page menu, at the resolution the page was scanned at.

### Changed
- **Comics open at Fit page** instead of a large zoom (GitHub #87); webtoon strips still fill the width.
- **The end of a comic chapter says what comes next** (GitHub #85): pushing past the last page shows "Keep scrolling for the next chapter" with a bar that fills, and a firmer push opens it.
- **Text size is a full-width − size + stepper**, and the Typeface choices fill the panel.
- **Contents, Bookmarks and Chapters rows show the hand pointer.**
- **Pages exported as PNG are about an eighth smaller** (no transparency layer).

### Fixed
- **Dragging the scroll bar keeps working when the pointer leaves the window**, and ends wherever the button is let go (GitHub #79).
- **Pointing at a picture shows the arrow, and pressing on one no longer starts a text selection** (GitHub #81).
- **Kitab's right-click tools in File Explorer open their window** while Kitab is still putting back the last session's tabs, instead of giving up with "The document isn't open yet."
- **A recovered draft of a data file reopens in its own editor**, not the Markdown one.

## [1.40.0] - 2026-12-14

A magnifier for presenting, a sidebar that slides out when you point at it, richer right-click menus with Copy as Markdown and notes, documents that reopen the way you left them, comics that go straight on to the next chapter, and Kitab in Italian.

### Added
- **A magnifier while presenting** (GitHub #8): hold Z or the middle mouse button to magnify the page around the pointer; a quick tap keeps it on until the next tap. The mouse wheel sets how far it zooms (1.5×, 2×, 3× or 4×), and that is kept for the next presentation.
- **The sidebar slides out when you point at it** (Settings › Appearance › Sidebar, off by default, GitHub #62). With the sidebar closed, rest the pointer on its button or on the window's left edge and it slides over the page, without moving it, until you move away. Click the button to keep it open; Esc puts it away.
- **Fold all and Unfold all** for the Contents list, in its right-click menu, the Document menu and the command palette (GitHub #78).
- **Right-click menus on links**: copy the link, or copy it as Markdown. The link preview card can copy the reference, or where the link goes (title and page).
- **Copy as Markdown** for selected text keeps headings (guessed from the type size in a PDF), lists, bold, italic and code.
- **Notes from the right-click menu**: Add a note pins one at the end of the selection; Add a note here pins one where you clicked.
- **Document info** (page menu, tab menu, File menu, command palette): title, author, format, pages, paper size, file size, security and location, plus the file's subject, keywords, creating apps and dates. Copy puts every row on the clipboard.
- **Click the page edges** (Settings › Reading, off until turned on): a click on the left or right third of the pages turns the page, one in the middle shows or hides everything around the page.
- **A comic chapter goes straight on to the next chapter**, across season folders, and Home's Series shelf shows one card per series (GitHub #60).
- **Space around the pages** for books (Settings › Reading › Books): None, Hairline, Small or Normal. At None the pages fill the window (GitHub #71).
- **Hide the corner buttons** in Focus mode (Settings › Appearance › Focus mode): Contents and Exit focus mode, bottom right. F11, Ctrl+B and the top edge still work (GitHub #66).
- **Kitab in Italian** (Settings › Appearance › Language), translated by M0Rf30 (GitHub #74).

### Changed
- **A document opens in the view mode it was last read in** (single page, two pages or book view, GitHub #68). Settings › Reading › New documents open in picks it for a document opened for the first time. The library gains reading_state.spread (migration 0007).
- **The Look up card shows a scroll bar** when its text is longer than the card, following Settings › Appearance › Scroll bar.
- **Middle-click autoscroll** speeds up all the way to the window's edge.

### Fixed
- **Reopening the sidebar and scrolling the Contents quickly right away could close Kitab** (GitHub #77). A row's slide-in animation changed partway through; it now stays the same for as long as the sidebar is open.
- **In Two pages and Book view, a page drawn as a two-page spread stands alone**, and the pairs carry on after it (GitHub #69).
- **Esc while presenting** clears a typed page number or the magnifier first, and ends the presentation only after that.
- **Markdown: a blocked remote image's placeholder** fits its text and sits centred in a centred block, instead of spilling out of its box.

## [1.30.3] - 2026-12-10

The quick dock no longer flickers while you read, and it can now fade to see-through instead of hiding.

### Fixed
- **The dock no longer comes and goes on its own** with the pointer resting over the page. With the dock set to go away while reading, it started to leave every couple of seconds and came straight back, because the window reported a pointer movement each time the dock changed under a still pointer. Only a real movement (or a key) brings it back now.

### Changed
- **The dock while reading** (Settings › Appearance › Quick dock) is a choice of Stay, Fade or Hide, in place of the old switch. Fade turns the dock see-through and leaves it there to click; Hide takes it away, as the old switch did. A switch that was on becomes Hide.

## [1.30.2] - 2026-12-09

Selecting text stays in the column you drag in, right-to-left and rotated text select where you point, the tab bar no longer flickers, and Settings shows a scroll bar.

### Fixed
- **Dragging a selection down a column stays in that column** (PDF, EPUB, FB2, XPS, text). On pages with two or more columns, a sidebar or margin notes, the selection could jump across the page to the next column whenever the pointer passed between two lines. This came in with 1.30.1's fix for tables, which still select in the cell under the pointer.
- **Past the end of a paragraph's short last line**, a selection ends at that line instead of one further up.
- **Right-to-left text** (Arabic, Hebrew) selects from the right, and accents and vowel marks stay with their letter.
- **Text set down or up the page** (rotated table headers, labels along a margin) selects at the letter under the pointer, not from the first letter.
- **The tab bar no longer flickers** on some display scales (such as 150 %) when you move the pointer over the sidebar, the dock or the scroll bar. The arrows and the All tabs menu came and went with every redraw.

### Changed
- **Settings and the Shortcuts list show a scroll bar**, like the reader's: it widens under the pointer, you can drag it, and a click on the track jumps there.

## [1.30.1] - 2026-12-09

Selecting text in tables and columns of a PDF stays where you drag.

### Fixed
- **Selecting text in a table, a form or a page with two columns** (PDF, and tables in EPUB and FB2 books) selects in the cell or column under the pointer. Before, the first cell of the row won wherever you dragged, so selecting in one cell pulled in the cells before it and the highlight jumped as you moved.

## [1.30.0] - 2026-12-09

Presentation in two pages, your own page colour, smoother page colour switching, more control over the mouse wheel, and updates that install while File Explorer holds Kitab's files.

### Added
- **Presentation mode shows two pages** when the reader shows Two pages or Book view: side by side at one height, the cover on its own in Book view, a pair at a time (#64).
- **Custom page colour** (Settings › Reading › Page colour › Custom): pick Sepia, Cream, Sage, Mist or Slate, or type any hex colour. It is saved in settings.json as `page_colour_custom`, the measured contrast shows beside it, and on a dark paper the text turns light.
- **Wheel over the page track** (Settings › Reading › Smooth scrolling): As a dial, as before (up moves on), or Like the page (up goes back, the way the pages scroll).
- **Speed up on long scrolls** (Settings › Reading › Smooth scrolling, off by default): keep the mouse wheel turning for a few seconds and each notch moves further, up to three times as far.
- **The mouse wheel over the dock's zoom buttons zooms**: up zooms in, as Ctrl+wheel does over the page.

### Changed
- **The sidebar scrolls further per wheel notch** than the pages do, so long contents lists and page thumbnails are quicker to get through, and in a long document a notch on the page track moves about 1 % of its pages.
- **The scroll bar thumb widens** under the pointer and while you drag it.
- **Themes are grouped** under Light and Dark in Settings › Appearance.
- **Darker text is now Sharper text** (Settings › Reading). The setting in settings.json is still `darker_text`.

### Fixed
- **Updating no longer needs File Explorer or other file managers closed.** Explorer, the thumbnail host (COM Surrogate) and file managers such as RustyFiles keep Kitab's shell extension loaded, which stopped Setup from replacing it. Setup now moves the old one aside, and if an in-app update still fails, Kitab says so at the next start.
- **Book's own can be picked again** for Line spacing and Margins in Settings › Reading › Books (#63).
- **Switching the page colour keeps the text on screen.** The page stays in its old colours until the new ones are drawn, instead of flashing an empty sheet or a blurry preview (#65).

## [1.20.1] - 2026-12-07

Settings drop-downs look and open where you'd expect.

### Fixed
- **Settings drop-downs** (Language, Lookup language, fonts, voice) show their arrow at the right edge of the field, and every settings drop-down opens its menu under the field instead of where you clicked.
- **File icons** (Settings › File types): the icon preview and the note under it are centred.

## [1.20.0] - 2026-12-07

Your own themes; callouts, wikilinks and YouTube video cards in Markdown; new reading settings; and fixes for updates, blurry pages and flicker in two-page view.

### Added
- **Support Kitab** in Settings › About: a link to Kitab's Patreon, which helps pay for code signing and app store fees.
- **Scroll distance** (Settings › Reading › Smooth scrolling): how far a notch of the mouse wheel moves the pages, from Shorter to Long (#56).
- **Shift+I switches the page colour** of a PDF, comic, DjVu or XPS file between the colours the file has and the page colour chosen in Settings › Reading (Dark until you choose another). It is in the View menu and the command palette too (#55).
- **Gap between pages for comics** (Settings › Reading › Comics): None, Hairline, Small, Normal or Wide. With None or Hairline the pages lose their rounded corners and shadow, so a webtoon reads as one strip (#59).
- **Callouts in Markdown**: Obsidian's and GitHub's `> [!note]`, `> [!tip] A title`, `> [!warning]` and the rest are drawn as tinted boxes with an icon and a title. Folding ones (`[!faq]-`) are shown open.
- **YouTube videos as video cards**: a YouTube link on a line of its own, a picture of one, or an `<iframe>` embed shows as a player-style card that plays it in your browser, from its start time. Nothing is loaded from YouTube while you read.
- **Wikilinks**: `[[Note]]`, `[[Note#Heading|its text]]` and `![[picture.png]]` work, and a note or picture that isn't next to the file is found by name in the vault (the nearest folder above with `.obsidian`, else the note's folder and those below it).
- **Your own themes** (Settings › Appearance): JSON files in the `themes` folder of Kitab's data folder show after the built-in themes, and any colour a file leaves out comes from a built-in theme. Open folder makes the folder with a sample to copy, Reload reads it again, and a file with a mistake is named with what's wrong instead of being loaded. [docs/THEMES.md](docs/THEMES.md) describes the file.

### Changed
- **Focus mode hides the pointer and the corner buttons** after two seconds without moving the mouse; moving it brings them back (#54).

### Fixed
- **Turning off automatic updates, or skipping a version, lets the update go.** An update Kitab downloaded by itself is no longer installed when you quit once you've turned Install updates automatically off or skipped that version: it goes back to being offered. Skip works while an update downloads or waits for a restart too (#49, #50).
- **No permission prompt at every quit after refusing an update** on an installed Windows build: an automatic install that didn't go in isn't tried by itself again. Install from the update pill still installs it (#52).
- **The portable Windows build updates even while a DLL is in use**: files Windows holds are moved aside first, and if an update still can't replace every file, Kitab says so at the next start and offers it again (#51).
- **Linux: only an AppImage updates itself.** Kitab checks that it is really running from the AppImage before replacing it, so a build run some other way with `APPIMAGE` set leaves it alone (#48).
- **Pages are sharp at every zoom.** The rendered page now matches its box to the pixel, so Fit page and in-between zoom levels no longer show a slightly stretched, soft page (#42).
- **No flicker in two-page view.** With two pages on screen, Kitab kept fewer rendered pages than it needed and drew them again and again, so a page flashed blank, then soft, then sharp (#58).

## [1.15.0] - 2026-12-06

File icon styles: seven looks for the files Kitab opens, and the mouse wheel turns the dock's page track.

### Added
- **File icon styles** (Settings › File types › File icons): pick how PDFs, books and the other files Kitab opens look in File Explorer or your file manager: Classic, Modern, Dark, Dark modern or Outline, all shaped like a page, or Tile (a rounded square with the label, like an app icon) and Glyph (the square with a symbol for the kind of file: a book, braces, a table). A drop-down shows each style's icons, and the change applies at once to the file types Kitab is set up for. On Linux, Kitab puts the icons in your icon theme, so AppImage and tarball installs get document icons too. The Microsoft Store, Mac and Flatpak versions keep Classic: their icons are part of the package.
- **The mouse wheel turns the page track** in the dock like a slider: up moves on a page a notch (a screen in Markdown), down goes back.

### Changed
- **Document icons say what the file is at every size.** The ribbon on Classic icons is in the format's colour instead of Kitab amber (the yellow didn't read as a PDF), and at 16 and 24 px each icon has its own simpler drawing with the format written as large as it fits (EPUB is EPB at 16 px).

## [1.14.0] - 2026-12-06

Change any keyboard shortcut in Settings › Shortcuts.

### Added
- **Change any shortcut in Settings › Shortcuts**: search the commands, pick one, then Add another key and press it, or Remove a key. A key another command already uses shows which one, with Swap or Cancel; Reset puts a command's default keys back, and All / Changed shows only what you've changed. Commands with no key yet can get one. Changes apply at once and are saved in keymap.json, which you can still edit by hand.

### Fixed
- **keymap.json saved with a byte-order mark** (as some Windows editors do) is read instead of refused as not valid JSON.

## [1.13.0] - 2026-12-06

A Darker text setting for PDFs, and sharper pages at zooms such as 105 %.

### Added
- **Darker text** (Settings › Reading, off by default): darkens the soft edges of letters in PDFs and XPS so thin or light text reads crisper, much as Adobe's and Edge's PDF views draw it. Paper stays white; pictures on the page come out a little darker. Comics, DjVu and pictures are left as they are.

### Fixed
- **Pages are drawn pixel for pixel at every zoom**: at some zoom levels (105 %, for one) a page was stretched by one pixel to fit its box, which softened it slightly. It now lands exactly as rendered.

## [1.12.0] - 2026-12-06

Custom zoom, shortcuts for Copy file path and Show in folder, and a Focus mode that fills the whole screen.

### Added
- **Custom zoom** (issue #47): View › Custom zoom…, the page's right-click menu, the command palette or Ctrl+Shift+Y open a small dialog. Type a zoom from 10 % to 640 %, or pick 50, 75, 100, 125, 150, 200 or 400 %. SumatraPDF users can put it on Ctrl+Y in keymap.json.
- **Shortcuts for Copy file path and Show in folder** (issue #43): Shift+Alt+C and Shift+Alt+R, also in the File menu and the command palette. As actions (`CopyFilePath`, `ShowInFolder`) they can be bound to other keys in keymap.json.

### Changed
- **Focus mode fills the whole screen** (issue #46): F11 now covers the taskbar too, as it does in a browser, and leaving it puts the window back. Turn it off in Settings › Reading › Focus mode › Fill the whole screen.

### Fixed
- **Full screen hides the Windows taskbar**: in Focus mode and in presentation mode (F5), the taskbar stayed on top of the full-screen window on Windows 11. It now goes under the window, and comes back when you leave.

## [1.11.1] - 2026-12-03

### Fixed
- **The Sidebar button shows when the sidebar is open**: it takes the accent colour while the sidebar is open, like Fit page and the other toggles, so you can tell at a glance whether it is open.
- **The contents list lights the heading you went to**: in Markdown, clicking a title in the contents lit a later one (going to Code lit Images). The list now follows the heading at the top of the view.

## [1.11.0] - 2026-12-02

Mermaid diagrams in Markdown can now be zoomed, moved, opened larger, copied and saved (issue #41).

### Added
- **Diagram controls**: hovering a Mermaid diagram shows a small toolbar: zoom out and in with the size in %, Expand to the window's width, Open larger, Copy image and Save. Zooming from the toolbar expands the diagram to the reader's width first.
- **Expanded diagrams**: an expanded diagram leaves the text column for the reader's width, with its own header (zoom, Fit, Open larger, Copy, Save, Back to the column). Drag it to move it. The mouse wheel still scrolls the page, and Ctrl+wheel still zooms the whole app.
- **Open larger**: a diagram fills a lightbox over the reader, with zoom (− % +), Fit and 1:1 in its toolbar. The wheel zooms around the pointer (a touchpad's two-finger scroll moves it, a pinch zooms), the left or middle mouse button drags it, a double-click switches between fitted and 100 %, and + − 0 1, the arrow keys and Esc work. Zoom runs from 10 % to 800 %, and the diagram is drawn again sharp at the zoom you stop at.
- **Save diagram**: as PNG (1×, 2× or 4×) or SVG, in the theme's colours or Light (dark lines on white, for documents), on its background or transparent. The file is named after the document and the heading the diagram sits under.
- **Copy image**: puts the diagram on the clipboard as a 2× picture in the theme's colours.
- **Right-click on a diagram or an image**: the page menu gains Open larger, Expand, Copy image, Copy Mermaid source and Save diagram as… for a diagram; Copy image, Save image as…, Open image and Copy image path for a picture.

### Fixed
- **Copied images paste everywhere on Windows**: Kitab now puts copied pictures on the clipboard as a bitmap too, so Paint, Teams, Office and the clipboard history can paste them.

## [1.10.3] - 2026-12-02

### Fixed
- **The editor's text stays clear of its scroll bar**: in the editor beside the preview (Markdown, AsciiDoc, MDX) and in text and data files, long lines now stop before the vertical scroll bar instead of running under it.

### Changed
- **Resize the editor and the preview**: drag the line between them to give either side more room (each keeps at least 240 pixels); double-click it to split them evenly again. The split holds for every tab until Kitab closes.

## [1.10.2] - 2026-12-02

### Fixed
- **Wide code blocks and tables**: the scroll bar pinned to the bottom of the window can be dragged again, not only clicked, and it no longer shows together with the block's own bar.

## [1.10.1] - 2026-12-02

Kitab now installs its own updates: a new version downloads in the background, is checked against the release's checksums and goes in when you quit. The portable zip and the AppImage update themselves too; Scoop, Homebrew, the Microsoft Store and Flatpak keep their own way.

### Added
- **Updates install by themselves**: when the update check finds a newer version, Kitab downloads it in the background, checks it against the release's SHA-256 checksums and installs it when you quit (or press Restart to update). On by default; Settings › About › Install updates automatically turns it off. A version put off with Skip this version waits until you press Check now.
- **The portable zip updates itself**: on Windows, a portable Kitab now has Install too. The new files go into its folder when Kitab quits, and the `data` folder stays as it is. The Linux AppImage replaces itself the same way, under its old file name. Scoop and Homebrew copies never replace themselves (their package manager would lose track): they offer `scoop update kitab` or `brew upgrade --cask kitab` to copy, and a Homebrew copy is now recognised as one. The Microsoft Store and Flatpak versions still leave updates to the Store and Flatpak.

## [1.10.0] - 2026-12-01

Home's shelves sort the way you want, by title, file name or date, and cards can show file names. A collection made from a folder now keeps in step with it. And Settings › Advanced backs up your settings and library to one file, ready to restore after a reinstall or on a new computer.

### Added
- **Sort any shelf** ([#39](https://github.com/t21dev/kitab/issues/39)): All, Favourites, In progress, Finished and each collection have a sort button on the right of Home's shelf row: Recently opened, Title, File name, Recently added or Recently changed. Each shelf remembers its own; numbers sort as numbers ("Part 2" before "Part 10").
- **Show file names** (Settings › Home): cards on Home name each book by its file name instead of the title inside it, in Covers and List.
- **Collections that follow their folder** ([#38](https://github.com/t21dev/kitab/issues/38)): a collection made with + From folder, or given one with Add a folder…, keeps in step with it. New files join it and files gone from the folder leave it (the collection, never the library or the disk). Such collections wear a link on their chip. They sync a moment after start-up, and **Sync folders** on Home (or the collection's right-click menu) syncs them now. A folder on a drive that isn't connected is left alone. Stop following its folder ends it; the documents stay. Collections made from a folder before this version can follow it again with Add a folder….
- **Back up and restore** ([#40](https://github.com/t21dev/kitab/issues/40)), in Settings › Advanced › Backup: one `.zip` with your settings, shortcuts, library, collections, reading places, bookmarks, notes and trusted certificates (not the documents themselves). Restore checks the file and swaps it in the next time Kitab opens, keeping what it replaced in `before-restore/` in the data folder. A backup from another user folder (a new computer, a new user name) has its paths moved to this one.
- **A moved folder follows in one go**: after Locate… finds a missing book somewhere new, Kitab offers to update the other missing books that moved the same way (a drive with a new letter, a renamed folder), with their watched folders and collections.

## [1.9.0] - 2026-12-01

Kitab reads more than books and PDFs now. AsciiDoc and MDX open like Markdown; JSON, logs, settings files, `.env`, CSV, subtitles and two dozen other text formats open straight into an editor with syntax colours, folding, find and a minimap; and a `.txt` book turns into its text when you start typing. Every new type has its own document icon and its place in Settings › File types.

### Added

#### New document formats
- **AsciiDoc** (`.adoc`, `.asciidoc`) opens like Markdown, with the outline, find, print, read aloud, the editor beside a live preview, live reload and file-manager thumbnails. Kitab reads the document header (title, authors, revision), sections (with Asciidoctor's ids and `:sectnums:`), admonitions, tables (PSV, CSV and DSV, with `cols`, header rows and column spans), bullet, numbered, check and description lists with `+` continuations, listings with syntax colours, literal, quote, verse, sidebar, example and collapsible blocks, images, footnotes, links and cross references, `kbd:`, `btn:` and `menu:`, attributes and `ifdef`/`ifndef`/`ifeval`, STEM (LaTeX) math and Mermaid diagrams. `include::` shows as a link to the file and is never read, and AsciiDoc's raw HTML goes through the same allow-list as Markdown's.
- **MDX** (`.mdx`) opens like Markdown, with the outline, editor and live reload. Imports, exports and `{/* comments */}` are left out, the Markdown inside components shows as written, and a component with nothing inside (`<Chart />`) shows as its name. Nothing in the file runs.

#### Text and data files, in an editor
- **JSON, logs, settings files, `.env` and more open straight into an editor**, with no Edit button: line numbers, syntax colours, undo, Ctrl+S to save, find (Ctrl+F), a right-click menu (undo, redo, cut, copy, paste, select all, save, the file's path and folder) and a dot on the tab while something is unsaved.
- The formats, each named in the tab, the toolbar and the status bar ("TOML", "Git ignore list", "systemd service", "Subtitles"…) and coloured by what it is:
  - JSON and its relatives: `.json`, `.jsonc`, `.json5`, `.geojson`, `.webmanifest`, `.har`, `.code-workspace`, `.jsonl` and `.ndjson`, and `.babelrc`, `.eslintrc`, `.prettierrc` and the like;
  - settings: `.ini`, `.cfg`, `.conf`, `.toml`, `.properties`, `.editorconfig`, `.gitconfig`, `.gitmodules`, `.npmrc`; Linux `.desktop` files and systemd `.service`, `.timer`, `.socket` and `.mount` units; Windows `.inf`, `.url` and `.reg` files;
  - `.env` files (`.env`, `.env.local`, `prod.env`), logs, CSV and TSV (separators, numbers and quoted fields coloured), `.srt` and `.vtt` subtitles, `.gitignore`-style lists, and files with no extension such as `LICENSE`, `hosts` and `fstab`.
- **JSON folds**: objects and arrays fold and unfold from the arrows beside the line numbers (or Fold all from the right-click menu), and a note says where JSON stops being valid (it still saves as written).
- **A minimap** down the right edge shows the whole file in its colours, with a box around what's on screen: click or drag it to jump. A long file is drawn as a sample, so a 100,000-line log draws no more than a short one.
- **Logs follow the file**: a file being written to updates on its own while nothing in it is unsaved.
- **Its own font and size**: the dock's typography button and Settings › Reading › Text file font choose the typeface (until then, the code font) and the size; Ctrl+wheel, Ctrl+= and Ctrl+- make the text bigger or smaller.
- The sidebar and the dock's page slider, zoom and back/forward stay out of the way for these files, the status bar shows the caret's line and column, and the tab shows the whole file name (`settings.json`, `.env`).
- **Private by default**: these files are never added to Home or to folder scans, and `.env` files never get a thumbnail, in Kitab or in a file manager, so their secrets stay out of sight.
- **Edit a text file you're reading**: a `.txt` still opens as a book. Start typing (or press Ctrl+E) and it turns into its text, ready to edit near where you were reading; Back to book (or Esc) returns to the book at the same place, with your saved changes.

#### Everywhere
- **Document icons and file types for every new format**: AsciiDoc, MDX, JSON, JSON Lines, GeoJSON, logs, settings files, TOML, properties, `.env`, CSV, TSV, systemd units, `.desktop` entries, `.inf`, `.url` and `.reg` files, ignore lists and subtitles each have their own document icon and a row in Settings › File types. Kitab can be the app for AsciiDoc; for the text and data files it is offered under Open with, and never takes them over. The Microsoft Store package leaves out `.url`, `.reg` and `.inf`, which Windows keeps for itself.
- **Select all**: Ctrl+A (Cmd+A on a Mac), or Edit › Select all, selects all the text of a PDF, book, Markdown document or file being edited, and Ctrl+C then copies all of it (up to 5,000 pages), including Markdown not scrolled to yet.
- **Unsaved changes show on the tab** as a dot where its close button sits (the close button comes back under the pointer), for every kind of document: text and data files, Markdown and AsciiDoc being edited, filled-in PDF forms and removed annotations.

### Changed
- Edit › Edit Markdown is now Edit text, for Markdown, AsciiDoc and text files alike, and the editor's tooltips say "file" rather than "Markdown".
- Tables without a header row (common in AsciiDoc) draw and print without an empty first row.

### Fixed
- Editing Markdown on a Mac, Cmd+A, C, X, V, Z, Y and S work in the editor (they needed Ctrl).
- Ctrl+X and Ctrl+V reach the Markdown editor after a click on its toolbar.
- The dock's hide arrow, and its handle, work while a file is being edited.

## [1.8.3] - 2026-11-30

### Changed
- **Smoother scrolling**: the mouse wheel's glide keeps to your screen's refresh rate (60, 120, 144, 165 Hz and so on), so pages and Markdown move evenly instead of with a slight shake, and the first turn of the wheel no longer jumps further than the rest.
- **Middle-click scrolling** moves a little on every frame instead of in jumps of up to 60 pixels at an uneven beat, at the same speeds as before.
- **Tab bar:** the arrows for tabs hidden past an edge sit beside the tabs instead of over them, as plain chevrons that dim when there's nothing more that way, so pointing at one no longer lights up a tab. Settings › Appearance › Tabs › Show arrows when tabs don't fit hides them (on by default). The arrows and the mouse wheel over the tabs glide the row instead of jumping, and pinned tabs show a pin.
- The slider in the dock can be dragged as well as clicked, it has room at both ends, and the percentage beside it no longer makes the dock wider when it reaches 100 %.
- Form fields have a faint outline in your accent colour, so a form that draws no boxes of its own still shows where to fill in.

### Fixed
- Markdown editor: a click a few hundred lines down a file placed the caret on the line above the one clicked.

## [1.8.2] - 2026-11-30

### Changed
- **Tab bar:** when tabs are hidden past an edge, an arrow there brings them into view. Picking a tab that is already in full view no longer moves the row of tabs.
- **Look up:** a word with several Wikipedia meanings ("Preview may refer to:") lists them, grouped as on Wikipedia, rather than only that first line, whether the word was found by its exact title or by Wikipedia's search. Click a meaning to read its article in the card; the arrow at its top goes back to the list.
- Floating cards: Esc closes a card first, even while the find field has focus. Up and Down scroll the Look up card's text (the other page keys still go to the page), and the cards' buttons can be reached with Tab.
- The keyboard's row in menus, the menu bar and the command palette, and picked toggles (markup tools and sizes, print options), stand out more, in dark themes especially.
- Markdown editor: the caret's line stays clear of the sideways scroll bar at the bottom.
- Library search reads a new document's text only while no pages are being drawn, so it never slows scrolling just after a large document opens.
- Crash recovery no longer copies an edited Markdown file's text every three seconds while nothing has changed, and drawing pages, Markdown and pen strokes copies less on every frame.

## [1.8.1] - 2026-11-30

### Changed
- Scrolling with the contents list open is much lighter: the list draws only the entries in view, and is built again only when the highlighted entry changes, not on every page. Scrolling a large Markdown file or a long book with the sidebar open takes about half the CPU it did.
- **Link previews** open once Ctrl (Cmd on a Mac) has been held over a link for a moment, so Ctrl+C, Ctrl+F or Ctrl+wheel over a link no longer opens a card, and pointing at a link no longer takes focus from the find field.
- Floating cards: scrolling or zooming closes a link's preview or the Look up card, and only one is open at a time. Enter follows the card (Go there, Go to note, Open in browser). A footnote's card looks like a link's preview. Buttons on the cards look like buttons, and a long title shows in full on hover. The Look up card opens below the selected text rather than over it, a failed lookup has **Try again**, and the keys that move through a document (arrows, Page Up and Down, Space, Home, End) close the card and go on to the page.
- While **Private reading** is on, an icon in the title bar says so; click it to turn Private reading off. The command palette has Private reading on or off, and library search says documents opened meanwhile aren't added.
- The tab close button is a larger target, and on a narrow tab it no longer shows a square of a different shade.
- With animations off, a setting found by search is marked without fading.

### Fixed
- The Markdown editor's undo history kept a full copy of the file for every Backspace, Delete or Enter (up to 200 of them): in a 1 MB file, 200 Backspaces took about 200 MB. It now keeps only what changed, a few bytes each, and a key press no longer copies or rescans the whole file.
- The Markdown editor no longer jumps a whole screen when the caret moves past the bottom edge (Enter or Down on the last line in view); it scrolls just enough.
- A failed Markdown save showed in green and disappeared after three seconds. It now shows in red until the next edit or save.
- Pages no longer flash white before they are drawn in the Dark, Soft grey and theme page colours.
- The keyboard highlight in menus, the menu bar and the command palette is visible in dark themes.
- Graphics memory kept after use is freed: deep zoom's tiles in a hidden or closed tab (up to 128 MB a tab), Mermaid diagrams drawn at earlier zoom levels, and the page previews of Page tools and Combine once they close.
- Back to page N no longer covers the markup toolbar.
- Mac: shortcuts in Settings' descriptions say Cmd, not Ctrl.
- Markdown: a picture's file is looked for at most every two seconds and math is read once, not on every frame.

## [1.8.0] - 2026-11-30

### Added
- **Look up** selected text from the right-click menu: Wikipedia, Wiktionary, Google, DuckDuckGo, Bing, and translation with Google Translate or DeepL, each with its logo, opening in your browser ([#35](https://github.com/t21dev/kitab/issues/35), [#33](https://github.com/t21dev/kitab/issues/33)). Settings › Reading › Look up chooses which sites are listed, the language for Wikipedia, Wiktionary and translations (your computer's by default), or turns it off. Not offered where a document forbids copying its text.
- **Wikipedia and Wiktionary inside Kitab**: turn on Settings › Reading › Look up › Show Wikipedia and Wiktionary inside Kitab, and they open in a card beside the page instead of the browser: the article's summary, or the word's meanings, pronunciation and origin. While it loads, the card shows the shape of the text to come. Off by default, since Kitab then asks the wiki itself.
- Flatpak: network access, for the Wikipedia and Wiktionary card (and remote images you allow in a file).
- **Private reading**, in Settings › Reading: Kitab doesn't remember what you read. Tabs aren't reopened (it starts on Home), files you open stay out of Recent and the library, and no reading position, reading time or search index is saved. Bookmarks and highlights last until the file closes; in a PDF, Save writes highlights into the file, and Kitab asks before closing one with unsaved highlights. Off by default; turning it on explains all this first. History from before stays until you clear it (Settings › Advanced).

- **See where a link goes without going** ([#36](https://github.com/t21dev/kitab/issues/36)): hold Ctrl (Cmd on a Mac) and point at a link to another place in a PDF, or Ctrl+click or right-click it, and a small card shows where it goes: a citation's reference as text, or a figure, a table or a section as that part of its page (trimmed to what's on it, in your page colour, with a mark where the link lands), with **Go there**. Esc closes it. On by default; Settings › Reading › Link previews turns it off. A link's tooltip says how to preview it.
- After following a link within a PDF, **Back to page N** floats at the top for a few seconds (Alt+Left works too).

### Changed
- Editing Markdown, the source and the preview scroll together ([#37](https://github.com/t21dev/kitab/issues/37)): scroll either side and the other shows the same place, matched through each block's source lines, and both reach the end together. The preview shades the block with the caret's line, as the editor shades the line, and clicking a block in the preview puts the source's caret on it.

### Fixed
- macOS: Kitab no longer takes `.cbz`, `.cbr` and `.cb7` files over from other comic readers, which cost them their cover thumbnails in Finder. Kitab now uses the identifiers those apps share for comic archives ([#34](https://github.com/t21dev/kitab/issues/34)).

## [1.7.1] - 2026-11-28

### Added
- Markdown in any font on your computer: Settings › Reading › Markdown typeface › **Other font**. The dock's Aa button goes round System, Serif, Mono and your font, and the font is remembered when you switch back to a preset.
- **Show all fonts** at the end of the Code font list, for a monospace font whose name doesn't say so.

- Scoop: when Kitab installed with Scoop has an update, the Update dialog and Settings › About offer **Copy update command** (`scoop update kitab`) instead of the download page.

### Changed
- Markdown's **Mono** typeface uses your code font, so text and code match.
- Scoop: the `kitab` command is the terminal program, so `kitab help` and the tools print their output, and `kitab report.pdf` still opens Kitab. `scoop uninstall kitab` takes off the file types and right-click tools that open that copy. A new Scoop version reaches `scoop update` within minutes of the release.
- Newer libraries: SQLite (library database), the DjVu and 7-Zip readers and the XML parser.

### Fixed
- Uninstalling on Windows takes away Kitab's right-click tools too. Removing a copy (the setup's uninstaller, or Scoop) leaves the file types and right-click tools of another Kitab on the computer alone, rather than removing them.

## [1.7.0] - 2026-11-28

### Added
- **Edit the text of annotations a PDF already has**: notes, text boxes and highlight comments, including ones made in another app. Click one with the Select tool, or the edit button on its row in the Marks panel, and change the text where it opens. Save (Ctrl+S) writes it into the annotation itself, keeping its author, date and replies. Until then the Marks panel says "Text changed", and **Keep its own text** takes the change back.
- Long text in the Marks panel shows its first three lines, with **Show more** for the rest.
- **Soft grey** in Settings › Reading › Page colour turns white paper light grey and keeps text and pictures as they are, for less glare ([#30](https://github.com/t21dev/kitab/issues/30)).

### Changed
- One notch of the mouse wheel scrolls the pages further (about 100 pixels, as a web browser does), and smooth scrolling glides for longer, easing out instead of stopping short ([#30](https://github.com/t21dev/kitab/issues/30)). With smooth scrolling off, the wheel moves the same distance at once.
- On Windows, Kitab installs to Program Files for everyone on the computer, so Setup and updates ask for administrator permission. A copy installed by 1.6.3 or older (in your AppData folder) moves there by itself. Your file types, thumbnails, right-click tools, the `kitab` command, desktop icon and taskbar pin carry over. Settings, the library and reading positions stay where they are.

## [1.6.3] - 2026-11-27

### Added
- **Pin tabs.** Right-click a tab and choose **Pin tab** (or Pin or unpin tab in the command palette) to keep it at the front of the tab bar, always in view however many tabs are open. Up to 3 tabs can be pinned. Pinned tabs come back pinned the next time Kitab opens, Close other tabs and Close tabs to the right leave them open, and with the tabs in the sidebar they're listed first with a pin.

## [1.6.2] - 2026-11-27

### Added
- A Markdown table (or code block) wider than the page and taller than the window gets its sideways scroll bar pinned to the bottom of the reading area, above the dock, while its own bar is out of sight. No more scrolling to the end of a long table to scroll it sideways.
- Pointing at a Markdown table's header shows every column edge, so it's clear where to drag to resize a column.

## [1.6.1] - 2026-11-27

### Added
- Markdown tables: drag the right edge of a column's header to make it wider or narrower (the pointer turns into the column-resize arrows). The other columns keep their width, and a table wider than the page scrolls sideways. Double-click an edge for the widths Kitab chose. The widths stay while the file is open.
- When there are more tabs than fit, the tab bar's edge fades out with a thin divider on whichever side has tabs scrolled out of view, instead of the last tab looking cut off.
- A thin divider between tabs, as in a web browser, so it's clear where one title ends and the next begins. It hides beside the open tab and under the pointer.

### Fixed
- Selecting text in a Markdown table cell reaches its last character. The selection now ends at the character boundary nearest the pointer, instead of at the start of the character under it.

## [1.6.0] - 2026-11-27

### Added
- **Two pages** and **Book view** for EPUB, MOBI, FB2 and other books: each page is laid out at half the width, side by side ([#32](https://github.com/t21dev/kitab/issues/32)). Ctrl+7, Ctrl+8, the dock and the View menu all work; Ctrl+6 goes back to one page.
- The AppImage carries update information, and each release has its `.zsync` file, so AppImageUpdate, Gear Lever and AppImageLauncher update it by downloading only what changed.

### Changed
- Settings › Appearance › Toolbar says which buttons show only for some files (the hand tool only for PDFs, comics, XPS and DjVu, for example), instead of leaving them out of the dock without a word ([#32](https://github.com/t21dev/kitab/issues/32)).

### Fixed
- On Windows, pen and highlighter strokes are smooth and anti-aliased while you draw them, instead of jagged until saved ([#31](https://github.com/t21dev/kitab/issues/31)). A fast stroke curves instead of turning sharp corners, and is saved into the PDF the same way.
- On Linux (X11), Kitab opens maximized again when it was maximized when you closed it.

## [1.5.1] - 2026-11-24

### Fixed
- **+ From folder** on Home takes comics kept as `.zip` ([#10](https://github.com/t21dev/kitab/issues/10)). A zip counts as a book when most of its files are pictures; a zip of anything else is still left out.
- Zooming with Ctrl+wheel, or a pinch, keeps the part of the page under the pointer where it is, instead of the pages also scrolling ([#29](https://github.com/t21dev/kitab/issues/29)). Ctrl+Plus and Ctrl+Minus keep the middle of the window in place.
- On Windows, a maximized Kitab fills the whole screen when the taskbar hides itself, with no row of desktop showing along the bottom ([#28](https://github.com/t21dev/kitab/issues/28)). The taskbar still slides in when you point at that edge.

## [1.5.0] - 2026-11-24

### Added
- **Arrange pages**: remove, reorder and rotate a PDF's pages in one grid of page previews. Drag pages to move them (the grid scrolls when you drag to its edge), turn or delete them with the buttons on each page, select several with Ctrl or Shift, and undo with Ctrl+Z. It replaces Remove pages, Reorder pages and Rotate pages in Page tools and on the right-click menu, and saves a new file.
- **Save as PDF** for Markdown files (⋯ › Save as PDF…, or the toolbar): Mermaid diagrams print as diagrams, local pictures are included, and math is written out as text. Printing a Markdown file gets the same.
- Make a PDF from pictures shows the pictures in a list first, to put them in order, as Combine into one PDF does.
- Make a smaller copy shows about how much smaller each quality makes the file.

### Changed
- A right-click tool opens just that tool, on the file it was given, instead of every page tool.
- Dragging pages, and the dock's hand tool, show the system's hand cursor.

### Fixed
- A right-click page tool no longer says "Page tools work on PDFs" when Kitab restores tabs from before.
- Markdown tables in a printout keep each row whole across a page break, and bold text in a cell lines up with the rest.

## [1.4.0] - 2026-11-23

### Added
- Kitab's PDF tools on your file manager's right-click menu, under **Kitab**: **Combine into one PDF** (two or more PDFs), **Make a PDF from pictures**, **Remove pages**, **Reorder pages**, **Rotate pages**, **Make a smaller copy**, **Export as Markdown** and **Export as text**. Kitab opens with the tool on the files you picked; the page tools open Page tools on that PDF, and every tool saves a new file, leaving the original as it is. On Windows they're a Kitab submenu in File Explorer, in Dolphin a Kitab submenu, in Nautilus Scripts › Kitab; on macOS they're Quick Actions in Finder, and in Nemo and Thunar actions named "Kitab: …". They're on by default, and Settings › File types › Right-click tools turns them off. The Store and Flatpak versions bring them with the package.
- Combine into one PDF shows the PDFs in a list first, to put them in order: drag a row, use its arrows (or Alt+↑ and Alt+↓), take one out, add more or sort them by name. Each row shows the first page and the page count, and a PDF with a password says so. Merge with other PDFs… in Kitab opens the same list, with the open PDF first.
- `kitab --tool merge a.pdf b.pdf` (also `pictures`, `delete-pages`, `move-pages`, `rotate-pages`, `compress`, `export` and `export-text`) opens one of those tools on files from a terminal or a script.

### Fixed
- Markdown tables wider than the page show a sideways scroll bar, so their last columns can be reached without a trackpad (Shift and the wheel scroll them too).
- A portable copy of Kitab (one with a `portable` file beside it) runs as its own app instead of handing its files to an installed Kitab that's already open.

## [1.3.0] - 2026-11-23

### Added
- Put any button in the title bar or the dock, in any order ([#25](https://github.com/t21dev/kitab/issues/25)). Settings › Appearance › Toolbar now shows your title bar and dock as they look: drag a button along its bar or onto the other one, click it for Earlier, Later, Move and Take away, or press the + at the end of a bar to add one. Two pages, Book view, Rotate left, the hand tool, Present, Print, Export as Markdown and Open file can be buttons now too, and the dock's buttons can sit on the left, in the middle or on the right. Your buttons from 1.2 stay where they were.
- A scroll bar that shows only while you scroll ([#22](https://github.com/t21dev/kitab/issues/22)): Settings › Reading › Scroll bar › While scrolling. It appears as the pages move, fades out a second after they stop, and comes back when you point at the right edge.

### Fixed
- Kitab no longer crashes on Linux when you close several tabs quickly ([#19](https://github.com/t21dev/kitab/issues/19)). A page picture freed before the next frame left the frame looking for it.
- Kitab opens on Linux desktops whose Wayland compositor is too old for it (WSL's, for one), by using X11 there instead of quitting at start-up.

## [1.2.0] - 2026-11-23

### Added
- Move a book's file to the Recycle Bin (Trash on macOS and Linux) without leaving Kitab ([#17](https://github.com/t21dev/kitab/issues/17)): "Move to Recycle Bin" on Home's card menu, in the File menu and the command palette (they ask first), and Del while reading or presenting: the first press says what a second will do, and the second opens the next file in the folder (still presenting, if you were) and sends this one to the bin.
- Read aloud can sit in the title bar ([#24](https://github.com/t21dev/kitab/issues/24)): Settings › Appearance › Toolbar gives it the same Title bar, Dock or Off choice as the other buttons. Stop sits beside it while reading.

### Changed
- Two pages and Book view put the facing pages side by side with no gap between them, like an open book ([#26](https://github.com/t21dev/kitab/issues/26)), with square corners where they meet and one shadow around the pair.
- Ctrl+6, Ctrl+7 and Ctrl+8 in a book (EPUB, MOBI, FB2, TXT, Markdown) say why two pages doesn't apply instead of doing nothing: books flow to fit the window. The View menu greys them out there.

### Fixed
- The caret moves in the find field ([#27](https://github.com/t21dev/kitab/issues/27)): arrows, Home and End, Shift to select, Ctrl for words, a click to put it anywhere, a double-click for a word, and the clipboard. Fixing one word of a phrase no longer means deleting back to it. Notes, text boxes, form fields and the library search take clicks to place the caret too.
- ZIP comics with WebP pages show every page ([#18](https://github.com/t21dev/kitab/issues/18)); only their JPEG or PNG pages showed before. Their thumbnails too.
- Presentation mode no longer flashes empty white frames when you hold PgDn or PgUp to skim ([#20](https://github.com/t21dev/kitab/issues/20)): the last page stays up until the next one is ready, and the pages either side are rendered ahead, so going back is as quick as going on.
- With every dock button turned off or moved to the title bar, the dock goes away instead of leaving its Hide button behind ([#23](https://github.com/t21dev/kitab/issues/23)).
- A crash's note (`crash/last-panic.txt` in Kitab's data folder) now keeps the error that started it, with a backtrace, instead of only the last message ("panic in a destructor during cleanup", [#19](https://github.com/t21dev/kitab/issues/19)). If Kitab crashes when you close tabs, please attach this file to #19.

## [1.1.1] - 2026-11-21

### Changed
- Settings › Appearance › Language is a dropdown: System, showing the language it follows ("System (English)"), then each language by its own name, instead of a row of thirteen buttons.

### Fixed
- The Microsoft Store version builds again, with the `kitab` command for terminals: the 1.1.0 package was refused, first by Microsoft's packaging tool and then by the Store, because the command came as a second, hidden app. It is now part of Kitab itself.

## [1.1.0] - 2026-11-21

### Added
- The `kitab` command, for scripts and AI agents: read (`info`, `text`, `markdown`, `search`, `render`), change pages (`pages keep|delete|rotate|move|insert`, `merge`, `split`), files (`compress`, `password`, `images-to-pdf`, `images`, `watermark`, `number`), marks (`annotate`, `annotations`) and signatures (`sign`, `verify`). Every command takes `--json`, has stable exit codes and help with examples, and never changes its inputs. The Windows installer adds it to the terminal (on by default), Settings › Advanced › Command line turns it on or off, the Microsoft Store version and the Linux packages include it, and macOS gets it from Settings.
- An agent skill for the `kitab` command (`skills/kitab/SKILL.md`): `kitab agent-skill --install claude` (or `codex`, `agents`) puts it where the agent looks. Also published as `docs/llms.txt`.
- Export as Markdown… and Export as text… (File menu, the page menu, Ctrl+K) for PDF, EPUB, MOBI, FB2 and XPS: headings from the fonts, bold and italic, lists, tables and paragraphs, running headers and page numbers left out, and the pictures saved beside the Markdown and linked.
- Text boxes can be bold, italic, and aligned left, centred or right: the B, I and alignment buttons under the markup bar, for the next text box or (with Select) the one picked. Saved into the PDF so other readers show it too ([#13](https://github.com/t21dev/kitab/issues/13)).
- Make a PDF from pictures (File menu, or Ctrl+K): JPEG, PNG, WebP, TIFF, BMP and GIF, one page each, in name order (scan 2 before scan 10), each page the picture's own shape, and phone photos turned upright. Page tools › Move changes the order afterwards ([#13](https://github.com/t21dev/kitab/issues/13)).
- Underline and strikethrough for text boxes (U and S under the markup bar), and where the text sits down the box: at the top, in the middle or at the bottom. Saved into the PDF like bold and italic ([#13](https://github.com/t21dev/kitab/issues/13)).
- Page tools › Compress makes PDFs with pictures much smaller: Balanced scales pictures down to 150 dpi (fine for reading and printing), Smallest to 96 dpi (for email), and Same quality is the lossless compress from before. Text, drawings and fonts are not changed, and the message says how many pictures were made smaller. File › Make a smaller copy… and Ctrl+K open it too ([#13](https://github.com/t21dev/kitab/issues/13)).
- Kitab in 12 languages: English, Spanish, Portuguese, French, German, Bangla, Hindi, Japanese, Simplified and Traditional Chinese, Arabic and Urdu. Settings › Appearance › Language picks one; by default Kitab follows the computer's language. Arabic and Urdu read right to left, with "…", shortcuts and names on the correct side. The menu bar, the command palette and Settings are translated so far, and the rest shows in English until it is. The translations are first drafts that native speakers are welcome to improve. Translating needs no Rust: each language is one JSON file in `assets/locales/` that Kitab picks up by itself, and `tools/check_i18n.py` starts a language or fills in what one is missing. See README › Translating ([#12](https://github.com/t21dev/kitab/issues/12)).

### Fixed
- Find in a document (Ctrl+F or /) types spaces, so you can search for a phrase like "Hells angels" ([#16](https://github.com/t21dev/kitab/issues/16)); only pasting worked before. Letters that are reading shortcuts (h for highlight) type too, in the find field and the Markdown editor.
- Page tools › Move pages moves the pages: the new PDF came out in the original order. Save pages as a new PDF also keeps the order typed ("3,1" puts page 3 first).
- Presentation mode goes on to the next book in the folder, as reading does ([#9](https://github.com/t21dev/kitab/issues/9)): going on past the last page offers it, and going on again opens it, still presenting and full screen. The offer shows while presenting too.
- Form fields and text boxes in Bangla, Hindi, Tamil, Arabic, Thai and other scripts are saved as written, conjuncts and joined letters included ([#13](https://github.com/t21dev/kitab/issues/13)): they came out as "?" in the saved PDF. Kitab now draws that text itself, in the system's font for the script, with only the letters used embedded, so every reader shows it and can still search and copy it.

## [1.0.1] - 2026-11-19

### Fixed
- Pages zoomed wider than the window scroll sideways ([#14](https://github.com/t21dev/kitab/issues/14)): with a tilting wheel, Shift+wheel, a touchpad or touch screen, the Left and Right arrows (which turn the page once its edge is reached, as before), and middle-click scrolling. Zooming keeps the same part of the page in the middle, and selecting text, links and marks follow the moved page.

### Added
- A hand tool for moving the page: hold Space and drag (a tap of Space still moves down a screen), or turn on the dock's hand (also in Ctrl+K) to drag with the left button.
- The command palette (Ctrl+K) finds settings too, by name or by the words Settings' own search knows ("dark" finds Theme and Page colour). Picking one opens Settings at it.

### Changed
- Starting Kitab with tabs to restore: the old tabs appear together, in place, instead of sliding in one by one after the page is already up (it looked like every file opening again), the strip settles in one go, and the tab of the file Kitab was opened with stays in view on a full tab strip (it was scrolled out of sight).
- A new tab grows open as a closing one narrows away, so the tabs after it and the + button glide aside instead of jumping.
- Smooth scrolling follows the screen's full refresh rate again by default, the smoothest on 120–165 Hz screens. The new Settings › Reading › Glide at 60 frames a second switch steps 60 times a second instead, for about half the CPU while scrolling. It replaces 1.0.0's full-refresh-rate switch, so everyone starts on full rate.

## [1.0.0] - 2026-11-18

### Changed
- Scrolling uses about two thirds less CPU on high-refresh screens (120–165 Hz): smooth scrolling now steps at 60 frames a second instead of at every refresh, with the same distance and feel (16.7 % → 5.6 % of a core in the reading benchmark on a 160 Hz screen). Settings › Reading › Smooth scrolling › Glide at the screen's full refresh rate brings back gliding at every refresh, for the smoothest scrolling on those screens.
- Faster and lighter underneath, from fixes in Zed's GPUI (the UI framework): no full-speed redraws for a second after every click or mouse move, building each frame takes about half the time, finished background work can no longer hold up input and drawing, and freed image space is reused.

### Fixed
- Linux: Bangla, Arabic and Thai vowel signs and accents drawn on their letter, not beside it; Japanese, Chinese and other input-method text no longer typed twice (X11 and Wayland); no jump on the first scroll after switching windows (X11); window controls and decorations as the desktop offers them (Wayland); links open with xdg-open first; dialog buttons no longer pass clicks to the window behind.
- macOS: Cmd shortcuts work on non-US keyboard layouts with an input method; a freeze when a window lost focus; the Backspace and Delete symbols in menus.
- A crash when hovering just past the end of a wrapped line of text.
- Markdown: HTML alignment is followed, as on GitHub: a README's `<div align="center">` top (logo, title, tagline) is centred, and `<p align="right">` and `<center>` work too. Selecting centred text picks the letters under the pointer.
- Markdown: an HTML image's `width` and `height` are kept (a README's logo given `width="96"` filled the page), and the line break after an `<img>` no longer leaves an empty line under it.

## [0.9.1] - 2026-11-18

### Fixed
- Linux: on desktops whose window manager draws the title bar (KDE's KWin and others), Kitab no longer adds a second set of minimise, maximise and close buttons; where Kitab draws them (GNOME on Wayland), they work, close asks about unsaved changes, and the empty title bar drags the window (double-click maximises).
- Linux: when the file picker can't open (no xdg-desktop-portal, or none for the desktop, such as xdg-desktop-portal-kde on KDE), Kitab says what to install instead of doing nothing. The same for every open, save-as and folder picker.
- Closing a PDF's tab (or quitting) after taking out annotations the file already had now asks to save first, as it does for form fields; the removals were quietly forgotten before.
- The update check could say "the latest version" while a newer one was out, when GitHub's API was busy and Kitab's website hadn't caught up yet. It now also asks where GitHub's latest-release page points, which is never behind, and the newest answer wins. The release workflow now updates the website even when one system's build fails.

## [0.9.0] - 2026-11-17

### Added
- Search in the sidebar's Contents and Bookmarks: type to narrow the list. In Contents a match keeps the headings above it, opened; Esc clears it.
- Page labels: a PDF's own page numbering (i, ii, iii, then 1, 2…) in the page box, the status bar ("Page iv (4 of 312)") and the contents list, and Go to page takes a label too. Settings › Reading › Page numbers turns it off.
- Crash recovery: form fields filled in, a PDF's annotations taken out and Markdown edits not saved yet are kept on disk every few seconds, and after a crash Kitab offers them back when it opens. A problem while drawing no longer closes Kitab: it says so and carries on, or, if it keeps happening, offers to restart with your changes kept.

### Changed
- Faster on heavy pages: a page scrolled past or zoomed away stops rendering part-way instead of finishing first; slow pages (scans, maps) keep their stretched picture until zooming pauses instead of starting again at every step, and fast pages go sharp sooner after a pinch.

### Fixed
- Windows: signed in at the screen and over Remote Desktop at once, a file double-clicked in one session opened in the other session's Kitab.

## [0.8.1] - 2026-11-17

### Fixed
- Home, search and the reader show the file name instead of a placeholder title like "untitled", and leave out a placeholder author like "anonymous". A book with a real title and no author shows its file name under the title.

## [0.8.0] - 2026-11-17

### Added
- Open a plain ZIP, RAR or 7z archive of pictures as a comic, from Open, drag and drop or a link (#7). Kitab doesn't claim these files in the system, and watched folders skip them.
- Home: + From folder makes a collection of every document in a folder (and its subfolders), and a collection's menu has Add a folder… (#10). The folder isn't watched.
- At the end of a book, going on (N, the arrow keys, Space or Page Down) offers the next file in the same folder in name order, and going on once more opens it in the same tab (#9). Settings › Reading › Go on to the next book turns it off.

### Fixed
- The update check no longer fails when GitHub is busy ("rate limit") or down: Kitab now also asks its own website, and the newer answer wins.
- Home: a book whose file is gone says "File not found" in place of its author, instead of leaving a gap under the title.

## [0.7.0] - 2026-11-17

### Added
- Install updates from inside Kitab (Windows installer and macOS): Install downloads the new version, checks it against the release's checksums, and puts it in when Kitab quits; Restart now does it straight away and opens the new version. The portable zip, Scoop and Linux keep Download, which opens the release page.

### Fixed
- macOS: shortcuts use Cmd (Cmd+O, Cmd+W, Cmd+F, Cmd+S…) instead of Ctrl, and menus, tooltips and the shortcut list show Cmd and Option. Tab switching keeps Ctrl+Tab.
- macOS: the window's close, minimise and zoom buttons no longer sit on top of Home and the tabs, and Kitab's own Windows-style window buttons are gone there.
- macOS: clicking Kitab in the Dock after closing its window opens the window again, and files opened from Finder then open in a new window instead of nowhere.

## [0.6.2] - 2026-11-16

### Added
- Help has a Guide (kitab.t21.dev/docs), Kitab on GitHub and Report an issue; the Guide is also in the ⋯ menu, the command palette and Settings › About.
- Home can remove every missing file on a shelf at once ("Remove N missing files"). Books on a drive or share that isn't connected are kept.

### Fixed
- An open menu closes when you switch to another app instead of staying over it.
- Recent shows books whose file was deleted as missing, like the other shelves.

## [0.6.1] - 2026-11-15

### Changed
- Long PDFs open faster and use less memory: page sizes are read from the page list instead of loading every page (a 1,251-page textbook: 54 → 19 ms to open, 29 MB less).
- Pages full of links (contents pages, indexes) cost less to draw: each link is worked out once, not on every frame (about 30 % less work while the pointer moves over a contents page with 255 links).
- Scrolling with Find open costs less: a page's highlights are painted together instead of each as its own element (searching a common letter, 8,245 matches: about 19 % less work while scrolling).
- Pages with pen marks scroll more smoothly: each stroke is shaped once and reused, instead of on every frame (60 strokes on a page: about 14 % less work while scrolling).
- Deep zoom and Home's covers keep their pictures only on the graphics card once drawn, as pages already did (about 20 MB less at deep zoom, 6 MB less on a big Home shelf).

## [0.6.0] - 2026-11-15

### Added
- Read aloud has a panel: the dock's speaker opens play and pause, a sentence back or on, stop, speed, tone and voice. A new speed, tone or voice is heard at once while reading. "Follow the voice" can be turned off, so scrolling elsewhere isn't pulled back.
- Markdown files read aloud, block by block; the block being read is shaded. Code and diagrams are skipped.
- Two pages side by side (Ctrl+7) and book view, the cover alone then pairs (Ctrl+8), for PDFs, comics, DjVu and XPS; Ctrl+6 goes back to one page. In the page menu and the View menu too.
- Settings › Home › When Kitab starts: the tabs you had open, the last file you read, or Home.
- Settings › Appearance › Match the system's light or dark mode, with a light and a dark theme of your choice.
- Settings › Reading › Page colour for PDFs, comics, DjVu and XPS: Dark (night reading; pictures keep their colours) or your theme's colours.
- Settings › Reading › Read comics right to left (manga).
- Settings › Reading › Code font, from your system's monospace fonts.
- The command palette (Ctrl+K) also finds open tabs, recent files and the document's headings.
- A PDF that changes on disk (a LaTeX build, a download finishing) opens again at the same place.
- Save a copy with marks…: marks and filled-in fields go into a new file and the open one is left as it is.
- Presentation mode: type a page number and Enter to go there; B or W blanks the screen black or white; the pointer hides when still.
- Home: Remove from Home, and Locate… for a file that has moved (its reading place, bookmarks and marks follow it). Library search finds books by title, author or file name, opened or not.
- The "can't open" screen shows the file's path and offers Locate… or Try again, Show in folder, Remove from Home and Close tab.
- Contents entries fold and unfold. A heading with no words shows as "Untitled section".
- Esc leaves Focus mode, and entering it says how. Ctrl+F starts with the selected words. Ctrl+Shift+PgUp / PgDn move the tab; Ctrl+Q quits on Windows and Linux.

### Changed
- Very deep zoom draws only what's in view, sharp, in tiles: pages past about 40 megapixels showed soft or blank before.
- Restoring many tabs opens the one you were reading first and the others after it.
- Code and math use the system's own fonts on macOS and Linux.
- Scrolling with the sidebar open costs much less: the contents list is kept from frame to frame instead of being built again on every one (a fast screen draws up to 160 frames a second while the page glides).

### Fixed
- The mouse wheel could zoom instead of scrolling, on Windows, after Ctrl was let go while another window had the keyboard: Kitab still thought Ctrl was held. The wheel's own message now says whether Ctrl and Shift are down.
- Home with a big library: going back to a shelf, or to Home, shows its books at once instead of an empty page while the whole shelf reloads; files are checked after the shelf shows, a drive that isn't plugged in is noticed once instead of file by file, and a slow load that finishes after you've picked another shelf no longer shows its books there.
- Dialogs (Settings and others) no longer stop half faded in, or open late, until the mouse moves: a repaint asked for while a slow frame was drawing was lost.
- Tabs no longer vanish when Kitab is started by opening a file (common right after a reinstall): the file joins the tabs you had.
- A tab on a drive that's unplugged keeps its place instead of being dropped.
- Closing a tab now frees its document; before, it stayed open (and in memory) until Kitab quit.
- Close others and Close to the right ask before losing unsaved edits.
- Closing a tab from Home keeps you on Home, and closing another tab keeps the one you're reading.
- Zoom, rotation and the place on the page are kept when Kitab quits.
- settings.json can no longer be damaged by two saves at once; an unreadable one is kept as settings.json.bad.
- A library that can't be opened is reported instead of showing an empty Home.
- Library search: forgotten books leave the index, re-indexing a book no longer scans the whole index, one unreadable page no longer stops a book being indexed, and Clear history also clears reading time, search text and covers.
- A cover image cut short is drawn again instead of failing for good.
- The voice preview no longer cuts off a reading; Esc stops reading, and switching tabs pauses it.

## [0.5.0] - 2026-11-14

### Added
- Comics in RAR and 7z (.cbr, .cb7), page by page like CBZ. Kitab goes by what the file really is, so a .cbr that is really a ZIP (common) or a .cbz that is really a RAR opens too. WebP pages draw as well. Password-protected and split (multi-part) archives are refused with a plain message. RAR is read with compcol's clean-room decoders: no RARLAB code, decode only.
- DjVu (.djvu, .djv): scanned books at their own page size, sharp at every zoom (each page is drawn at the size it's shown). When the scan has a text layer, search, selection, copy and read aloud work; the bookmarks are the contents, and links inside pages work (to other pages and to web addresses). Read with djvu-rs, written from the public DjVu specification.
- Thumbnails for the new types on Home, in Explorer and in Linux file managers; a comic's cover is unpacked without the rest of the archive.
- File types: CBR, CB7 and DjVu in Settings › File types, the Windows installer and Store package, Linux and macOS, each with its own icon.

### Changed
- Building Kitab from source now needs Rust 1.95 or newer (it was 1.85), for the RAR, 7z and DjVu readers.

### Fixed
- Two signatures saved at the same moment no longer share one temporary file (one of them could fail to save).

## [0.4.2] - 2026-11-14

### Added
- Settings › Home › Reading progress: hide the bar under each book on Home (Covers and List, with the list's percent). On by default; Continue reading keeps its bars.

## [0.4.1] - 2026-11-14

### Added
- Settings › Reading › Markdown text size (100 % to 300 %): the size Markdown files open at. Zoom (Ctrl+=, Ctrl+-, the Aa button) still changes it for one file, and Default size comes back to it. Book text size never applied to Markdown, so there was no lasting way to make Markdown bigger.

### Fixed
- Settings › Appearance › Interface size is shown only on Windows, the one place it works. On Linux and macOS it was saved but changed nothing.

## [0.4.0] - 2026-11-13

### Added
- Read aloud, with your system's own voices on Windows, macOS and Linux. Ctrl+Shift+U, the speaker in the dock, the ⋯ menu or the page's right-click menu (Read aloud from here) reads from the selection, the place you click or the top of the page in view, sentence by sentence and page after page. The sentence being read is shaded, its word marked, and the pages follow along. The same key or button pauses and carries on; the stop button beside it ends it. Settings › Reading › Read aloud picks the voice (with a preview), the speed (0.75× to 3×) and the tone. Words broken over two lines are read whole, and a title, its authors and each paragraph are read as their own sentences. On Linux it speaks through speech-dispatcher, which the .deb and .rpm recommend. Nothing is loaded until read aloud is first used.

## [0.3.10] - 2026-11-13

### Added
- macOS: Kitab's commands are in the menu bar at the top of the screen: Kitab, File, Edit, View, Go, Tools, Window and Help, each command with its key, and greyed out when it does not apply. The Kitab menu has Settings, Check for Updates, Services, Hide and Quit, and Cmd+Q, Cmd+H, Cmd+Option+H and Cmd+M work as they do in every Mac program. Quit asks about unsaved changes first, as closing the window does.

### Changed
- Tabs, the window title and dialogs name a document by its file name, without the extension (the tab's icon shows the type). The title stored inside a file is often missing, out of date or wrong, so it now shows in the tab's tooltip, beside the full file name, when it says something the name doesn't.
- PDF tabs have their own icon, a page with lines of text, instead of the blank page used for unknown files. The tab list in the sidebar shows each format's icon too.

### Fixed
- Titles typed in a legacy Bangla font (SutonnyMJ and other Bijoy fonts) no longer show as "XvKv (†g‡q‡`i Rb¨)…" in tabs or on the Home shelves: the file name is used instead. Titles already in the library are cleaned up too.
- The page number shows the page that fills most of the window, and the last page once you scroll to the end. It used to count a page whose last few lines were still at the top, so it lagged a page behind and never reached the last page of a short document.

## [0.3.9] - 2026-11-11

### Added
- A menu bar, for those who prefer one: File, Edit, View, Go, Tools and Help under the title bar, each command with its shortcut. Alt and a menu's first letter opens it (Alt+F for File), Left and Right move between the menus, and the pointer moves along the bar once one is open. It is off until you turn it on in Settings › Appearance › Menu bar.
- Two more themes for bright rooms, beside Paper: Sand, a little darker and more golden with an ochre accent, and Linen, a cooler, greyer beige with a muted teal accent.
- Touch screens on Windows: drag a finger to scroll (it keeps gliding when you let go), and pinch with two fingers to zoom. A pinch on a touchpad zooms too. While you pinch the page stretches with your fingers, and it is drawn sharp as soon as they stop.
- Smooth scrolling: the mouse wheel and the arrow, Page Up and Page Down keys glide to where they scroll instead of jumping there. Settings › Reading › Smooth scrolling turns it off; a touchpad scrolls as before.
- Settings › Reading › New documents open at: Fit width, Fit page or Actual size, for a PDF, comic or XPS file opened for the first time. One you have read before still comes back the way you left it.

### Changed
- Less memory, most of all in a large window. A page that has been drawn is kept once, on the graphics card, not also as pixels in memory, and the two window-sized surfaces used only for ink and drawn shapes exist only while there is something to draw. In a 2400×1500 window with a 300-page image PDF: 231 → 190 MB after opening, 330 → 219 MB at the most while scrolling, 255 → 163 MB once settled.
- Printing many pages shows one message with a bar that fills, then "Sent … to the printer", instead of a new message for every page.
- Settings › About › View update opens the release page in your browser, instead of a second dialog on top of Settings.

### Fixed
- Markdown editor: a click lands on the line under the pointer at every interface size. At 110 % (and other sizes where a line is not a whole number of pixels) clicks drifted further off the further down the file you were: 12 lines by line 1,400.

## [0.3.8] - 2026-11-11

### Fixed
- Markdown editor: a click puts the caret where you click, and dragging selects text again. Since 0.3.6 every click landed near the top of the file.
- Markdown editor: long lines have a scroll bar along the bottom (drag it, or click the track), and the file has one down the right edge. Shift+wheel and sideways swipes scroll sideways. The line numbers stay put while the text scrolls, and a drag selection keeps going when the pointer leaves the editor.
- While you edit Markdown, the dock and the page navigator sit over the preview, so they no longer cover the source.

## [0.3.7] - 2026-11-11

### Added
- Kitab Reader is on the Microsoft Store. The Store version sets up its file types and File Explorer thumbnails when it installs, and leaves updates to the Store, so it doesn't check GitHub for them. Settings › File types and Settings › About say so.

### Fixed
- Memory no longer grows with every tab. A tab out of sight keeps only the pages it showed: the one you just left stays sharp for a minute, so going back and forth is instant, and older ones keep a small soft copy that shows at once and sharpens as the page draws again. Nineteen open PDFs, most of them large scans, went from about 2 GB to about 230 MB in a maximised window (850 MB to 165 MB at 1400×900).
- MuPDF's cache of decoded images and fonts is trimmed after every piece of work, not only after drawing a page, so a big artbook left in a background tab no longer holds hundreds of megabytes.
- Closing a tab frees its pages' graphics memory too.
- With many tabs open, the window's close button no longer slides off the edge of the title bar. The tabs fill the room the bar has left, show whole tabs only (no half-hidden tab after Home), and the gap kept for dragging the window is smaller.

## [0.3.6] - 2026-11-09

### Fixed
- Markdown tables: columns get room by what they hold, text wraps inside its cell instead of running past the table or into the next column, and a short word never breaks. A table too wide even so scrolls sideways.
- Long text no longer spills out of its box anywhere: text fields (notes, form fields, search, signing) slide to keep the caret in view, menu items and collection names end in "…", long tooltips wrap, a long signer name stays in the status bar, and the update notes' tables wrap.
- The Markdown editor scrolls sideways for long lines and follows the caret, so nothing is cut off at the edge.
- Wide formulas and a details block's long summary stay inside the reading column; many printers scroll in the Print sheet; very deep contents lists stop indenting past the sidebar.

## [0.3.5] - 2026-11-09

### Added
- Discard, beside Save in the dock: lets go of every unsaved mark, deletion and form value, after asking. The file stays as it is.
- Filled-in form fields can be undone and redone (Ctrl+Z, Ctrl+Y or Ctrl+Shift+Z), like marks. Undoing a radio button turns the one that was on back on.

### Changed
- With Select, choosing a colour or a thickness changes the picked mark (one undo step), not only what you draw next.

## [0.3.4] - 2026-11-09

### Added
- A Select tool, first on the markup bar: drag a drawing, shape, highlight, text box or note to move it (Shift keeps it level or upright), Delete removes the picked one, Esc lets it go. Ctrl+Z undoes a move.
- The hidden dock's handle shows how many changes aren't saved yet.
- Settings › Reading › Status bar › File path: the status bar can show where the file is (your home folder as ~).

### Changed
- The update notes show tables and code blocks properly (the checksums too), each scrolling sideways in its own box instead of breaking the dialog. Numbered lists and quotes read as they should.
- Right-clicking selected text gives a menu for the selection (Copy, Find, Highlight, Underline, Strike through), without back, forward and zoom.

### Fixed
- The dock no longer fades away while a menu it opened (such as Markdown's typography panel) is still showing.
- Default size in Markdown's typography panel lines up with the rows above it.

## [0.3.3] - 2026-11-09

### Changed
- Dialogs (Print, Password, Sign, Page tools, Save page, Extract, naming a collection, the update notes) leave the way they came, fading and sinking, instead of vanishing. The command palette fades in and out quickly, footnotes, the note writer and a form list's choices open with a short drop, and switching Settings sections or sidebar panes brings the new one in with a gentle rise.
- Picking a setting from Settings search scrolls to it and makes it glow briefly; each section opens at the top.

### Fixed
- Settings › About › View update did nothing: the update notes opened under the Settings window.
- The update notes no longer give the new version's release date to the one you have.

## [0.3.2] - 2026-11-09

### Added
- An Open file… button in the title bar, beside More. Settings › Appearance › Toolbar shows or hides it.
- Settings › Appearance › Tabs › The + button: a new tab shows Home (as before) or opens the Open dialog straight away.
- Markdown's dock has a typography button: a small panel to pick the typeface (System, Serif, Mono) and change the text size, which stays open while you try them.
- Fill in PDF forms: click a checkbox to tick it, a radio button to choose it, a list to pick from its choices, and a text field to type in it, right on the page at the field's size. Tab moves to the next text field. Fillable fields have a light tint. Save (Ctrl+S) writes the values into the file after its original bytes, so a signature stays valid and reads "form filled in since signing". A field shown on several pages fills in on all of them; read-only and signature fields can't be typed into.

### Changed
- Hiding the dock slides it away toward its edge before the handle appears, and showing it slides it back the same way (the return was too short to notice before).
- Closing a tab or the window with a form filled in but not saved asks first, as it does for unsaved Markdown edits.
- Removing a watched folder (Settings › Library) asks first, and takes the documents found only in that folder out of your library. Documents you've opened, favourites and documents in a collection stay; nothing on disk is touched.

## [0.3.1] - 2026-11-08

### Added
- Select text in Markdown: drag across paragraphs, headings, lists, tables and code; double-click a word, triple-click a paragraph or a line of code, Shift+click to extend. Ctrl+C copies, and the page menu offers Copy and Find.
- Code blocks wider than the page have a scroll bar: drag it, or click along it to jump. Shift+wheel scrolls a block sideways.

### Changed
- Markdown bookmarks are named after their section ("Lists"), not a page number, and the right-click menu in Markdown keeps to what applies there: back and forward, zoom, Bookmark this section, Print… and the file.

### Fixed
- In Markdown, keyboard shortcuts such as Ctrl+D (bookmark) and Ctrl+C (copy) did nothing after clicking in the text: the click didn't give the document the keyboard.
- Long lines in a Markdown code block couldn't be scrolled to; they were cut off at the edge.
- The mouse wheel over a code block scrolled the block sideways as well as the page; it scrolls only the page now.

## [0.3.0] - 2026-11-08

### Added
- Print Markdown: Ctrl+P (or Print… in the ⋯ menu) lays the document out on A4, with headings, lists, tables, quotes and code, and prints it like any other document.
- Settings › Appearance › Messages: put notes like "Saved" or "Couldn't print" at the top or bottom, on the left, in the centre or on the right. Top centre is the new default.
- Markdown's typeface: System (the default), Serif or Mono, from the new font button in the dock or Settings › Reading.
- Settings › Appearance › Interface size: 90 % to 200 % of your system's scaling (100 % is the default and looks as before). Text, buttons, icons and pages grow together, at once. In a narrow window Home's Settings and Open file… become icon buttons.
- Settings › Home: show the books as Covers or a List (a small cover, title, author, format and progress on each row), choose the cover size, and turn the reading stats and Continue reading on or off. A small Home at the top of the page follows every choice.
- Search in Settings: type in the box above the sections to list the matching settings; pick one (or press Enter) to open its section.

### Changed
- Markdown reads in your system's font by default instead of a serif.
- A code block's Copy is an icon (a check for a moment after copying).
- Covers on Home load four at a time and more of them are kept, so scrolling a big library no longer flashes empty cards. Covers that arrive quickly appear at once and only ones drawn for the first time fade in; cards scrolled straight past aren't drawn, and a loading cover's place is a quiet block instead of a generated cover.
- Kitab uses next to no CPU while you read or leave it open: it used to redraw its window on every screen refresh even when nothing changed (about 2 % of a core). Scrolling costs about a third of what it did.
- Less memory while reading: fewer pages far from the one you're on are kept (those on screen and the next three always are), and MuPDF's cache of fonts and images is kept to 48 MB.
- The tab count sits at the right of the title bar. The + isn't shown when nothing is open.
- Home's pinned header has room below the shelf chips and a thin line once the books scroll beneath it. Its search box is the same height as the buttons beside it.
- Markdown follows the chosen page navigator (Stepper moves a screen at a time; Counter shows how far through you are).

### Fixed
- Printing failed with "Couldn't print: page 1: it didn't draw" once you'd zoomed or scrolled. Pages always print now.
- Windows' print dialog said "Printing from Win32 application"; it says "Kitab - Print", and Windows names Kitab properly elsewhere too (Task Manager, Open with).
- In focus mode, the top of Home's Settings and Open file… buttons didn't respond: the window buttons' strip lay over them. Home now starts below it.
- Print (Ctrl+P, or Print… in the ⋯ menu) crashed Kitab on Windows. Windows' print dialog now opens on the window as it should.
- Kitab remembers where its window was and how big, and whether it was maximised, and opens there next time. A place on a screen that's no longer connected is ignored.
- On Home, every book card is the same height: a long title takes two lines and ends in "…" (the whole title shows on hover), and the author line keeps its place.
- Hovering the hidden dock's handle, and other floating buttons and cards, no longer turns them into a grey glow: their fill stays solid.
- The window opens on the monitor it was last on, at the same place and size, also on a monitor with different scaling.
- In Settings › Appearance › Toolbar, choosing Dock (or Title bar) for Focus mode, Print and other rows works; the click used to land on another row.
- Markdown's percentage showed 0 % while the slider moved; it now follows the scroll position.
- Favourite and Mark finished show on Recent at once.
- The text cursor no longer shows over the dock or the page navigator.

## [0.2.0] - 2026-11-08

### Added
- Downloads for every common system: macOS on Intel, and on Linux a Flatpak, an AppImage, a .deb and an .rpm beside the .tar.gz, for x86_64 and aarch64 (the Flatpak for x86_64). The release notes list each file's SHA-256 checksum.
- Homebrew and Scoop: `brew install --cask t21dev/tap/kitab` and `scoop install t21dev/kitab`.
- Printing on macOS and Linux uses the system's own print dialog, with the printer, copies, pages and paper: macOS's print panel as a sheet on the window, and on Linux the desktop's print portal (GNOME, KDE, and inside Flatpak). Linux without a print portal keeps Kitab's own sheet.
- Middle-click scrolling in documents and on Home, as in a browser: click the wheel and move the pointer above or below the mark to scroll (faster further away); any click ends it. Holding the wheel while dragging scrolls only while it's held.
- An open-tab count beside the tabs (Settings › Appearance › Tabs; off by default).
- Settings › Appearance › Toolbar shows a small window that follows the choices: which buttons sit in the title bar, which in the dock, where the dock is, and whether it's compact or fades.
- A scroll bar along the right of the pages: drag it, or click beside the thumb to jump. Settings › Reading › Scroll bar turns it off.
- Cover, a markup tool for a solid box over something you want hidden on the page. It's saved into a PDF as a filled square annotation, so other readers show it too. Only a cover: the text underneath stays in the file, and the tool's tooltip says so.
- A welcome guide: a new Home offers "Welcome to Kitab", a four-page PDF about finding your way, marking up, themes and focus mode. Settings › Advanced opens it again.
- Favourites wear a red ribbon on their cover on Home.
- Settings › Advanced › Restore default settings (asks first; your library, marks and tabs stay).
- Focus mode keeps two quiet buttons in the bottom-right corner: the sidebar (contents and bookmarks; Ctrl+B works too) and Exit focus mode.
- Tabs slide in when they open, and a closed tab's place narrows away instead of the others jumping.
- Icons beside the reading stats on Home.

### Changed
- Home is built for big libraries: the title, search and shelf chips stay put while the books scroll beneath them, only the rows on screen are drawn, and a scroll bar runs down the right. Books show their own first page as the cover (drawn in the background for the cards on screen, kept on disk so each is drawn once), and a cover lifts a little under the pointer.
- With 400 documents in a watched folder Home uses about 96 MB, scrolling through them about 127 MB, and once you've been reading for half a minute the covers are let go (about 137 MB with a document open, down from over 200). `tools/bench_library.py` repeats the measurement.
- Adding a watched folder says it's looking, and then how many documents it found; Look again now says so even when there's nothing new. Home shows "Looking in your folders…" meanwhile.
- When the library's documents come only from watched folders (nothing opened yet), Home opens on All instead of saying there are no books.
- The + in the title bar opens Home (Open file… and your recent books) instead of going straight to the Open dialog; Ctrl+O still does.
- Home's Settings button matches Open file…, with an icon and a word.
- About › Links: each row is the link, with an arrow, instead of an Open button.
- In the Flatpak, Kitab doesn't check for updates (Flatpak brings them, and the sandbox has no network), and Settings › File types points to the system's Default Applications instead of setting them itself. A second launch opens its files as tabs in the running Kitab there too.
- Hovering a tab, button or row shows a clear highlight in every theme (it was nearly invisible in the dark ones).

### Fixed
- Kitab opens on computers whose graphics can't run it: when Direct3D 11 fails on the first graphics adapter (an old GPU or driver, some virtual machines and remote desktops), it tries the others and then Windows' software renderer, instead of failing to start.
- Ctrl+P prints again (and the keys for Password, Sign and Page tools work outside presentation mode). On Windows, Print opens Windows' own print dialog straight away, with the printer, copies and which pages (all, the current page, or ranges like 1-3, 7); the pages print shrunk to fit the paper and turned to match it.
- A code block's Copy button says Copied, with a tick, for a moment after it copies.
- The window can be dragged by its title bar again, and minimise, maximise and close work: a click there was being swallowed before Windows saw it.
- The page slider moves smoothly with the pointer, also in short documents (with two pages it used to stay put until halfway).
- Pages no longer flicker while scrolling in a large window or on a high-DPI screen: the rendered-page cache grows to hold what's on screen, the next page is ready before it scrolls in, and tabs in the background keep their pages.
- File types shows Kitab as the default app when it is: newer Windows 11 keeps the choice somewhere Kitab didn't look. The page also checks again when you come back to Kitab.
- The pointer over the markup bar is an ordinary arrow, not the drawing cross.
- Toasts show above Settings and dialogs instead of under their shade.

## [0.1.0] - 2026-11-08

### Added
- Keyboard navigation: Tab and Shift+Tab move through the buttons and controls (title bar, tabs, dock, Home, Settings, dialogs) with an accent ring on the focused one; Enter or Space presses it. In a menu, Up and Down pick a row and Enter runs it. The ring shows only once you press Tab, and a click hands the keys back to the page, so the reader's one-key shortcuts keep working.
- Gray theme: plain neutral greys on #191919 (Settings › Appearance, or the ⋯ menu).
- Windows downloads: an installer for your account (no administrator prompt) and a portable zip. kitab.exe carries its own C runtime, so a clean Windows needs nothing else (no Visual C++ Redistributable). The uninstaller takes Kitab's file types off with `kitab --unregister`. macOS gets a .dmg, Linux a .tar.gz with install.sh.
- A footnote mark's tooltip says Show the note instead of the page it points at.
- Shelves on Home: Recent, All, Favourites, In progress, Finished, and your own collections (a document can be in several, so they work as tags). Right-click a book for Favourite, Mark finished, a tick per collection and New collection…; right-click a collection to rename or delete it. Settings › Library watches folders: their documents join the library (Home › All) without being opened, found at start-up and on Look again now.
- Library search: the search box on Home finds words across every document you've opened (indexed in the background a few seconds after each opens, again when the file changes; prefix matches, accents ignored, Bangla and Arabic marks kept with their letters). Results show the page and the words around the match; clicking one opens the document at that page.
- Reading stats on Home: time read today and this week, the current and longest streak (a day counts with a minute of reading), and a bar per day for four weeks. Time counts while you're active in a document (input in the last two minutes), stored per day in Kitab's library.
- Page tools… (⋯ menu, the page and tab menus, or the palette): delete, move or turn pages, compress, add page numbers or a watermark, or save the text or the pictures. Each writes a new file and reports what it did (compress says how much smaller). Numbers and watermarks sit level on turned pages too.
- Sign… (⋯ menu or the palette) signs a PDF with a certificate file (.pfx or .p12; ECDSA P-256/P-384 or RSA keys): choose the file and type its password, add a reason and place if you like, click on a page where the signature goes, pick where the signed copy is saved, and confirm a summary of the signer, page and file. The signature is appended as an incremental update, so signatures already in the file stay valid; other verifiers (pyhanko) find Kitab's signatures intact, valid and trusted. Encrypted PDFs aren't signed yet (save a copy without the password first).
- Signatures are verified when a PDF opens, on your computer and off the UI thread: the signed bytes against the signed digest, the signature against the signer's certificate (ECDSA P-256/P-384, RSA PKCS #1 v1.5 and PSS; SHA-1 to SHA-512), the certificate chain against the certificates you trust, the certificate's validity at signing time, how much of the file is covered, and what changed in later revisions (form filling, annotations, or other changes). The status bar shows the result (valid, signer not trusted, changed after signing, broken); clicking it opens the new Signatures pane in the sidebar, one card per signature with its signer, time, reason, place and findings in plain words. Settings › Signing lists the trusted certificates, with Add certificate… and Remove.
- Password (the lock in the title bar, ⋯ › Password…, or the palette): put a password on a PDF, change it, or take it off. Kitab saves a new copy (AES-256) and leaves the open file alone. A PDF whose owner restricts it keeps its password unless it was opened with the owner password. The password fields show dots and refuse copy and cut, and the password is never stored.
- Print (Ctrl+P, ⋯ › Print…, the palette, or a toolbar button): choose all pages, this page or a range, fit to paper, actual size or shrink to fit, and whether pages turn to match the paper; then the system print dialog picks the printer and copies. Pages are drawn at the printer's resolution (up to 300 dpi) in the background, with progress in a toast. PDFs that forbid printing say so. On macOS and Linux the sheet also lists the printers CUPS knows (the default chosen) and takes the copies; the pages go to the printer as a PDF of vector pages.
- `kitab --print <file> [--printer NAME] [--to FILE]` prints without a window, and Explorer's right-click Print uses it once Kitab is set up for the file type. On macOS and Linux it prints through CUPS, and `--to` keeps the PDF it would have sent.
- Delete annotations a PDF already has: the bin on a row of the Marks pane, or the eraser on the page. They are outlined in red until you save (Ctrl+S or the dock's Save, which counts them), when they are taken out of the file incrementally; the arrow on the row keeps one after all.
- Toolbar buttons in the title bar: Find, Draw and More (⋯) now sit beside the window buttons, and the dock keeps paging and zoom. Settings › Appearance › Toolbar puts each button in the title bar, the dock, or nowhere (More is always in one of the two). They act on the open tab and stay put however many tabs are open; in a narrow window only More stays up top and the rest go back to the dock.
- A status bar along the bottom of the page replaces the floating file info chip: format, file size, pages (lines in Markdown), word count and reading time for Markdown, and paper or text size on the left; your position (page 3 of 40, or how far through) and zoom on the right. Each item has a switch in Settings › Reading › Status bar, and Ctrl+I shows or hides the bar.
- Footnotes open beside their mark: clicking a note number (1, [2], *, †) in a book or PDF shows the note in a small card instead of jumping away; Go to note jumps (Alt+Left comes back), Esc or a click elsewhere closes it. Other links still jump.
- Book typography (Settings › Reading › Books): typeface (the book's own, serif, sans or mono), line spacing and margins for EPUB, MOBI, FB2 and text files, applied over the book's own styles. Pages and the contents' page numbers follow at once, at the same place in the book.
- Mermaid diagrams in Markdown are drawn: flowcharts, sequence, class, state, entity-relationship, Gantt, pie, mindmap, timeline and git graphs, in the theme's colours, sharp at any zoom. A diagram that can't be read shows its source and why. Drawn off the UI thread in pure Rust (no browser or JavaScript).
- Math in Markdown: `$$…$$` and ```math blocks are typeset (fractions, roots, sub- and superscripts, sums and integrals with limits, matrices and cases, Greek and symbols); inline `$…$` reads as one line of Unicode (πr², x₁ ≤ α). TeX that can't be read shows its source with a mark.
- Markdown live reload: when the Markdown file you're reading changes on disk (saved from another editor), Kitab shows the new version in place within a second, keeping your position. Only the tab on screen is checked; not while you edit in Kitab.
- Presentation mode (F5, or the palette): the document full screen on black, one page at a time fitted to the screen. Right, Down, Space, PgDn, a click or the wheel go forward; Left, Up, PgUp or a right click go back; Home and End jump; Esc or F5 ends it on the page you were showing. The next page is drawn ahead.
- keymap.json: your own keys on top of the defaults, Zed-style (`[{ "context": "Reader", "bindings": { "ctrl-k": "FindNext", "n": null } }]`, `//` comments allowed, null removes a key). Edit keymap.json (Settings › Shortcuts or the palette) creates one listing every action and opens it; saved changes apply when you switch back to Kitab. Mistakes show in a toast and keep the keys you had. The palette shows the keys in force.
- Command palette (Ctrl+K or Ctrl+Shift+P, or ⋯ › Command palette): every command by name with its keys; type a few letters ("gtp" finds Go to page), Up and Down to choose, Enter to run. Commands that need a document hide on Home.
- Settings › About: version, Check for updates (asks GitHub for the latest release; on start-up and every six hours, which Check on start-up turns off), and links to the source, changelog, issues, privacy policy, licence and notices. A newer release shows an Update button in the title bar with its notes, Later and Download (opens the release page).
- Settings › File types: whether Kitab is the default for PDF, EPUB, Markdown, MOBI, FB2, CBZ, XPS and text, with Set up on each type that isn't set up (Make default where another app has it), Set up all, Open Default apps, Explorer thumbnails status, and Remove to take Kitab's file types off your account. On Linux, Set up adds Kitab to your apps (with file-manager thumbnails) when no package did, and makes it the default through xdg-mime; Remove takes it out of mimeapps.list. On macOS, Set up makes Kitab.app the default through Launch Services, and Remove hands PDFs, EPUBs and text back to Preview, Books and TextEdit.
- Settings › Advanced: clear cached pages, clear reading history (keeps marks, bookmarks and open tabs; asks first), optimize the library database (shows the size before and after), and show the data folder.
- Choose the quick dock's buttons (Settings › Appearance › Dock items): sidebar, back and forward, zoom, fit, find, bookmark, draw, rotate and minimal mode. More and the hide chevron always stay.
- A Pages pane in the sidebar: thumbnails at each page's true shape, the current page ringed, bookmarked pages marked; only the visible ones render, and a click goes to the page.
- The file info chip folds to a small i (its chevron, or Ctrl+I) and a click on the i unfolds it, remembered across launches.
- Bookmarks: Ctrl+D (or the page's right-click menu) bookmarks the page, named after its chapter, and again removes it. Bookmarked pages carry a ribbon, and the sidebar's Bookmarks pane lists them. Re-flowing books don't take bookmarks yet.
- A Marks pane in the sidebar (the highlighter icon beside Contents): every mark and every annotation already in the PDF, in page order, with the words a highlight covers and a note's text; a click goes to the page, and Kitab's own marks can be deleted there. Export them to Markdown or CSV.
- Hide the quick dock to its edge (the chevron at its end, or Ctrl+.): it becomes a small handle, and a click on the handle or Ctrl+. brings it back. Remembered across launches.
- Highlight, underline or strike through selected text (H, or the right-click menu), and add notes and text boxes with the new Text and Note tools: notes are pins whose text shows when you point at them, and a click edits them. Typing works with input methods (Bangla, Arabic, CJK). In a PDF they save as Highlight, Underline, StrikeOut, Text and FreeText annotations.
- A file info chip at the bottom left: format, file size, pages and paper size (a book shows its text size, Markdown its lines and words); point at it for the file's location. Settings › Reading › File info hides it.
- Draw and mark up pages (Ctrl+Shift+D, or the pen in the dock): pen, highlighter, line, arrow, rectangle, ellipse and eraser, with six colours plus a picker of 84 more and any hex code (#RRGGBB or #RGB), three widths, undo and redo, and Shift for 45° lines, squares and circles. Marks are kept as you draw; in a PDF, Save in the dock (Ctrl+S) writes them into the file as standard annotations without touching the original bytes, so signatures stay valid. Comics, XPS and fixed-layout books keep their marks in Kitab. Settings › Reading › Drawing and markup turns the tools off.
- Fixed-layout EPUBs show one page per spread at their own size, like a PDF, and don't re-flow. In right-to-left books (Arabic, Hebrew, manga) the left arrow goes to the next page.
- Books (EPUB, MOBI, FB2, TXT) fill the window: pages re-flow when the window settles at a new size, and zoom changes the text size (8–32 pt, remembered; Ctrl+0 resets it). The reader keeps its place in the chapter.
- Kitab opens EPUB, MOBI, FB2, CBZ comics, XPS and plain-text files, with their contents lists, search and thumbnails. Books in Bangla, Arabic, Hebrew, Chinese, Japanese, Korean and other scripts use the system's fonts. Kindle KF8 (.azw3) books aren't supported yet, and image files are not opened.
- Tabs show an icon for the file's format: book, comic, text or page.
- Windows Explorer shows Kitab's thumbnails for PDF and Markdown once Kitab is the default app for them (`kitab_shell.dll`, registered with Settings › Reading › Default app). It never takes over another reader's thumbnails.
- File-manager thumbnails: `kitab --thumbnail` draws page 1 of a PDF, or a small page preview of a Markdown or text file (headings, lists, code, tables). Linux file managers use it through `dev.t21.kitab.thumbnailer`.
- Settings › Reading › Code colours picks the syntax palette for Markdown code blocks: Kitab (follows the theme), GitHub, One and Solarized (each with a light and a dark variant that follow the theme), Dracula, Monokai and Nord. Each card shows a small preview.
- Kitab has its app icon (a bookmark ribbon on amber) and document icons that name the format (PDF, Markdown, and EPUB, MOBI, FB2, CBZ, XPS, TXT for later). Settings › Reading › Default app registers Kitab for PDF and Markdown and opens Default apps; macOS and Linux packages declare the same types.
- Edit Markdown in place (Edit, or Ctrl+E): the source beside a live preview, with undo/redo, clipboard, input methods, list continuation, line numbers and Ctrl+S to save. Closing with unsaved changes asks first.
- Code blocks in Markdown have syntax colours that follow the theme (Rust, JavaScript and TypeScript, Python, Go, C and C++, C#, Java, shell, SQL, YAML, JSON, HTML, CSS and more).
- The sidebar has its own hide button in its header.
- Markdown files open in Kitab: GitHub-style tables, task lists, footnotes, code blocks with Copy, quotes, collapsible details, frontmatter shown as a properties card, local images, heading outline in the sidebar, links between files and to headings, find, zoom and session restore. Unsafe HTML, scripts and remote images are blocked.
- Arabic and Hebrew text now reads right to left in the interface and in Markdown (a fix in Kitab's copy of the UI toolkit).
- Opening a file while Kitab is running (double-clicking a PDF, say) adds a tab to the open window and brings it forward, instead of starting a second Kitab.
- A + button after the tabs opens the system Open dialog (Ctrl+O).
- The Settings window's left corners are properly rounded.
- Layout presets in Settings › Appearance: Full, or Minimal (no motion, flat surfaces, a compact dock with only zoom, find and ⋯, the page counter, sidebar closed) for a leaner, faster window. Change any part and it becomes Custom.
- Kitab remembers whether the sidebar was open (Ctrl+B, F12 or the dock's sidebar button) the next time it starts.
- Smoother scrolling through long and large PDFs: pages of one document render on several threads at once, a page shows a quick soft render while its sharp one draws (when that is faster), the next page in the scroll direction renders ahead, and pages you scroll past are no longer rendered after the fact.
- The header row is replaced by a quick dock floating over the page (sidebar, back/forward, zoom, fit, find, rotate, ⋯). Put it at the top, bottom (default, together with the page navigator), left or right in Settings › Appearance, and let it fade while you read.
- Tabs can be listed in the sidebar instead of along the top (Settings › Appearance › Tabs), with full titles and the page you're on.
- Minimal mode (F11): hide the tabs, sidebar, dock and page navigator for distraction-free reading; choose which in Settings › Reading. Point at the top edge for the window buttons and a way back.
- Find in document (Ctrl+F or /): hits highlighted on the pages, "3 of 41", F3 / Enter and Shift+F3 / Shift+Enter to step, match case (Alt+C) and whole word (Alt+W).
- Select text on the page by dragging, double-clicking a word or triple-clicking a line, and copy it with Ctrl+C or the right-click menu, which also offers Find for the selection. Copying follows the document's copy permission.
- Links in PDFs work: page links jump (Alt+Left comes back), web and mail links open in the browser after showing the address on hover. Other kinds of links are ignored.
- Many tabs: tabs shrink to share the bar, then the bar scrolls, the active tab stays in view, and an All tabs button lists them all.
- The page menu is shorter: back/forward, zoom and rotate are one row of icon buttons, and one "Save page as…" entry opens a dialog with the page, the format (PDF, image or text) and the image resolution.
- Long menus scroll instead of running off short windows.
- Save one page as a PDF, a PNG image (150 dpi) or plain text, from the page's right-click menu.
- Save pages as a new PDF (Ctrl+Shift+E): type pages and ranges such as 1-3, 7, 10-; works on password-protected PDFs while they are open.
- Merge PDFs: pick more files and save them, in order, after the open one as a new PDF.
- Split view: open a second document beside the first (Ctrl+\, "Open to the side" on a tab or Home card); click a pane to make it the active one.
- A toast reports saved files, with Open or Show in folder.
- Ink, a true-black theme for OLED screens.
- Accent presets (Theme, Amber, Rose, Blue, Emerald, Grape, Wine, Mono) and a custom accent with a hex field and a hue strip; every accent is adjusted per theme to stay visible.
- Settings › Shortcuts lists every keyboard and mouse shortcut (Ctrl+/).
- Right-click a page to copy its text, copy it as an image (150 dpi PNG) or copy its page number.
- Settings (Ctrl+,) with Appearance and Reading sections and live previews for themes, density, page navigator and page corners, saved to `settings.json`.
- Page navigator styles (Scrubber, Stepper, Counter, Hidden); the page number is a field you can type into (or press Ctrl+G); the scrubber track can be clicked and dragged.
- Optional rounded page corners (Square, Soft, Round).
- The ⋯ menu, and right-click menus for pages, tabs, Home cards and contents entries (copy file path, show in folder, close others, and more).
- Keyboard and mouse: Alt+←/→ and the mouse back/forward buttons for history, Ctrl+wheel zoom, Alt+1…9 tabs, Ctrl+PgUp/PgDn, Ctrl+F4, Ctrl+Shift+T reopen closed tab, F12 contents, middle-click to close a tab.
- Opening and closing motion for menus, Settings, the sidebar and its rows, tabs and Home cards, with a setting to turn it off.
- The reader opens PDFs through MuPDF, remembers each book's place, lists recent books on Home and restores the last session's tabs.
- Theme files for Dark, Light, Paper, Nord, Noctua and Vampire (`assets/themes/`), checked against DESIGN.md's contrast rules in tests.
- Project plan, design system and contributor rules (`docs/PLAN.md`, `DESIGN.md`, `AGENTS.md`).
- Test corpus: 17 PDF, 11 EPUB and 10 Markdown fixtures generated by `tests/fixtures/tools/generate_fixtures.py`, an `expected.json` oracle checked with MuPDF and pyHanko, and six real-world files fetched with pinned hashes.

### Fixed
- Books (EPUB, MOBI, FB2, text) read in the theme's colours: the page is the window's own surface and the text its reading colour, in every theme; pictures keep theirs. Fixed-layout books, comics, XPS and PDF stay on white paper.
- F11 is now Focus mode everywhere (menu, palette, dock, Settings), so it no longer shares a name with the Minimal layout preset.
- The signature card names what changed ("Comments added after signing" or "Changed after signing"), says the signed version is intact instead of seeming to contradict itself, labels Reason and Place, and offers Trusted certificates… whenever the signer isn't trusted.
- The update dialog's button says Skip this version, which is what it does.
- Vampire's error colour is orange, no longer nearly the accent; Light's search box has a visible edge; back and forward in the dock are plainly off when there's nowhere to go; the password sheet waits until both fields are filled before saying they don't match.
- The window appears finished: the tab and dock no longer slide in after it shows (they did for about 0.2 s, redrawing the window 30 times).
- Less memory: the next page is rendered ahead only once you start scrolling, pages kept in memory are capped lower, and after 20 s in the background, tabs you aren't looking at give back their rendered pages and MuPDF trims its cache. Opening a PDF without signatures no longer reads the whole file a second time to look for them.
- Opening no longer shows a stand-in window before the real one. The window is created off screen (DWM cloak), draws its first page, and then appears in one piece; if a page is slow it appears after 0.7 s anyway. Opening your last session doesn't flash Home first.
- Opening a document renders each visible page once (it was two or three times, plus a throwaway preview): the window's first page costs about 25 % less CPU and 20 MB less memory.
- Find highlights no longer hide the matched words in the Light and Paper themes.
- The password prompt of a locked PDF takes typing again (letters that are reader shortcuts, like j and k, were swallowed), focuses itself, and has an Open button.
- The dock fits the reading area at ordinary window sizes instead of scrolling: back and forward, rotate, fit and finally the sidebar button step aside as it narrows (their keys and the palette still work), and the page track shortens.
- The find bar sits below the markup bar when both are open, and the markup bar never runs past the reading area.
- The window can't be made smaller than 640 × 460, where the title bar, Home and Settings stop fitting.
- Error messages stay until closed, wrap to show the whole reason, and have a close button.
- Clicking beside a dialog you type into (Password, Sign, Print, Page tools, Save pages, collection name) no longer closes it and loses what you typed; Esc and Cancel still do.
- Opening a PDF and a Markdown file together no longer leaves the start-up splash on screen: a Markdown tab and Home close it, and it never stays more than about three seconds.
- Small windows no longer look broken: the dock stays inside the reading area and scrolls along its length (a mouse wheel over it scrolls it), the sidebar narrows to give the page room, and the window buttons always stay on screen.
- Fit width and fit page follow a window resize even when no new page has to be drawn.
- The Settings window shrinks to fit small windows instead of running off the left edge.

[Unreleased]: https://github.com/t21dev/kitab/compare/v1.1.1...HEAD
[1.1.1]: https://github.com/t21dev/kitab/compare/v1.1.0...v1.1.1
[1.1.0]: https://github.com/t21dev/kitab/compare/v1.0.1...v1.1.0
[1.0.1]: https://github.com/t21dev/kitab/compare/v1.0.0...v1.0.1
[1.0.0]: https://github.com/t21dev/kitab/compare/v0.9.1...v1.0.0
[0.9.1]: https://github.com/t21dev/kitab/compare/v0.9.0...v0.9.1
[0.9.0]: https://github.com/t21dev/kitab/compare/v0.8.1...v0.9.0
[0.8.1]: https://github.com/t21dev/kitab/compare/v0.8.0...v0.8.1
[0.8.0]: https://github.com/t21dev/kitab/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/t21dev/kitab/compare/v0.6.2...v0.7.0
[0.6.2]: https://github.com/t21dev/kitab/compare/v0.6.1...v0.6.2
[0.6.1]: https://github.com/t21dev/kitab/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/t21dev/kitab/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/t21dev/kitab/compare/v0.4.2...v0.5.0
[0.4.2]: https://github.com/t21dev/kitab/compare/v0.4.1...v0.4.2
[0.4.1]: https://github.com/t21dev/kitab/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/t21dev/kitab/compare/v0.3.10...v0.4.0
[0.3.10]: https://github.com/t21dev/kitab/compare/v0.3.9...v0.3.10
[0.3.9]: https://github.com/t21dev/kitab/compare/v0.3.8...v0.3.9
[0.3.8]: https://github.com/t21dev/kitab/compare/v0.3.7...v0.3.8
[0.3.7]: https://github.com/t21dev/kitab/compare/v0.3.6...v0.3.7
[0.3.6]: https://github.com/t21dev/kitab/compare/v0.3.5...v0.3.6
[0.3.5]: https://github.com/t21dev/kitab/compare/v0.3.4...v0.3.5
[0.3.4]: https://github.com/t21dev/kitab/compare/v0.3.3...v0.3.4
[0.3.3]: https://github.com/t21dev/kitab/compare/v0.3.2...v0.3.3
[0.3.2]: https://github.com/t21dev/kitab/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/t21dev/kitab/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/t21dev/kitab/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/t21dev/kitab/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/t21dev/kitab/releases/tag/v0.1.0
