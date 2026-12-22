### The interface's words, in English: the source every other language translates.
### A comment before a message says where it shows and what it is, for translators.

# This language's name, in itself, as the Language setting lists it.
language-name = English
## Words several places share.

# File menu item and the empty window's button: opens a PDF.
open = Open…
# File menu and main menu item: a submenu of the files closed most recently.
open-recent = Open recent
# Tab context menu and File menu item.
close-tab = Close tab
# All apps, a dialog's button that closes it doing nothing.
cancel = Cancel
# Tooltip of a small × button that closes a panel; also what the screen reader says.
close = Close
# Edit menu and the page's context menu: copies the selected text as Markdown (headings, lists, links, bold and italic).
copy-as-markdown = Copy as Markdown
# Edit menu and the page's context menu: copies the selected text.
copy = Copy
# Edit menu and the page's context menu.
select-all = Select all
# View menu and zoom menu: zoom so the page fills the view's width.
fit-width = Fit width
# View menu and zoom menu: zoom so the whole page shows.
fit-page = Fit page
# The zoom as a percentage, in the toolbar's zoom button (short).
zoom-percent = { $percent }%
# Context menu item and Settings button that shows a file in the file manager, on macOS.
reveal-finder = Show in Finder
# The same, on Windows.
reveal-explorer = Show in Explorer
# The same, on Linux.
reveal-folder = Show in folder
# Button that closes a panel when finished with it (the customiser, a note).
done = Done
## The window: tabs, toolbar, find bar, outline sidebar, empty window.

# Tooltip of the + button after the tabs, and the empty window's title.
open-a-pdf = Open a PDF
# A tab whose document is still opening (screen reader; one or two words).
tab-opening = Opening
# A tab whose document couldn't be opened (screen reader; short).
tab-failed = Couldn’t open
# A tab whose document has unsaved changes (screen reader; one word).
tab-edited = Edited
# A tab that needs attention (screen reader; short).
tab-attention = Needs attention
# The tab strip, as the screen reader names it.
tabs = Tabs
# Tooltip of the ≡ button at the titlebar's start that opens the app's main menu (GNOME's "Main Menu"); also what the screen reader says.
main-menu = Main menu
# Tab context menu.
close-other-tabs = Close other tabs
# Tab context menu: closes the tabs after this one (to its right in left-to-right languages).
close-tabs-right = Close tabs to the right
# Tab context menu: opens the tab's file again in a new tab, read and edited apart from the first.
duplicate-tab = Duplicate tab
mute-tab = Mute tab
unmute-tab = Unmute tab
# Tooltip of the toolbar button that shows or hides the sidebar.
sidebar = Sidebar
# After the go-to-page field: "[ 12 ] of 340".
goto-of = of { $count }
# Tooltip of the toolbar's page number, which turns into a go-to-page field.
go-to-page-help = Go to page
# Toolbar tooltip.
zoom-out-help = Zoom out
# Tooltip of the toolbar's zoom percentage, which opens the zoom menu.
zoom = Zoom
# Toolbar tooltip.
zoom-in-help = Zoom in
# Toolbar tooltip, and the find field's placeholder.
find = Find
# The find bar's count when the regular expression is invalid (short: about 15 characters).
find-invalid = Invalid pattern
# The find bar's count when nothing matches (short: about 15 characters).
find-no-matches = No matches
# The find bar, after the place of the match stepped to: the page it's on ("3 / 97 · page 12"); the same words as after "Table ·" in reading mode.
find-hit-page = page { $page }
# Find bar tooltip.
previous-match = Previous match
# Find bar tooltip.
next-match = Next match
# The find bar's second field, the text each match becomes: its placeholder and label.
replace-with = Replace with
# Find bar button: replace the match stepped to with the replace field's text.
replace-match = Replace
# Find bar button: replace every match.
replace-all = Replace all
# The find bar after a replace: how many matches were replaced ("Replaced 3").
replace-done = Replaced { $count }
# The find bar after a replace, after "Replaced 3 ·": how many matches couldn't be replaced; each reason follows on its own line.
replace-refused = { $count } not replaced
# The find bar's error pill: a replace couldn't run; why follows under it.
replace-failed = Couldn’t replace
# The find bar's chevron at the start of the find field: shows or hides the replace field (its tooltip and label).
replace-toggle = Replace
# Edit menu item and its shortcut: opens the find bar with its replace field.
replace-menu = Replace…
# The replace error pill, a reason under its title: replacing these matches would have moved the rest of their line.
replace-skipped-layout = { $count ->
    [one] { $count } match couldn’t be replaced without changing its line’s layout
   *[other] { $count } matches couldn’t be replaced without changing their lines’ layout
}
# The replace error pill, a reason under its title: these matches start on one line and end on the next.
replace-skipped-lines = { $count ->
    [one] { $count } match runs across two lines
   *[other] { $count } matches run across two lines
}
# The replace error pill, a reason under its title: these matches are partly in one text style, partly in another (bold and regular, two fonts).
replace-skipped-styles = { $count ->
    [one] { $count } match mixes text styles
   *[other] { $count } matches mix text styles
}
# The replace error pill, a reason under its title: these matches are in text the editor can't change yet (turned, right-to-left, an unusual font).
replace-skipped-text = { $count ->
    [one] { $count } match is in text that can’t be edited yet
   *[other] { $count } matches are in text that can’t be edited yet
}
# The replace error pill, a reason under its title: these matches couldn't be replaced for another reason.
replace-skipped-other = { $count ->
    [one] { $count } match couldn’t be replaced cleanly
   *[other] { $count } matches couldn’t be replaced cleanly
}
# The replace error pill, after a reason and " · ": the pages those matches are on ("pages 4, 5").
replace-pages = { $count ->
    [one] page { $pages }
   *[other] pages { $pages }
}
# The sidebar's outline (bookmarks) panel: its heading and the segmented control's choice.
outline = Outline
# Tooltip and Bookmarks menu item.
add-bookmark = Add bookmark
# Tooltip and Bookmarks menu item.
generate-outline = Generate outline
# Tooltip of the outline's search button, and the filter field's placeholder.
filter = Filter
# The outline's filter field, as the screen reader names it.
filter-outline-label = Filter the outline
# Under the filter field when no entry matches.
outline-no-matches = No entries match.
# While an outline is being generated.
outline-looking = Looking for headings…
# A document without bookmarks; $keys is the shortcut (⌘D).
outline-empty = No bookmarks. Add one for the page in view ({ $keys }), or generate an outline from the headings.
# An outline entry's disclosure triangle, as the screen reader names it.
collapse = Collapse
expand = Expand
# A filtered outline entry that matches (screen reader).
outline-row-matches = Matches
# Heading of the recently closed files in the empty window.
recent = Recent
# The start screen (no document open): under “Open a PDF” on the card files drop on; $keys is the shortcut (⌘O).
start-drop-hint = Drop files here, or press { $keys }
# The start screen's button that starts a document from the scanner.
start-scan = Scan…
# The start screen's button that opens a new untitled document of one blank page.
start-new-blank = New blank
# The start screen with no recent files: opens a two-page sample to try highlighting, filling and signing on.
start-try-sample = Try the sample
# The start screen: in the dashed tile beside the recent files' pages, where more PDFs can be dropped.
start-drop-pdfs = Drop PDFs here
# Under that tile (a press on it opens the file dialog).
start-open-another = Open another
# Under “Open another”; $keys is the shortcut (⌘O).
start-or-press = or press { $keys }
# Under the recent files' pages when not all of them fit; the rest are in the File menu's Open recent.
start-more-recent = { $count ->
    [one] { $count } more under Open recent
   *[other] { $count } more under Open recent
}
# Under a recent file's page: the folder it's in, and how many pages it has (pp: pages, abbreviated).
start-recent-detail = { $folder } · { $pages } pp
# A recent file's page count, as a screen reader says it.
start-recent-pages = { $count ->
    [one] { $count } page
   *[other] { $count } pages
}
# In place of the pages when a document can't be opened; $name is its file name.
cant-open = Can’t open { $name }
# Why a document couldn’t be opened, under “Can’t open”: the file is gone, unreadable for this user, a folder, empty, not a PDF, or damaged past repair; the error itself is behind Details.
open-missing = The file isn’t there any more. It may have been moved, renamed or deleted.
open-denied = You don’t have permission to read this file.
open-folder = This is a folder, not a PDF.
open-empty = The file is empty.
open-not-pdf = This file isn’t a PDF.
open-damaged = The file is damaged and can’t be repaired.
# A PDF cut short before any of its pages (only the start of a download, say).
open-truncated = The file is cut short: none of its pages are in the part that’s there.
open-unreadable = The file couldn’t be read.
# Under what failed (a document that can’t open, an error pill): shows the engine’s words.
open-details = Details
open-hide-details = Hide details
## Split view: two panes in the window, each showing a document, with a divider between them.

# A tab's and a link's context menu item: shows it in a second pane beside the current one. Also the heading of the new pane's list of documents, and the hint over the half of the window a dragged tab would open in.
open-in-split-view = Open in split view
# The new pane's title while the reader picks what it shows.
choose-a-document = Choose a document
# In the new pane's list: the document of the other pane again, to see two places in it.
this-document = This document
# Split menu (right-click on a pane's title bar or the divider): the two panes change places.
swap-sides = Swap sides
# Split menu: the panes one above the other.
stack-top-and-bottom = Stack top and bottom
# Split menu: the panes next to each other again.
side-by-side = Side by side
# Split menu: back to ordinary tabs, both documents staying open.
separate-views = Separate views
# Split menu: closes the pane on that side, the other taking the whole window.
close-left-pane = Close left pane
close-right-pane = Close right pane
close-top-pane = Close top pane
close-bottom-pane = Close bottom pane
# Tooltip of the button between the panes, under "Sync Scrolling", while scrolling is locked with the panes apart.
split-right-ahead = { $count ->
    [one] Right is { $count } page ahead
   *[other] Right is { $count } pages ahead
}
split-left-ahead = { $count ->
    [one] Left is { $count } page ahead
   *[other] Left is { $count } pages ahead
}
split-bottom-ahead = { $count ->
    [one] Bottom is { $count } page ahead
   *[other] Bottom is { $count } pages ahead
}
split-top-ahead = { $count ->
    [one] Top is { $count } page ahead
   *[other] Top is { $count } pages ahead
}
# In a pane's title bar when the window is too narrow for both panes: which one shows ("1 of 2"); click for the other.
split-pane-of = { $n } of 2
# Tooltip of that control.
split-other-pane = Show the other pane
## Compare: two versions of a document side by side, old on the left and new on the right, what changed marked on both.

# View menu item: compares the current document (new) with one picked next (old).
compare-with = Compare with…
# Split menu item: compares the two documents side by side.
compare = Compare
# Tab context menu item: compares that tab's document (old) with the current one (new).
compare-with-current-tab = Compare with current tab
# View menu and split menu item: back to a plain split, both documents staying open.
stop-comparing = Stop comparing
# View menu items and toolbar tooltips: go to the next or previous difference.
next-change = Next change
previous-change = Previous change
# Toolbar, while comparing: which difference is current, of how many.
change-n-of = { $n } of { $count }
# Toolbar, while comparing, before one is picked.
changes-count = { $count ->
    [one] { $count } change
   *[other] { $count } changes
}
# Toolbar: the documents are the same.
no-differences = No differences
# Toolbar, while the comparison runs.
comparing = Comparing…
# Pill over the pages while a large comparison runs.
comparing-percent = Comparing… { $percent }%
# Pill over the pages when few lines match.
little-in-common = These documents have little in common
# Sidebar panel listing the differences.
changes = Changes
# Top of that panel: how many of each kind.
changes-kinds = { $added } added · { $deleted } deleted · { $changed } changed · { $moved } moved
# Pane titles while comparing: which version is which (short).
old-side = Old
new-side = New
# Tooltip of the button between the panes while comparing: the panes keep matching text level.
synced-by-content = Synced by content
# Pills at the top of a page only one version has (short).
only-in-new = Only in new
not-in-new = Not in new
page-moved = Moved
page-changed = Page changed
# Rows of the Changes list and the change map's card: what changed, in a few words.
page-only-in-new = Page only in new
page-not-in-new = Page not in new
drawing-changed = Drawing changed
# $name is a form field's name; $old and $new its values.
field-changed = { $name }: ‘{ $old }’ → ‘{ $new }’
# $name is the kind of comment (Highlight, Note).
comment-changed = { $name } changed
words-replaced = ‘{ $old }’ → ‘{ $new }’
words-moved = ‘{ $text }’ moved
words-added = { $count ->
    [one] { $count } word added
   *[other] { $count } words added
}
words-added-text = ‘{ $text }’ added
words-deleted = { $count ->
    [one] { $count } word deleted
   *[other] { $count } words deleted
}
words-deleted-text = ‘{ $text }’ deleted
# The change map's card: the page under the pointer and its differences.
change-map-page = Page { $page } · { $count ->
    [one] { $count } change
   *[other] { $count } changes
}
## Settings.

# The Settings dialog's title, and the menu item (Settings…) without its ellipsis.
settings = Settings
# Heading of a group of settings.
troubleshooting = Troubleshooting
# A setting: write more detail into the log.
debug-logs = Debug logs
# Under "Debug logs".
debug-logs-about = More detail in the log, to help find a problem
# A setting's label: where the log file is, shown under it.
log-file = Log file
# In place of the log file's path when there's nowhere to write it.
log-not-written = Not written: there’s no log folder
## Menus: the macOS menu bar, the ≡ menu elsewhere. Their items also name the tools row's buttons (as tooltips, without the ellipsis).

# The menu bar's menus.
menu-file = File
menu-edit = Edit
menu-view = View
menu-bookmarks = Bookmarks
menu-window = Window

# All apps, saves the changes into the file: the desktop's File menu item; the phones' More menu item (iOS: also ⌘S); and the button of the question on closing a document with unsaved changes.
save = Save
# File menu item: saves the document under another name.
save-as = Save as…
# File menu item, enabled for a damaged file: saves a repaired copy of it (the damaged file stays as it is).
save-repaired-copy = Save repaired copy…
# File menu item: makes a smaller copy of the PDF (not a zip archive; Preview and other PDF software say "Reduce File Size").
reduce-file-size = Reduce file size…
# File menu item: protects the PDF with a password.
encrypt = Encrypt…
# File menu item: the document's title, author, dates and other information.
properties = Properties…
# File menu item: saves a print-ready PDF instead of printing.
save-as-pdf = Save as PDF…
# File menu item: opens the system print dialog.
print = Print…
# File menu: the submenu that saves the document's text in another format.
export = Export
# File ▸ Export item: saves the text as a plain text file.
export-text = Text…
# File ▸ Export item: saves the text as Markdown (headings, lists, tables, images).
export-markdown = Markdown…
# File ▸ Export item: saves the text as a Word document (headings, lists, tables, figures).
export-word = Word…
# File ▸ Export item: saves the document's tables as an Excel workbook.
export-excel = Excel…
# The Text… item's full name, in Settings ▸ Keyboard Shortcuts, and the title of its dialog.
export-as-text = Export as text
# The Markdown… item's full name, in Settings ▸ Keyboard Shortcuts, and the title of its dialog.
export-as-markdown = Export as Markdown
# The Word… item's full name, in Settings ▸ Keyboard Shortcuts, and the title of its dialog.
export-as-word = Export as Word
# The Excel… item's full name, in Settings ▸ Keyboard Shortcuts, and the title of its dialog.
export-as-excel = Export as Excel
# Export dialog: which pages to export.
export-pages = Pages
# Export dialog, Pages: every page.
export-pages-all = All
# Export dialog, Pages: the page in view.
export-pages-current = Current page
# Export dialog, Pages: the pages typed in the field below.
export-pages-range = Range
# Export dialog: the field for a page range; its placeholder shows the form.
export-range = Pages to export
export-range-example = 1-5, 8
# Export dialog: the page range can't be read; $count is how many pages the document has.
export-range-invalid = { $count ->
    [one] Type pages like 1-5, 8 (the document has one page).
   *[other] Type pages like 1-5, 8 (the document has { $count } pages).
}
# Export dialog, Markdown: save the figures' images as files next to the Markdown file.
export-images = Save images in a folder beside it
# Export dialog, Markdown: an invisible marker where each page starts.
export-page-marks = Mark where pages start
# Export dialog, Markdown: the title, author and dates at the top of the file.
export-front-matter = Add the document’s info at the top
# Export dialog, Text: how the text is laid out.
export-layout = Layout
# Export dialog, Text layout: one line per paragraph.
export-layout-paragraphs = Paragraphs
# Export dialog, Text layout: the page's lines as they are.
export-layout-lines = Lines as on the page
# Export dialog, Text layout: columns and indentation kept with spaces.
export-layout-keep = Keep layout
# Export dialog, Text: a page-break character between pages.
export-form-feeds = Separate pages with form feeds
# Excel export dialog: which tables go on a sheet.
export-sheets = Sheets
# Excel export dialog, Sheets: a sheet for each table.
export-sheets-table = Per table
# Excel export dialog, Sheets: a sheet for each page, its tables one under another.
export-sheets-page = Per page
# Excel export dialog, Sheets: every table on one sheet.
export-sheets-document = One sheet
# Export dialog: run text recognition on scanned pages first.
export-ocr = Recognise text in scanned pages
# Export dialog: the button that asks where to save, then exports.
export-button = Export…
# Export dialog: shown while exporting.
export-working = Exporting…
# Export dialog: exporting failed; $error says why.
export-failed = Couldn’t export: { $error }
# File menu item: the app's settings (macOS: in the app menu).
settings-menu = Settings…
# Edit menu item: undoes the last edit.
undo = Undo
# Edit menu item: redoes the edit undone.
redo = Redo
# Edit menu item: turns the selected pages a quarter turn counter-clockwise.
rotate-left = Rotate left
# Edit menu item: turns the selected pages a quarter turn clockwise.
rotate-right = Rotate right
# Edit menu item: copies the selected pages.
duplicate-pages = Duplicate pages
# Edit menu item: removes the selected pages.
delete-pages = Delete pages
# Edit menu item: adds an empty page.
insert-blank-page = Insert blank page
# Edit menu item: adds the pages of another PDF.
insert-from-file = Insert from file…
# Edit menu item: saves the selected pages as a new PDF.
extract-pages = Extract pages…
# Edit menu item: crops pages (hides what is outside a box).
crop = Crop…
# Edit menu item: changes the paper size of pages.
page-size = Page size…
# Edit menu item: places your signature on a page.
sign = Sign…
# Edit menu item: adds a watermark across the pages, or text at an edge (the Stamp tool puts stamps on a page).
stamp = Watermark…
# Edit menu item: adds page numbers or Bates numbers to pages.
number-pages = Number pages…
# Edit menu item: places a picture on the page.
add-image = Add image…
# Edit menu item: opens the find bar.
find-menu = Find…
# Edit menu item: goes to the next match.
find-next = Find next
# Edit menu item: goes to the previous match.
find-previous = Find previous
# View menu item.
zoom-in = Zoom in
# View menu item.
zoom-out = Zoom out
# View menu item: page layout: automatic pages per row as you zoom.
automatic-layout = Automatic layout
# View menu item: page layout: one page per row.
single-page = Single page
# View menu item: page layout: two pages side by side, as a book spread.
two-pages = Two pages
# View menu item: page layout: a grid of many small pages.
page-grid = Page grid
# View menu item: in two-page layout, shows page 1 alone on the right, like a book cover.
cover-page-alone = Cover page alone
# View menu item: spreads read right to left (for Arabic, Hebrew or Japanese books).
right-to-left = Right to left
# View menu item: asks for a page number.
go-to-page = Go to page…
# View menu item: goes back to the previous place in the document, as in a browser.
back = Back
# View menu item: goes forward again after Back.
forward = Forward
# View menu item: shows or hides the sidebar.
toggle-sidebar = Toggle sidebar
# View menu item: the sidebar shows page thumbnails.
pages = Pages
# View menu item, ⋯ menu item and the toolbar's right-click menu: chooses which tools the toolbar's group of tools shows.
customize-toolbar = Customize toolbar…
# View menu item and the ⋯ menu's last item: opens the command palette, a searchable list of every command.
all-commands = All commands…
# Edit menu: the submenu of the annotation tools (Highlight, Note, Draw…).
mark-up = Mark up
# Edit ▸ Mark up item and toolbar button: starts drawing on the pages with a pen, rectangles or arrows (a verb).
draw = Draw
# Edit ▸ Mark up item and toolbar button (short): adds a box of typed text to the page.
text-box = Add text
# The Text tool's full name, in tooltips and the command palette: adds a box of typed text to the page.
add-text-box = Add text box
# The Note tool's full name, in tooltips and the command palette: adds a note (a comment) to the page.
add-note = Add note
# View menu: the submenu of Split View's commands (two documents, or two places in one, side by side in the window); the tools row button and its tooltip.
split-view = Split view
# View ▸ Split View item: shows the document in two panes; again, back to one.
toggle-split-view = Toggle split view
# View ▸ Split View item: closes the focused pane, leaving the other one.
close-pane = Close pane
# View menu item, split menu item and tooltip of the button between the two panes: scrolling one pane scrolls the other by as much.
sync-scrolling = Sync scrolling
# View menu and split menu item: the other pane goes to the same page as the focused one, and their scrolling is locked.
match-pages = Match pages
# Bookmarks menu item.
rename-bookmark = Rename bookmark
# Bookmarks menu item.
delete-bookmark = Delete bookmark
# Right-click menu on several picked outline entries: deletes them all; $count is how many.
delete-bookmarks = { $count ->
    [one] Delete { $count } bookmark
   *[other] Delete { $count } bookmarks
}
# Bookmarks menu item: points the bookmark at the page and place in view now.
set-bookmark-to-current-view = Set bookmark to current view
# Bookmarks menu item: makes the bookmark a child of the one above.
indent-bookmark = Indent bookmark
# Bookmarks menu item: moves the bookmark one level up.
outdent-bookmark = Outdent bookmark
# Bookmarks menu item: opens every outline entry.
expand-all = Expand all
# Bookmarks menu item: closes every outline entry.
collapse-all = Collapse all
# Bookmarks menu item: searches the outline.
filter-outline = Filter outline
# Bookmarks menu item: makes an outline from the contents pages' links.
generate-outline-from-contents = Generate outline from contents
# Bookmarks menu item: makes an outline from the headings.
generate-outline-from-headings = Generate outline from headings
# Bookmarks menu item: keeps the generated outline.
use-generated-outline = Use generated outline
# Bookmarks menu item: drops the generated outline.
discard-generated-outline = Discard generated outline
# Window menu item.
show-next-tab = Show next tab
# Window menu item.
show-previous-tab = Show previous tab
# File menu item in the ≡ menu (Windows): closes the app.
exit = Exit
# File menu item in the ≡ menu (Linux): closes the app.
quit = Quit

## The toolbar's group of tools, its menus, its customiser, the command palette, and the page layout popover.

# Tooltip of the toolbar's ⋯ button and the page strip's ⋯ button, which open more commands (short).
more = More
# A heading in the toolbar's ⋯ menu, over Image…, Stamp…, Page numbers… and Scan pages… (things added to pages).
more-add = Add
# A heading in the toolbar's ⋯ menu, over Reduce file size…, Encrypt… and Print… (jobs on the whole file).
more-document = Document
# Tooltip of the small ▾ button beside a toolbar tool, which opens its options; $name is the tool (Highlight).
tool-options = { $name } options
# Drawing's tools: draws freehand lines (the drawing pill and the Draw ▾ menu).
pen = Pen
# Checkbox in the customiser, and an item of the toolbar's right-click menu: shows each tool's name beside its icon.
show-tool-labels = Show tool labels
# Checkbox in the customiser, and an item of the toolbar's right-click menu: draws toolbar icons at a larger size for high-resolution screens.
large-toolbar-icons = Large icons
# The command palette's search field, empty.
search-commands = Search commands
# The command palette when nothing matches what's typed.
no-commands = No commands match
# A tile in the customiser, as the screen reader names it; $name is a tool (Rotate Left).
tools-add = Add { $name }
# Tooltip of a tile in the customiser; $name is a tool.
tools-add-help = Drag into the toolbar, or click to add { $name }
# The customiser's one-line note (it's cut short if too long: keep it short).
tools-customize-note = Drag tools into the toolbar, or out of it.
# Customiser button: back to the toolbar's tools as they come.
reset-to-default = Reset to default
# The strip of page commands beside the sidebar: how many pages are selected.
pages-selected = { $count ->
    [one] { $count } page
   *[other] { $count } pages
}
# Button in the strip of page commands beside the sidebar: turns the selected pages a quarter turn clockwise.
rotate = Rotate
# Tooltip of the toolbar's page layout button, and its popover's name.
page-layout = Page layout
# Over the Auto · 1 · 2 · 4 · 8 · 16 choice in the page layout popover.
pages-per-row = Pages per row
# First option in the pages per row control: zooming out switches to more pages per row automatically.
pages-per-row-auto = Auto
## Markup mode: its row of annotation tools (each a tooltip; short), colours and notes.

# Tooltip of the colour swatch, and its popover's name.
colour = Colour
# Annotation colours: tooltips of the swatches.
colour-yellow = Yellow
colour-green = Green
colour-blue = Blue
colour-purple = Purple
colour-red = Red
colour-black = Black
# A rectangle's fill colour (with the six above): white, to cover what's under it.
colour-white = White
# Markup tool: highlight text, as with a highlighter pen.
markup-highlight = Highlight
# Markup tool: underline text.
markup-underline = Underline
# Markup tool: strike text through.
markup-strike-through = Strike-through
# Markup tool: a sticky note on the page; also the note editor's placeholder and name.
markup-note = Note
# Markup tool: draws a rectangle.
markup-rectangle = Rectangle
# Markup tool: draws an ellipse (a circle with Shift).
markup-ellipse = Ellipse
# Draw's pill with Rectangle, and a picked rectangle's menu: the colour inside it (a noun).
markup-fill = Fill
# The first fill choice: no fill, the rectangle is its outline alone.
markup-fill-none = None
# Markup tool: draws an arrow.
markup-arrow = Arrow
# Markup tool: draws a straight line.
markup-line = Line
# The toolbar while drawing, and a picked drawing's menu: how thick its lines are (pick 1 to 8 pt).
markup-line-width = Line width
# Markup tool: marks areas whose content is permanently removed (redaction).
markup-redact = Redact
# Markup tool: changes the words of a line of the page's text.
markup-edit-text = Edit text
# A picked text box's strip: its text's size in points, from presets.
markup-text-size = Size
# A text box's menu and options: its font family.
markup-text-font = Font
# The field a text box is typed in where it sits, for screen readers.
markup-text-box = Text box
# Arrow keys on a picked annotation: moves it a point (ten with Shift).
markup-move-left = Move left
markup-move-right = Move right
markup-move-up = Move up
markup-move-down = Move down
# Tooltip of the trash button in a note's editor.
markup-delete-note = Delete note
## Editing pages: the sidebar's thumbnails, crop mode, Page Size, saving and the errors editing reports.
## { $error } is a technical reason in English from the PDF engine; keep it as it is.

# A page thumbnail, as the screen reader names it; also a new bookmark's name.
page-n = Page { $n }
# Over a page the engine couldn't draw (the rest of the document still works).
page-failed = Couldn’t draw this page
# Details when image export or printing stops rather than give a partial page.
page-incomplete = Couldn’t draw the entire page. Try a lower resolution.
# Page thumbnails' context menu: copies the selected pages.
pages-duplicate = Duplicate
# Page thumbnails' context menu: deletes the selected pages.
pages-delete = Delete
# Page thumbnails' context menu: saves the selected pages as a new PDF.
pages-extract = Extract…
# A form field's label: which pages (This Page, All, Odd, Even, Range).
pages-field = Pages
# Crop mode and Page Size: which pages an action applies to (a segmented control; very short).
scope-this-page = This page
scope-all = All
scope-odd = Odd
scope-even = Even
# A page range the user types (1-3, 7).
scope-range = Range
# Crop mode: before the page choice.
crop-apply-to = Apply to
# Crop mode's note when the box lies outside the chosen pages.
crop-misses-pages = The box misses those pages
# What Crop says, in the row, when no box has been dragged yet.
crop-needs-box = Drag a box on the page first
# Crop mode's one-line note (short).
crop-note = Hides what’s outside the box. Redact removes content.
# Crop mode button: fits the box to what the page draws.
crop-fit-to-content = Fit to content
# Crop mode button: removes the page's crop.
crop-reset = Reset crop
# Crop mode's button that applies the crop.
crop-button = Crop
# Its tooltip: "Return" is the key.
crop-button-help = Return. Hides what’s outside the box; Redact removes content
# The Page Size dialog's title.
page-size-title = Page size
# Under its title.
page-size-about = Puts pages on other paper. Scaled to fit, everything stays; kept at its size, what’s past the new edge is hidden.
# Field label: the paper size.
page-size-size = Size
# Paper sizes: US Letter and US Legal paper.
paper-letter = Letter
paper-legal = Legal
# A paper size the user types.
paper-custom = Custom
page-size-width = Width
page-size-height = Height
# Label of the mm · in · pt choice.
page-size-unit = Unit
# Field label: what happens to the page's content.
page-size-content = Content
# Content choice: the content shrinks or grows to the new paper.
page-size-scale-to-fit = Scale to fit
# Content choice: the content keeps its size, centred on the new paper.
page-size-keep-centred = Keep size, centred
# The dialog's note.
page-size-note = { $count ->
    [one] On { $count } page. Each page keeps its orientation.
   *[other] On { $count } pages. Each page keeps its orientation.
}
# When the typed size is out of range.
page-size-invalid = Type a width and height between ¼ inch and 200 inches
# The dialog's button.
page-size-change = Change size
# All apps, the question when closing a document with unsaved changes (the phones: Back); $name is its title.
save-changes = Save changes to “{ $name }”?
# All apps, under that question.
save-changes-about = Your changes are lost if you don’t save them.
# All apps, that question's button (the danger colour): closes without saving.
dont-save = Don’t save
# All apps, the title of the dialog when the document's file changed (another app, a sync) since the unsaved changes on it; $name is its file name.
file-changed = Another app changed “{ $name }”
# All apps, under that title; “save a copy” and “save anyway” are its buttons.
file-changed-about = Your unsaved changes are still here. Save a copy to keep both versions, or save anyway to replace the other app’s version with yours.
# All apps, a button that saves the document with its changes to a new file, chosen in the system's picker; the file stays as it is (that dialog, the moved-file notice, a failed save).
save-copy = Save a copy…
# All apps, the changed file's dialog's button: writes the version with the unsaved changes over the changed file.
save-anyway = Save anyway
# All apps, the changed file's dialog's button (the danger colour): drops the unsaved changes and shows the file as it is now.
discard-changes = Discard changes
# Both apps, the notice over the pages when the document's file was moved or deleted while it had unsaved changes (they're shown, kept with their journal); its button is Save a copy…; $name is its file name.
file-missing = “{ $name }” was moved or deleted. Your unsaved changes are still here: save a copy to keep them.
# Both apps, the warning under the bar while unsaved changes can't be written to the app's journal (the device's storage is full, or its folder can't be written); it goes once a write works.
journal-failed = Storage is full, so unsaved changes can’t be kept safe. Free up some space.
# Both apps, the password prompt's text under its title when the document's file is gone and it's the unsaved changes, sealed with its password, that it opens; $name is its file name.
password-changes-body = “{ $name }” was moved or deleted, but your unsaved changes are kept. Enter its password to get them back.
# The save dialog's title.
save-as-title = Save as
# The save dialog's title for Save Repaired Copy….
save-repaired-copy-title = Save repaired copy
# The suggested name of a damaged file's repaired copy; $name is the file's name without .pdf.
repaired-copy-name = { $name } (repaired).pdf
# A quiet notice under the pages of a damaged file, beside a Save Repaired Copy… button; $app is the app's name.
repaired-notice = This file was damaged. { $app } repaired it for viewing; the file on disk is unchanged.
# The open dialog's title when inserting pages from another PDF.
insert-dialog-title = Insert pages from
# The save dialog's title when extracting pages.
extract-dialog-title = Extract pages to
# The suggested name of the extracted pages' file; $name is the document's name.
extract-file-name = { $name } (pages).pdf
# The open dialog's title when adding an image to a page.
add-image-title = Add image
# The open dialog's filter for image files.
images-filter = Images
# The name of a new document made from images, before it's saved.
untitled = Untitled
untitled-n = Untitled { $n }
# Errors, shown in the sidebar or a dialog.
cant-edit = Can’t edit { $name }: { $error }
cant-show-edit = Can’t show the edit: { $error }
needs-a-page = A document needs at least one page
cant-insert = Can’t insert { $name }: { $error }
cant-save = Can’t save { $name }: { $error }
# Desktop, why Save As over a file didn't save: another tab shows that file with unsaved changes (after cant-save's colon, lowercase).
save-as-open-elsewhere = it’s open in another tab with unsaved changes
not-saved-appended = Not saved: { $name } would have been appended to, not rewritten
not-saved-doesnt-open = Not saved: the result doesn’t open ({ $error })
# $got is how many pages the saved result has, $want how many it should have.
not-saved-page-count = { $got ->
    [one] Not saved: the result has one page instead of { $want }
   *[other] Not saved: the result has { $got } pages instead of { $want }
}
# $sample is the text that remains.
not-saved-redactions = { $count ->
    [one] Not saved: { $count } character remains under the redactions (“{ $sample }”)
   *[other] Not saved: { $count } characters remain under the redactions (“{ $sample }”)
}
not-saved-unchecked = Not saved: the result couldn’t be checked ({ $error })
cant-read = Can’t read { $name }: { $error }
cant-add = Can’t add { $name }: { $error }
cant-add-images = Can’t add the images: { $error }
cant-make-from-images = Can’t make a document from the images: { $error }
outline-still-reading = The outline is still being read; try again in a moment.
outline-no-contents = No contents pages with links found to make an outline from.
outline-no-headings = No headings found to make an outline from.
outline-cant-make = Can’t make an outline: { $error }
## Document dialogs: Reduce File Size, Encrypt and passwords, Properties; sizes and dates.

# Button that applies a dialog's changes.
apply = Apply
# File sizes; $size is a number already formatted for the language.
size-mb = { $size } MB
size-kb = { $size } KB
size-bytes = { $count ->
    [one] { $count } byte
   *[other] { $count } bytes
}
# Short month names, for dates such as "1 May 2024".
month-1 = Jan
month-2 = Feb
month-3 = Mar
month-4 = Apr
month-5 = May
month-6 = Jun
month-7 = Jul
month-8 = Aug
month-9 = Sep
month-10 = Oct
month-11 = Nov
month-12 = Dec
# A date: $day and $year are numbers, $month a short month name from above. Order them as the language writes dates.
date = { $day } { $month } { $year }
# A date with its time of day ($time is already formatted, maybe with a time zone).
date-time = { $date }, { $time }
# The Reduce File Size dialog's title.
reduce-title = Reduce file size
# Under its title; $name is the document's name.
reduce-about = A smaller copy of “{ $name }”, checked to open with every page.
# The compression levels (a segmented control; one word each).
reduce-lossless = Lossless
reduce-balanced = Balanced
reduce-smallest = Smallest
# The compression choice, as the screen reader names it.
reduce-compression = Compression
# What each level does.
reduce-lossless-about = Streams are packed and recompressed; the pages look exactly the same.
reduce-balanced-about = Also: images finer than 150 dpi are scaled down and saved as JPEG, good for reading and printing.
reduce-smallest-about = Also: images finer than 72 dpi are scaled down and saved as JPEG at lower quality, for the screen.
# While the smaller copy is made.
reduce-working = Working out the size…
reduce-cant = Can’t compress: { $error }
# $size is the file's size (12.5 MB).
reduce-no-smaller = { $size } now; compressing wouldn’t make it smaller.
# $before and $after are sizes, $percent a number: "12.5 MB → 3.1 MB, 75% smaller".
reduce-smaller = { $before } → { $after }, { $percent }% smaller
# The fourth choice beside the levels: a copy made to fit under a size, such as an upload limit
# (one or two short words, as short as the levels' names).
reduce-target = Target size
# What it does.
reduce-target-about = The finest copy that fits under the size picked: images are scaled down and saved as JPEG only as far as it takes, never below 72 dpi.
# The sizes to fit under (1 MB, 2 MB, 5 MB, 10 MB) and the field for another, as the screen reader names them.
reduce-target-sizes = Size to fit under
# The field for another size to fit under; a number alone is in MB.
reduce-target-other = Other size
# Under that field while what's typed isn't a size; the units as size-mb and size-kb show them.
reduce-target-invalid = Enter a size like 2 MB or 500 KB
# $before and $after are sizes, $percent a number, $target the size picked: "12.5 MB → 1.9 MB, 85% smaller, under 2 MB".
reduce-target-met = { $before } → { $after }, { $percent }% smaller, under { $target }
# The file already fits, so nothing is offered to save; $size is its size, $target the size picked.
reduce-target-already = { $size } now; already under { $target }.
# Nothing readable fits: $after is the smallest readable copy's size, $target the size picked.
reduce-target-missed = Smallest readable copy is { $after }, still over { $target }
# Said in the Reduce File Size dialog when the document is digitally signed: the copy is a
# rewrite, so it has no signature; the signed file itself is untouched.
reduce-signed = Reducing removes the digital signature; Save copy keeps the signed file.
reduce-unsaved-kept = Your unsaved changes are saved with it.
# Button: saves the smaller copy.
reduce-save-copy = Save copy…
# The save dialog's title.
reduce-save-title = Save reduced copy
# The smaller copy's suggested name; $name is the document's name.
reduce-file-name = { $name } (reduced).pdf
# Why a compressed copy was refused; $got is how many pages it has, $want how many it should have.
result-page-count = { $got ->
    [one] the result has one page instead of { $want }
   *[other] the result has { $got } pages instead of { $want }
}
result-doesnt-open = the result doesn’t open ({ $error })
cant-write = Can’t write { $name }: { $error }
not-saved = Not saved: { $error }
# The Encrypt dialog's title; $name is the document's name.
encrypt-title = Encrypt “{ $name }”
encrypt-about = Anyone who opens it will need the password (AES-256). A forgotten password can’t be recovered.
# The dialog's button that encrypts.
encrypt-button = Encrypt
# Field label, and the title of an encrypted document's dialog.
password = Password
# Field label: the password typed again.
password-verify = Verify
# Under the title of an encrypted document's Password dialog.
password-dialog-about = “{ $name }” needs a password to open. Type a new one to change it, or remove it so anyone can open it.
password-change = Change password
password-remove = Remove password
password-needed = Type a password.
passwords-differ = The passwords don’t match.
# The dialog asking for a password to open a document.
# The password dialog, for a locked (encrypted) file the person or an agent opens: its title; $name the file’s.
password-locked = { $name } is locked
# Under it when an agent asked to open the file; $agent its name (OpenCode, Claude), $app this app’s.
password-agent-waiting = { $agent } is waiting to open it. Your password stays in { $app }.
# Under the field, quietly, after a wrong password.
password-didnt-work = That password didn’t work
# The eye in the field: what’s typed shown, or hidden again.
password-show = Show password
password-hide = Hide password
# The button that opens the file with the password.
password-unlock = Unlock
# Under the title when the person opened the file.
password-protected-about = Type its password to open it.
# The Properties dialog's title.
properties-title = Properties
# The document's own information, as fields and facts.
meta-title = Title
meta-author = Author
meta-subject = Subject
meta-keywords = Keywords
# The application that made the document.
meta-application = Application
# The software that wrote the PDF.
meta-producer = Producer
meta-created = Created
meta-modified = Modified
meta-pdf-version = PDF version
meta-size = Size
# The Password fact: the document is encrypted.
meta-password-yes = Yes (AES)
meta-password-none = None
## The Number Pages and Stamp dialogs.

# Their titles; the Number Pages title is also its button.
number-pages-title = Number pages
number-pages-about = Page numbers, or Bates numbers for legal productions, drawn on the pages.
stamp-title = Watermark
stamp-about = A watermark across the pages, or a stamp at an edge.
# The Watermark dialog's button.
stamp-add = Add watermark
# Field labels.
stamp-style = Style
stamp-format = Format
stamp-position = Position
stamp-size = Size
stamp-opacity = Opacity
stamp-text = Text
# A prefix before Bates numbers (ABC-000123).
stamp-prefix = Prefix
# The first number.
stamp-start-at = Start at
# How many digits Bates numbers have.
stamp-digits = Digits
# Number Pages' styles (a segmented control): plain page numbers, or Bates numbering for legal documents.
stamp-page-numbers = Page numbers
stamp-bates = Bates
# Stamp's styles: a large faint text across the page, or a stamp at an edge.
stamp-watermark = Watermark
stamp-stamp = Stamp
# Page number formats, drawn on the pages: $n is the page's number, $pages how many there are.
stamp-format-page = Page { $n }
stamp-format-of = { $n } of { $pages }
# Under the stamp's text field: $page, $pages and $file are codes the user types, shown as they are.
stamp-text-help = { $page }, { $pages } and { $file } are filled in.
# Where on the page (a 3 × 3 grid of buttons; tooltips).
at-top-left = Top left
at-top = Top
at-top-right = Top right
at-left = Left
at-centre = Centre
at-right = Right
at-bottom-left = Bottom left
at-bottom = Bottom
at-bottom-right = Bottom right
# Which pages (a segmented control).
stamp-all-pages = All pages
stamp-selected-pages = { $count ->
    [one] Selected page
   *[other] { $count } selected pages
}
# The dialog's preview of a page, and its placeholder.
stamp-preview = Preview
stamp-on-pages = { $count ->
    [one] On { $count } page.
   *[other] On { $count } pages.
}
stamp-start-invalid = Start at takes a whole number.
stamp-digits-invalid = Digits takes 1 to 12.
stamp-text-needed = Type the stamp’s text.
# What a watermark is made of (a segmented control: Text or Image), and for an image the file dialog's title.
stamp-source = Watermark from
stamp-image-title = Choose an image
stamp-image-needed = Choose an image first.
# How far an image watermark is turned, in degrees (a slider).
stamp-rotation = Rotation
# A checkbox: the image is drawn beneath the page's text and pictures, not over them.
stamp-behind = Behind the page’s content
## Signing, redaction and Edit Text.

# Button that empties a drawing or a set of marks.
clear = Clear
# The markup row's Sign button (tooltip).
sign-help = Sign
# The Sign popover, as the screen reader names it: the saved signatures.
sign-signatures = Signatures
# Hint while placing a signature.
sign-click-where = Click where the signature goes
# A saved signature, as the screen reader names it.
sign-signature-n = Signature { $n }
# Its tooltip.
sign-place = Place on a page
sign-delete = Delete signature
sign-create = Create signature…
# The New Signature dialog.
sign-new-title = New signature
sign-new-about = Draw it, type it, or use a picture of it. It’s placed on the page as you see it here.
# Where the signature comes from (a segmented control; one word each).
sign-from = Signature from
sign-draw = Draw
sign-type = Type
sign-image = Image
# On the pad, under the line one signs on.
sign-here = Sign here
# The drawing area, as the screen reader names it.
sign-pad = Signature pad
sign-typed-empty = Your name, as a signature
sign-image-empty = A photo or scan of your signature on light paper
# The ink colour choice, as the screen reader names it.
sign-ink = Ink
sign-name = Name
sign-your-name = Your name
sign-image-note = The paper is taken out; only the ink is placed.
sign-choose-image = Choose image…
sign-choose-image-title = Choose a signature image
sign-kept-here = Kept on this computer only.
sign-save = Save signature
# What Save signature says, under the pad, when there's nothing to save yet.
sign-need-drawing = Draw your signature in the box first.
sign-need-name = Type your name first.
sign-need-image = Choose a picture of your signature first.
sign-no-folder = There’s no folder to keep signatures in on this computer.
sign-cant-keep = Can’t keep the signature: { $error }
sign-cant-use = Can’t use { $name }: { $error }
# The Redact tool's row.
redact-drag = Drag to mark an area
redact-marked = { $count ->
    [one] { $count } area marked
   *[other] { $count } areas marked
}
# Button: marks the current search hit for redaction.
redact-mark-hit = Mark hit
redact-mark-hit-help = Mark the current search hit
# Button: marks every search hit; $count is how many.
redact-mark-all = Mark all { $count }
redact-mark-all-help = Mark every search hit
redact-apply-ellipsis = Apply redactions…
# The question before redacting.
redact-confirm = { $count ->
    [one] Apply { $count } redaction?
   *[other] Apply { $count } redactions?
}
redact-about = The text, image pixels and annotations under the marked areas are removed and covered in black. Once you save, they’re gone from the file; until then, Undo brings them back.
# Its button.
redact-apply = Apply redactions
# Pill while filling a form in a certified document (signed by its author, allowing form filling).
form-certified = This document is certified: filling its form may invalidate the certification
# Pill while filling a form in a certified document that allows no changes at all.
form-certified-locked = This document is certified against any change: filling its form invalidates the certification
# The Apply Redactions question, a short note: content that can't be removed exactly from under a mark (a pattern, a shading, deeply nested drawings) is replaced by an image of that part of the page, with the marks blank.
redact-pictures = Where something can’t be removed exactly, that part of the page becomes a picture.
# The Apply Redactions question, when the marked text is also in bookmark titles or the document's properties (title, author, XMP metadata), which redaction doesn't otherwise touch.
redact-hidden = { $count ->
    [one] A bookmark or a document property holds the marked text too.
   *[other] { $count } bookmarks or document properties hold the marked text too.
}
# Check box under redact-hidden: also take the marked text out of those bookmarks and properties.
redact-remove-hidden = Remove it from them too
redact-not-applied = Not applied.
redact-not-applied-because = Not applied: { $error }
redact-unchecked = Not applied: the result couldn’t be checked ({ $error }).
# $sample is the text that remains.
redact-left = { $count ->
    [one] Not applied: { $count } character under the marks couldn’t be removed (“{ $sample }”). The text may be drawn in a way the redactor can’t rewrite yet.
   *[other] Not applied: { $count } characters under the marks couldn’t be removed (“{ $sample }”). The text may be drawn in a way the redactor can’t rewrite yet.
}
# Edit Text's note under the line; $chars are quoted characters, $font and $other font names.
text-cant-set = { $chars } can’t be set: neither { $font } nor the standard fonts have it
# Under a text box being typed in, in the danger colour: $chars are quoted characters no font on the computer has, so the text can't be kept.
text-box-cant-set = { $chars } can’t be set: no font on this computer has it
text-substituted = { $chars } isn’t in the embedded { $font }: set in { $other } instead
text-embedded = { $font } (embedded)
text-not-embedded = { $font } (not embedded: readers draw their own)
# Edit text: the line as typed reaches past where the lines above and below it end, or into the text beside it.
text-past-edge = Runs past the edge of the text around it


## Stamps: the Stamp tool beside Sign, its library and the New Stamp dialog. A stamp is an annotation (Approved, a company seal) moved, turned and deleted like one; Edit ▸ Stamp… is text written into the page.

# Edit menu item and toolbar button: puts a stamp on the page.
stamps = Stamp
# The toolbar's Stamp button (tooltip).
stamps-help = Put a stamp on the page
# The Stamp popover, as the screen reader names it.
stamps-library = Stamps
# The popover's two groups: the built-in stamps, and the ones the person made.
stamps-standard = Standard
stamps-mine = Mine
# The popover's last button.
stamps-new = New stamp…
# The pill over the pages while a stamp waits to be placed.
stamps-click-where = Click where the stamp goes, or press Return for the middle of the page
# A placed stamp as the screen reader names it; $words are its words or its name.
stamps-named = Stamp: { $words }
# A library cell's tooltip.
stamps-place = Place on a page
# The eight standard stamps' words, written as the language writes them on a rubber stamp.
stamp-approved = Approved
stamp-rejected = Rejected
stamp-draft = Draft
stamp-final = Final
stamp-confidential = Confidential
stamp-received = Received
stamp-reviewed = Reviewed
stamp-for-comment = For comment
# The New Stamp dialog.
stamps-new-title = New stamp
stamps-new-about = Words with a date, your name or the page filled in when placed, or an image such as a company seal.
# What it's made of (a segmented control).
stamps-from = Stamp from
stamps-text = Text
stamps-image = Image
# The stamp's words; lines after the first are set smaller.
stamps-words = Words
stamps-words-empty = Paid
# Buttons that put a field into the words, filled in when the stamp is placed.
stamps-add = Add
stamps-field-date = Date
stamps-field-name = Name
stamps-field-page = Page
stamps-border = Border
stamps-border-none = None
stamps-border-box = Box
stamps-border-double = Double
stamps-choose-file = Choose file…
stamps-choose-title = Choose a stamp image
# What the paper around an image does: taken out (a photo or scan) or kept (a picture with its own transparency).
stamps-background = Background
stamps-background-remove = Remove
stamps-background-keep = Keep
stamps-opacity = Opacity
# The stamp's name in the library.
stamps-name = Name
stamps-image-empty = A PNG, JPEG or PDF page, or an image you copied
stamps-save = Save stamp
stamps-need-words = Type the stamp’s words first.
stamps-need-image = Choose an image or paste one first.
stamps-no-image = There’s no image on the clipboard.
stamps-cant-use = Can’t use { $name }: { $error }
stamps-cant-keep = Can’t keep the stamp: { $error }
# A placed stamp's menu and its strip.
stamps-turn = Turn 90°
stamps-opacity-menu = Opacity…
stamps-save-mine = Save to my stamps
stamps-repeat-all = Repeat on all pages
stamps-apply-all = Apply to all pages…
stamps-saved = Saved to your stamps.
# Settings ▸ General ▸ Stamps.
stamps-settings = Stamps
stamps-your-name = Your name
stamps-your-name-about = Standard stamps carry it with the date.
stamps-file = Your stamps
stamps-file-about = Keep them in one file to use on another computer or phone.
stamps-export = Export…
stamps-import = Import…
stamps-export-title = Export your stamps
stamps-import-title = Import stamps
stamps-file-filter = Stamps
stamps-exported = Your stamps are in { $name }.
stamps-imported = { $count ->
    [one] One stamp imported.
   *[other] { $count } stamps imported.
}
stamps-cant-file = Can’t do that: { $error }
# Keys for a stamp picked on the page, or waiting to be placed (Settings ▸ Keyboard shortcuts).
picked-grow = Make the picked stamp bigger
picked-shrink = Make the picked stamp smaller
stamps-turn-right = Turn the stamp 15° clockwise
stamps-turn-left = Turn the stamp 15° anticlockwise
stamps-place-middle = Put the stamp in the middle of the page

# Edit Text: the hint (a paragraph or a line), the bar under a paragraph (splitting and joining blocks,
# when it doesn't fit below, closing up), and the signed document notice. $why is the
# editor's reason (in English), $alt a key's name, $size a type size.
text-click-block-mac = Click a paragraph or line to change its text, ⌥-click for one line
text-click-block = Click a paragraph or line to change its text, { $alt }-click for one line
text-line-only = Changed a line at a time: { $why }
text-split = Split before this line
text-join = Join with the next
text-wont-fit = It doesn’t fit in the space below it
text-fit = Fit ({ $size } pt)
text-fit-none = A tenth smaller, it still doesn’t fit
text-overlap = Let it overlap
text-close-up = Close up the space
signed-notice = Digital signatures detected, not verified. Editing page content invalidates them.
signed-save-about = Saving these changes will invalidate the digital signatures. Save a copy to keep the signed original.
signed-copy-name = { $name } (copy).pdf
## Recovery of unsaved changes, the window, status pills, keys.

# Button that closes a message.
ok = OK
# In the toolbar after a save; $time is the time of day.
saved-at = Saved { $time }
# The window's title while the document has unsaved changes; $app is the app's name.
window-title-edited = { $name } — Edited — { $app }
# A dialog after a save failed.
save-failed = Couldn’t save “{ $name }”
save-failed-about = The file is as it was, and your changes are still here (and kept in case the app closes). Try again, or save a copy somewhere else.
# The dialog at launch offering back unsaved changes; $app is the app's name.
recovery-title = Restore unsaved changes?
recovery-about = { $app } closed before these changes were saved. Restoring opens them unsaved, to review, undo or save; the files aren’t touched until you save.
# Under a file's name; $time is when.
recovery-changes-from = { $count ->
    [one] { $count } change from { $time }
   *[other] { $count } changes from { $time }
}
recovery-restore = Restore
recovery-restore-anyway = Restore anyway
recovery-discard = Discard
recovery-file-changed = The file was changed since. Some changes may not fit it now.
recovery-file-missing = The file was moved or deleted.
# The dialog after Restore when not every change could be put back (its text is one of the
# messages below).
recovery-partial-title = Some changes couldn’t be restored
recovery-failed-title = The changes couldn’t be restored
# Why changes didn't fit the file, in place of { $error } in the messages below. $page is a page
# number.
recovery-reason-page = page { $page } no longer exists
recovery-reason-gone = a note, image, text or field they change is no longer in the file
recovery-reason-changed = the file changed since they were made
recovery-reason-unreadable = the file can’t be opened
recovery-own-changes = { $name } has changes of its own: save or discard them, then restore the others
recovery-cant = Can’t restore the changes to { $name }: { $error }
recovery-none-apply = None of the changes apply to { $name } as it is now
recovery-none-apply-because = None of the changes apply to { $name } as it is now ({ $error })
# $done of $all changes were restored ($all is at least 2).
recovery-some-apply = { $all ->
    [one] Restored { $done } of { $all } change: the rest don’t apply to the file as it is now ({ $error })
   *[other] Restored { $done } of { $all } changes: the rest don’t apply to the file as it is now ({ $error })
}
# Pills at the foot of the pages while text recognition (OCR) runs.
ocr-preparing = Preparing text recognition (first run)…
ocr-running = Recognising text…
ocr-failed = Text in this page couldn’t be recognised
# While it downloads, before its size is known; then with $loaded and $total, sizes (1.2 MB / 5.9 MB).
ocr-web-downloading = Downloading text recognition
ocr-web-downloading-size = Downloading text recognition { $loaded } / { $total }
# Recognising the scanned pages one after another: page $done of $total.
ocr-web-recognising = Recognising page { $done } of { $total }
# Recognising pages for a searchable PDF before it's saved: $done of $total pages read.
ocr-web-preparing = Preparing searchable PDF · { $done } of { $total }
ocr-web-saving = Saving searchable PDF
# Error pills: what couldn't be done, and what to do.
ocr-web-download-failed = Couldn’t download text recognition
ocr-web-offline = Check your internet connection and try again.
ocr-web-damaged = A file arrived damaged.
ocr-web-page-failed = Couldn’t read this page
ocr-web-save-failed = Couldn’t save searchable PDF
# The find bar, beside No matches while scanned pages' text isn't recognised yet.
ocr-web-find = Recognise text
# File menu items (the browser): recognise every scanned page now; save a copy with the recognised text in it.
ocr-recognize-all = Recognise all pages
# The desktop's File menu: recognise the page in view again, whatever text it has (a screenshot on it, a damaged text layer).
ocr-recognize-page = Recognise text on this page
ocr-save-searchable = Save searchable PDF…
# A link's address in a pill, when it won't be opened.
link-not-opened = { $address } (not opened)
# The open dialog's title.
open-dialog-title = Open PDF
# Key names in shortcuts off macOS (Ctrl+O): as the keyboard's keys are labelled (German: Strg).
key-ctrl = Ctrl
key-alt = Alt
## Printing. Errors show in a pill as "message: technical reason".

print-orientation = Choose print orientation
print-orientation-about = Auto turns each page to fit the paper. Changing orientation in the print dialog turns Auto off for this job.
print-auto-orientation = Choose print orientation automatically
# A pill while the print job is prepared.
print-preparing = Preparing to print…
print-refused = This document doesn’t allow printing
print-unavailable = Printing isn’t available on this system yet; use Save as PDF
print-no-dialog = No print dialog on this desktop: save as PDF and print that
# Linux: the desktop portal that shows the print dialog is missing.
print-no-portal = No print dialog (desktop portal)
print-failed = Couldn’t print
# Under "Couldn't print …" in its error pill, beside a Save as PDF… button: what to do.
print-failed-about = Check the printer and try again, or save it as a PDF
cant-print = Couldn’t print { $name }
# The name of a document that has no file name.
print-document = Document
# The save dialog's title for Save as PDF.
print-save-title = Save as PDF
# The print-ready copy's suggested name; $name is the document's name.
print-file-name = { $name } (print).pdf
print-same-file = Choose another name: that’s the document itself
print-cant-save = Couldn’t save { $name } as PDF
# macOS print dialog: the app's own options (check boxes), and their state in the dialog's summary.
print-markups = Comments and markups
print-as-image = Print as image
print-on = On
print-off = Off

## Settings' Language choice.

# Settings' group of everyday settings.
general = General
# A setting: the language of the app's menus, buttons and messages.
language = Language
# Under "Language".
language-about = The app’s menus, buttons and messages
# Settings > General: saves edits to the file they came from once editing pauses (off by default).
auto-save = Save changes automatically
auto-save-about = A few seconds after you stop editing, your changes are saved to their file. New documents, signed PDFs and redactions still wait for Save.
# The choice that follows the computer's language.
language-system = System default
# The Language button while it follows the computer; $name is the language in use (Deutsch).
language-system-is = System default ({ $name })

## Words the UI toolkit shows: text fields' menus, the macOS menu bar's standard items, window buttons.

# Text field menu: cuts the selection.
cut = Cut
# Text field menu: pastes.
paste = Paste
# Spelling menu: adds the word to the dictionary.
learn-spelling = Learn spelling
# Spelling menu, when the checker has no suggestions.
no-guesses = No guesses found
# Text field menu: checks spelling while typing (a check box).
spellcheck = Spellcheck
# Text field menu: the submenu of dictionaries.
spellcheck-languages = Spellcheck languages
# Window menu (macOS) and window button (Windows).
minimize = Minimize
# Window button (Windows): makes the window fill the screen.
maximize = Maximize
# Window button (Windows): back from maximized.
restore = Restore
# Window menu (macOS): the green button's resize (Apple's "Zoom").
window-zoom = Zoom
# Window menu (macOS).
bring-all-to-front = Bring all to front
# Edit menu (macOS): dictation.
start-dictation = Start dictation…
# Edit menu (macOS): the character viewer.
emoji-and-symbols = Emoji & symbols
# App menu (macOS); $app is the app's name, never translated.
about-app = About { $app }
services = Services
hide-app = Hide { $app }
hide-others = Hide others
show-all = Show all
quit-app = Quit { $app }
# Under a long nested list in formatted text.
more-nested-lines = { $count ->
    [one] { $count } more nested line
   *[other] { $count } more nested lines
}
# A link's context menu.
open-link = Open link
copy-link = Copy link
# An image's context menu.
save-image-as = Save image as…
copy-image = Copy image
copy-image-address = Copy image address

## Settings ▸ Sounds.

# Settings' page of sounds: its name in the list of pages and over it.
sounds = Sounds
# Settings ▸ Sounds, the switch for all of them: off, the app makes no sound at all.
sounds-play = Play sounds
# Under that switch.
sounds-play-about = Short, quiet sounds at a few moments.
# Settings ▸ Sounds, a switch: a sound when an agent starts working in the app, and one when it stops.
sounds-agent = Agent takes or hands back control
# Under that switch.
sounds-agent-about = Rising notes when an agent starts working in a window; falling notes when it finishes or is stopped.
# Settings ▸ Sounds, a switch shown while sounds are on: a beep when a document’s script asks for one (app.beep).
sounds-beep = Script beeps
# Under that switch.
sounds-beep-about = The system’s alert sound when a document’s script asks for a beep.
# Settings ▸ General, a switch: whether documents’ scripts (PDF JavaScript in forms) run.
scripts-setting = Run document scripts
# Under that switch.
scripts-setting-about = Forms can check what’s typed, work out totals and ask questions. Scripts run confined: they can’t reach your files, and a print or a link asks you first.
# Neutral notice under the top bar: the document has scripts and the setting is off.
scripts-off-notice = This document has scripts, and document scripts are off, so some of its fields may not respond.
# Neutral notice under the top bar: the document’s scripts were stopped for this tab (Stop scripts, or paused).
scripts-stopped-notice = This document’s scripts are stopped, so some of its fields may not respond.
# Neutral notice under the top bar: a script ran too long or used too much memory, so the document’s scripts ended.
scripts-failed-notice = This document’s scripts stopped: one ran too long or used too much memory.
# The notices’ button: run this document’s scripts.
scripts-turn-on = Turn on
# A script’s dialog (app.alert): its title, naming the document; never a title the script chose.
script-alert-title = Message from “{ $file }”
# A script’s dialog (app.response): its title, naming the document; never a title the script chose.
script-response-title = “{ $file }” asks
# A script’s dialog, under its title: whose dialog this is, and whose it is not; $app is the app’s name.
script-from-document = From this document — not { $app }
# A script’s dialog (app.response), under a masked answer field: where the answer goes.
script-password-hint = Your answer goes to this document’s script, not { $app }.
# A script’s dialog: the button that goes on (OK, or Yes).
script-continue = Continue
# A script’s yes-or-no dialog: the button that doesn’t (No).
script-dont-continue = Don’t continue
# A script’s dialog, at its foot: stop this document’s scripts until they’re turned on again.
scripts-stop = Stop scripts
# A script’s question (app.response): the answer field’s label.
script-answer = Your answer
# Neutral pill that stays: a document’s scripts opened dialogs too fast, so they were paused.
scripts-paused = This document opened too many dialogs, so its scripts are paused.
# That pill’s button: run them again.
scripts-resume = Resume
# Confirmation dialog’s title: a document’s script asked to open a link; $host is its address.
script-link-title = Open { $host }?
# Under that title; $link is the link as it will open.
script-link-about = This document’s scripts want to open { $link }.
# Under that title, when the address carries what's typed in the form; $fields names those fields, $host is where it would go.
script-link-leak-warning = This address includes text from your form ({ $fields }). Opening it will share that data with { $host }.
# Neutral pill: an action asked to open something that isn’t a web or email link.
script-link-refused = This document tried to open a link that isn’t a web or email address. It wasn’t opened.
# Confirmation dialog’s title: a document’s script asked to reset the form.
script-reset-title = Clear the form’s fields?
# Under that title.
script-reset-about = This document’s scripts asked to clear what’s filled in. You can undo it.
# That dialog’s button.
script-reset = Clear fields
# Neutral pill: a script asked to send the form to a server; $host is where, $app the app’s name.
# Neutral pill: an action asked to open another file or app (a Launch action).
script-launch-refused = This document tried to open another file or app. It wasn’t opened.
# Neutral pill: a submit no click asked for; $host is where, shown as the resolver sees it.
action-submit-auto-refused = This document tried to send the form to { $host } automatically. Nothing was sent.
# Neutral pill: a submit to a plain http address; $host is where.
action-submit-http-refused = This document tried to send the form to { $host } without encryption. Nothing was sent.
# Neutral pill: a submit to a local or private address; $host is where.
action-submit-private-refused = This document tried to send the form to a local or private address ({ $host }). Nothing was sent.
# Neutral pill: a submit to anything that isn’t a valid http(s) address.
action-submit-scheme-refused = This document tried to send the form to an unsupported address. Nothing was sent.
# Confirmation dialog’s title: a person clicked a button or link that sends the form; $host is where.
submit-title = Send form to { $host }?
# Under that title; $url is the whole destination, never shortened.
submit-about = This document wants to send form data to { $url }.
# Above the fields that will be sent; $format is the data format (HTML form, FDF or XFDF).
submit-fields-heading = Fields to send ({ $format })
# Under that heading when the form has no filled fields.
submit-fields-empty = No filled fields.
# Above what is sent when the whole document goes, rather than its fields.
submit-whole-heading = What’s sent
# Under that heading: the whole document is sent as a PDF.
submit-whole-pdf = The whole document (PDF)
# The form data format, in the fields heading.
submit-format-html = HTML form
submit-format-fdf = FDF
submit-format-xfdf = XFDF
# That dialog’s button: sends the form after it is confirmed.
submit-send = Send form
# Status pill while the request is in flight; $host is where.
submit-sending = Sending form to { $host }…
# Status pill: the server accepted the form; $status is the HTTP status.
submit-sent = Form sent to { $host } (HTTP { $status }).
# Status pill: the server answered with an error; $status is the HTTP status.
submit-http-error = Couldn’t send form to { $host }. The server returned HTTP { $status }.
# Status pill: no connection was made.
submit-network-error = Couldn’t send form to { $host }. Check your connection and try again.
# Status pill: the destination resolves to a local or private address.
submit-private-error = Didn’t send form to { $host }. It points to a local or private network address.
# Status pill in the browser: the site’s CORS policy hides whether the form arrived.
submit-web-cors-error = Couldn’t confirm whether { $host } received the form. This site doesn’t allow form submissions from a web browser.
# Under a form field, in the danger colour: its scripts refused what was typed and said nothing about why.
field-invalid = This field doesn’t take what was typed. Change it, or press Esc to go back.
## Settings ▸ Keyboard Shortcuts, and the system's own shortcuts it won't take.

# Settings page title, and the main menu's item (macOS: the app menu's) that opens it.
shortcuts-title = Keyboard shortcuts
# The search field's placeholder and name.
shortcuts-search = Search shortcuts
shortcuts-no-match = No command matches.
# Button: every shortcut back to its default.
shortcuts-reset-all = Reset all
# Tooltip of a command's button: back to its default shortcut.
shortcuts-reset-one = Reset to default
# In place of the shortcut while one is being typed.
shortcuts-type = Type a shortcut
# A command without a shortcut.
shortcuts-none = None
# A command's row, as the screen reader names it; $keys is its shortcut, or None.
shortcuts-row-label = Shortcut for { $command }: { $keys }
# Tooltip of a shortcut macOS keeps (Undo, Copy…).
shortcuts-set-by-macos = Set by macOS
# Tooltip of a shortcut's button.
shortcuts-click-to-change = Click, then type the new shortcut
# Under a row while a shortcut is typed; $esc and $backspace are key names.
shortcuts-hint = { $esc } cancels, { $backspace } clears
# Button: swap shortcuts with the command that has it.
shortcuts-swap = Swap
shortcuts-bad-key = Use a letter, a digit or a function key: this key types a character only some keyboards have.
# macOS: a shortcut needs a modifier key (the symbols are keys: Command, Control, Option).
shortcuts-add-mods-mac = Add ⌘, ⌃ or ⌥.
# Elsewhere; $ctrl and $alt are the keys' names.
shortcuts-add-mods = Add { $ctrl } or { $alt }.
# $keys is a shortcut (Ctrl+Alt+T), $owner what has it (Terminal, Windows, the desktop).
shortcuts-taken-system = { $keys } is the system’s ({ $owner }).
# $command is the command that has the shortcut, $scope where its keys work (a heading of the list: Document, Tools).
shortcuts-taken-command = { $keys } is { $command }’s, in { $scope }. Swap them?
# Esc, Tab and F6 can't be a shortcut: they move around the window.
shortcuts-moves-around = { $keys } moves around the window (Esc, Tab, F6), so it can’t be a shortcut.
# Settings ▸ Keyboard shortcuts: ↑ and ↓ between the list's rows (their names in the list itself).
previous-shortcut = Previous shortcut
next-shortcut = Next shortcut
# Fixed shortcuts: a tab by its place.
show-tab-n = Show tab { $n }
show-last-tab = Show last tab
# Who keeps a shortcut with the Windows or Super key.
sys-windows-itself = Windows
sys-the-desktop = the desktop
# The system's own shortcuts (named as macOS, Windows and GNOME name them in their keyboard settings).
sys-hide = Hide
sys-minimize-all = Minimize all
sys-spotlight = Spotlight
sys-input-sources = Input sources
sys-app-switcher = App switcher
sys-window-switcher = Window switcher
sys-force-quit = Force quit
sys-screenshot = Screenshot
sys-log-out = Log out
sys-lock-screen = Lock screen
sys-full-screen = Full screen
sys-dock = Dock
sys-voiceover = VoiceOver
sys-task-switcher = Task switcher
sys-windows = Windows
sys-close-window = Close window
sys-window-menu = Window menu
sys-start = Start
sys-task-manager = Task Manager
sys-windows-security = Windows Security
sys-context-menu = Context menu
sys-system-areas = System areas
sys-unmaximize = Unmaximize
sys-move-window = Move window
sys-resize-window = Resize window
sys-power-off = Power off
sys-terminal = Terminal
sys-workspaces = Workspaces

## About (the app menu's first item on macOS, the ≡ menu's File elsewhere).

# Under the app's name: what it is.
about-tagline = A fast, free, native PDF reader.
# The first part of the version line; the commit and its date follow it.
about-version = Version { $version }
about-copy-version = Copy version
# The button's words just after it put the version on the clipboard.
about-copied = Copied
# The projects' names stay as they are.
about-built-on = { $count ->
    [one] Built on hayro, vello, Rune and one other open-source crate.
   *[other] Built on hayro, vello, Rune and { $count } other open-source crates.
}
about-website = Website
about-source = Source
about-licence = Licence
about-acknowledgements = Acknowledgements
# The app's icon in About, to a screen reader; $app is the app's name.
about-icon = { $app } icon
# Acknowledgements: the app's own licence; $app is the app's name.
about-licence-text = { $app } is free software, under the MIT or Apache 2.0 licence, at your choice.
# Acknowledgements: over the list of crates.
about-crates = { $count ->
    [one] Built with one open-source crate, under its own licence:
   *[other] Built with { $count } open-source crates, each under its own licence:
}
# The way back from Acknowledgements; also Settings' About page, in its list of pages and over it.
about-back = About

## Updates: the app looks for a new version on Anomaly's release service, downloads it, and installs it when the person restarts. $app is the app's name, $version a version ("0.2.0", "0.0.0-dev-45").

# Menu item (macOS: the app menu, after About; elsewhere File) and Settings button: look for a new version now.
check-for-updates = Check for updates
# The same menu item and the button, once a new version is downloaded and checked: quit and open it.
restart-to-update = Restart to update
# Menus' and Settings' button, and the toast's, for a new version: download it if it isn't yet, install it and restart.
update-now = Update now
# The same button where the app can't install a new version itself (Windows, for now): it opens the download in the browser.
download-update = Download update
# Settings, General: the section's title.
updates = Updates
# Settings row title: the app and the version running.
updates-app-version = { $app } { $version }
# Settings row, before any check this launch.
updates-about = New versions download in the background and install when you restart.
# Settings ▸ Updates in the browser build before any check: a new version of the page downloads by itself, and Update now reloads into it.
updates-web-about = New versions download in the background; Update now reloads the page into the new one, and asks about unsaved changes first.
updates-checking = Checking for updates…
updates-current = { $app } is up to date.
updates-downloading = Downloading version { $version }…
# The menu bar's item while the new version downloads.
updates-downloading-short = Downloading update…
# The menus' and Settings' button while the new version downloads: how much is done (short).
updates-downloading-percent = Downloading { $percent }%
# Settings row, the toast and the menus, when automatic downloads are off.
updates-available = Version { $version } is available.
# How much of the new version is downloaded, as a percentage (short).
updates-percent = { $percent }%
# Toast title once a new version is downloaded and checked.
updates-ready-title = A new version of { $app } is ready
# How it installs, as the Install updates setting says (When I quit or restart, Ask me, Right away when nothing’s unsaved).
updates-ready-quit = Version { $version } installs when you quit or restart. Your open documents come back.
updates-ready-ask = Version { $version } is ready. Restart to install it; your open documents come back.
updates-ready-now = Version { $version } installs now. Your open documents come back.
updates-ready-unsaved = Version { $version } installs once your changes are saved. Your open documents come back.
# Toast title when this copy can't install a new version itself.
updates-out-title = A new version of { $app } is out
# macOS: the app is in a place it can't replace itself (a disk image, a folder this user can't change).
updates-read-only = Version { $version } is out. { $app } can’t replace itself where it is: download it and move it to Applications.
# Linux: this copy came from a package or was put there by hand, not by the app's installer. Windows: the portable app, or a copy outside the setup's install.
updates-not-installed = Version { $version } is out. This copy wasn’t installed by { $app }’s installer, so it can’t replace itself: download the new version.
# Settings: the person chose another update channel; $channel is its name (Stable, Dev).
updates-switch = Version { $version } is the newest { $channel } release. Switching downloads it, and it installs when you restart.
# Button: switch to the other channel's release ("Switch to Stable 0.2.0").
updates-switch-to = Switch to { $channel } { $version }
# Toast title, and the Settings row before why; $error is what went wrong, in English.
updates-failed-title = Couldn’t check for updates
updates-failed = Couldn’t check for updates: { $error }
# The browser build, after updates-failed: a new version of the page was found, and its download failed or wasn't the version's files.
updates-web-incomplete = the new version didn’t download completely
updates-try-again = Try again
# Settings row of a copy built from its source code.
updates-source = This copy was built from source, so it doesn’t check for updates.
# Settings row when updates are turned off for this launch (an environment variable).
updates-disabled = Updates are turned off for this launch.
# Settings row when the computer's administrator turned updates off.
updates-managed = Your organization manages updates on this computer.
# Settings row and its switch: whether a new version downloads by itself.
updates-download-auto = Download updates automatically
updates-download-auto-about = When it’s off, you’re told about a new version, and it downloads when you choose Update now.
# Settings row: when a downloaded version installs, and its three choices.
updates-install = Install updates
updates-install-about = Unsaved changes are never lost: you’re asked to save them first.
updates-install-quit = When I quit or restart
updates-install-ask = Ask me
updates-install-now = Right away when nothing’s unsaved
# Settings row: which releases this copy follows.
update-channel = Update channel
update-channel-about = Stable gets tested releases. Dev gets each change as it lands, several times a day.
# The update channels' names.
update-channel-stable = Stable
update-channel-dev = Dev
## Scanning: the scan row under the toolbar, its popovers, and the thumbnails' menu.

# File menu: a new document from the scanner.
scan-new = New from scanner…
# Edit menu and the thumbnails' menu: pages from the scanner after the selected one.
scan-insert = Insert from scanner…
# The row, to a screen reader.
scan-row = Scan
scan-scanner = Scanner
scan-add-address = Add by address…
scan-source = Source
# Where the paper is: the document feeder, or the glass.
scan-feeder = Feeder
scan-glass = Glass
scan-two-sided = Two-sided
scan-options = Scan options
scan-button = Scan
# On the glass, after a page.
scan-next-page = Scan next page
scan-stop = Stop
scan-continue = Continue
scan-try-again = Try again
scan-done = Done
# After a one-sided feeder run: the backs of the same sheets.
scan-back-sides = Scan back sides
scan-back-sides-hint = Back sides? Turn the stack over as it came out.
scan-backs-reversed = Backs reversed
scan-rescan-last = Rescan last page
scan-looking = Looking for scanners…
scan-connecting = Connecting…
scan-warming-up = Warming up…
scan-paper-loaded = Paper loaded
scan-feeder-empty = Feeder empty
scan-on-glass = Put the page on the glass
scan-next-on-glass = Put the next page on the glass
scan-scanning-page = Scanning page { $page }
# The pages scanned and their size: "14 pages · 1.8 MB".
scan-size = { $count ->
    [one] One page · { $size }
   *[other] { $count } pages · { $size }
}
scan-none-found = No scanner found
scan-help = Can’t find your scanner?
scan-help-title = Can’t find your scanner?
scan-help-on = Is it on, and on this network? A USB scanner: is it plugged in?
scan-help-driver = Most network scanners need no driver. Document scanners (ScanSnap, fi, Canon DR) need their maker’s.
scan-help-address = Or add it by the address on its panel or in your router’s list.
scan-help-looking = Still looking: a scanner that appears is picked by itself.
scan-address-title = Scanner address
scan-address-hint = Its IP address or URL, as its panel or your router shows it.
scan-address-add = Add
scan-address-failed = No scanner answers there.
scan-jam = Paper jam. Clear it, put the rest back and press Continue.
scan-jam-after = Paper jam after page { $page }. Clear it, put the rest back and press Continue.
scan-double-feed = Two sheets may have fed together after page { $page }.
scan-cover-open = The scanner’s cover is open.
scan-no-paper = The feeder is empty.
# $owner is the program holding the scanner (another session: the command line, an agent).
scan-in-use = Scanner in use by another session ({ $owner }).
scan-busy = The scanner is busy.
# $name is the scanner's name.
scan-offline = { $name } isn’t answering.
# $reason is the scanner's own words (English).
scan-failed = Scanning stopped: { $reason }
scan-count = { $fronts } fronts, { $backs } back sides: check the order.
scan-replaces = The next scan replaces page { $page }.
# A sheet's two sides after a double feed.
scan-replaces-pages = The next scan replaces pages { $first } and { $last }.
scan-blanks = { $count ->
    [one] One blank page removed
   *[other] { $count } blank pages removed
}
scan-restore = Restore
# A new scan's name until it's saved: "Scan 2026-11-28 14.32".
scan-untitled = Scan { $date } { $time }
scan-saving-waits = { $count ->
    [one] Recognising text before saving · one page left
   *[other] Recognising text before saving · { $count } pages left
}
scan-colour = Colour
scan-colour-auto = Auto
scan-colour-colour = Colour
scan-colour-grey = Grey
scan-colour-bw = B&W
scan-paper = Paper size
scan-paper-auto = Auto
scan-paper-a4 = A4
scan-paper-letter = Letter
scan-paper-legal = Legal
scan-resolution = Resolution
scan-dpi = { $dpi } dpi
scan-straighten = Straighten and crop
scan-upright = Turn pages upright
scan-remove-blank = Remove blank pages
scan-recognize = Recognise text
scan-keep-images = Keep the scanner’s images
# Under the options: they're kept for this scanner ($name).
scan-remembered = Remembered for { $name }
# Page thumbnails' menu and the selection strip's ⋯: the next pages scanned replace the selected pages, in order.
rescan-pages = { $count ->
    [one] Rescan page
   *[other] Rescan { $count } pages
}
# The toolbar's ⋯: above Blank page, From file… and From scanner…, where they go (after page $page).
insert-after-page = Insert after page { $page }
# A gap's menu in the page sidebar: where its pages go, before the first page.
insert-before-page = Insert before page { $page }
# A gap's menu in the page sidebar: where its pages go, between pages $before and $after.
insert-between = Insert between { $before } and { $after }
# Under "Insert after page 5" and the like: an empty page goes there.
insert-blank = Blank page
# The same: the pages of another PDF go there.
insert-file = From file…
# The same: pages from the scanner go there.
insert-scanner = From scanner…
# Crop and Page size's page choice: the pages selected in the sidebar (a segmented control; very short).
scope-selected = { $count ->
    [one] Selected
   *[other] { $count } selected
}
pages-interleave = Interleave
pages-interleave-reversed = Interleave (backs reversed)
pages-deinterleave = Deinterleave

## What the window's controls say to a screen reader and nowhere else (sentence case, as spoken).

# What a screen reader says for a status mark on a tab or a sidebar row: work in progress.
sys-working = Working
# The same: the row needs the reader's attention.
sys-needs-attention = Needs attention
# The same: something new the reader hasn't seen.
sys-unread = Unread
# The same: the work failed.
sys-failed = Failed
# What a screen reader says for a spinner or progress indicator.
sys-loading = Loading
# A search field's name for a screen reader.
sys-search = Search
# The same, naming what it searches; $name is that list's name ("Search Fonts").
sys-search-named = Search { $name }
# An image viewer's button, for a screen reader: zooms so the whole image shows.
sys-zoom-to-fit = Zoom to fit

## Key names in shortcuts off macOS, as the keyboard's keys are labelled in the language.

key-shift = Shift
# The Windows/Super key on Linux.
key-super = Super
# The Windows key.
key-win = Win
key-space = Space
key-return = Return
key-tab = Tab
key-esc = Esc
key-backspace = Backspace
key-delete = Delete
key-insert = Ins
key-home = Home
key-end = End
key-page-up = Page Up
key-page-down = Page Down
key-left = Left
key-right = Right
key-up = Up
key-down = Down

## The mobile apps (iOS and Android): their own words, made into each app's string resources
## (cargo run -p reader-i18n --example mobile_strings). Short, as a phone's screen fits them.

# Both apps, Home's button that opens the system's file picker (iOS's + button too).
mobile-open-a-pdf = Open a PDF
# Both apps, Home with no documents yet: its title.
mobile-nothing-to-read = Nothing to read yet
# Both apps, under that title once the app can scan.
mobile-nothing-to-read-body-scan = Open a PDF or scan a paper document. What you open stays here, at the page you left.
# Both apps, Home with no documents yet: opens a two-page sample to try highlighting, filling and signing on.
mobile-try-sample = Try a sample
# Android, a quiet line on Home's first screen when another app (or none) opens PDFs; $app is this app's name.
mobile-default-offer = Open PDFs from other apps with { $app }
# Android, the button at the end of that line: leads to the system's setting.
mobile-set-up = Set up
# Both apps, the heading over Home's recent documents.
mobile-recent = Recent
# Both apps, Home: the row for the Scans folder (scans made with no document open), with how many it holds beside it.
mobile-scans = Scans
# Both apps, the lock on a recent document that needs a password, as a screen reader names it.
mobile-password-protected = Password protected
# Both apps, Home's button that opens Settings, and the Settings screen's title.
mobile-settings = Settings
# Both apps, a Settings group: the app as a whole.
mobile-general = General
# Both apps, a Settings row: light or dark, or as the system is.
mobile-appearance = Appearance
# Both apps, that row's choice: as the system's light or dark setting.
mobile-appearance-system = System
# Both apps, that row's choice: always light.
mobile-appearance-light = Light
# Both apps, that row's choice: always dark.
mobile-appearance-dark = Dark
# Both apps, a Settings row under Appearance: the colour of primary buttons and switches.
mobile-theme-colour = Theme colour
# Both apps, that row's first choice: no theme colour, the main button and switches in the text colour (black in light, white in dark).
mobile-theme-colour-black-and-white = Black and white
# Both apps, a theme colour's name (the brand's own, the green patina on copper), as a screen reader names its swatch.
mobile-theme-colour-verdigris = Verdigris
# Both apps, a theme colour's name (msg-bot's palette), as a screen reader names its swatch.
mobile-theme-colour-harbor = Harbor
# Both apps, a theme colour's name (msg-bot's palette), as a screen reader names its swatch.
mobile-theme-colour-lagoon = Lagoon
# Both apps, a theme colour's name (msg-bot's palette), as a screen reader names its swatch.
mobile-theme-colour-sage = Sage
# Both apps, a theme colour's name (msg-bot's palette), as a screen reader names its swatch.
mobile-theme-colour-lavender = Lavender
# Both apps, a theme colour's name (msg-bot's palette), as a screen reader names its swatch.
mobile-theme-colour-rose = Rose
# Both apps, a theme colour's name (msg-bot's palette), as a screen reader names its swatch.
mobile-theme-colour-clay = Clay
# Both apps, a theme colour's name (msg-bot's palette), as a screen reader names its swatch.
mobile-theme-colour-slate = Slate
# Both apps, a theme colour's name (msg-bot's palette), as a screen reader names its swatch.
mobile-theme-colour-heather = Heather
# Android, a Settings row: which app opens PDF files.
mobile-default-reader = Default PDF reader
# Android, under that row when this app opens PDFs; $app is its name.
mobile-default-reader-is = { $app } opens PDF files.
# Android, under that row when another app opens PDFs.
mobile-default-reader-other = Another app opens PDF files. Open its settings and clear its defaults.
# Android, under that row when no app is set: the system asks each time.
mobile-default-reader-ask = Android asks which app opens PDF files.
# Both apps, a Settings group: how documents show.
mobile-reading = Reading
# Both apps, a Settings switch: the same as the reader's Dim pages, in dark mode.
mobile-dim-pages-dark = Dim pages in dark mode
# Both apps, under that switch.
mobile-dim-pages-about = Lowers the brightness of white paper.
# Both apps, a Settings row: how documents are zoomed when they open (its choices are Width and Page).
mobile-fit = Fit
# Both apps, that row's choice: the pages fill the screen's width (one short word).
mobile-fit-width-choice = Width
# Both apps, that row's choice: each whole page fits the screen (one short word).
mobile-fit-page-choice = Page
# Both apps, a Settings switch: the screen doesn't dim or lock while a document is open.
mobile-keep-screen-on = Keep the screen on
# Both apps, a Settings row: the signatures kept on this device, to manage.
mobile-saved-signatures = Saved signatures
# Both apps, under that row.
mobile-signatures-kept = { $count ->
    [one] { $count } kept on this device
   *[other] { $count } kept on this device
}
# Both apps, under that row with none kept.
mobile-no-signatures = None yet. Signatures you save while signing appear here.
# Both apps, a Settings group: the app's sounds, and the taps it makes that are felt.
mobile-sounds = Sounds and haptics
# Both apps, a Settings switch: off, the app makes no sound at all.
mobile-play-sounds = Play sounds
# Both apps, under that switch.
mobile-play-sounds-about = Short, quiet sounds. Silent mode mutes them.
# Both apps, a Settings switch: a sound when the scanner's Auto-capture takes a page.
mobile-sound-page-added = Page added by Auto-capture
# Both apps, under that switch.
mobile-sound-page-added-about = A soft note when a page is taken without a tap.
# Both apps, a Settings switch: the taps the phone makes, felt.
mobile-haptics = Haptics
# Both apps, under that switch.
mobile-haptics-about = Taps you feel when a page is scanned or moved.
# Android, a Settings group: space the app uses.
mobile-storage = Storage
# Android, a Settings row: drawn pages and recent documents' thumbnails kept to show them faster; its size follows.
mobile-page-images = Page images and thumbnails
# Both apps, a Settings group: help to find a problem.
mobile-troubleshooting = Troubleshooting
# Both apps, a Settings switch: writes more to the app's log.
mobile-debug-logs = Debug logs
# Both apps, under that switch.
mobile-debug-logs-about = More detail in the log, to help find a problem
# Both apps, a Settings row: sends the app's log file with another app.
mobile-share-log = Share log file
# Both apps, under that row while nothing is logged.
mobile-log-empty = Nothing logged yet. Turn on Debug logs, then try again.
# Both apps, a Settings group, and the about screen's title.
mobile-about = About
# Both apps, a Settings row: the app's version (its value follows).
mobile-version = Version
# Both apps, a Settings row and its screen: the licences of the open-source code the app is built with.
mobile-licences = Open-source licences
# iOS, the open-source licences screen: the app's own licence; $app is the app's name.
mobile-licence-text = { $app } is free software, under the MIT or Apache 2.0 licence, at your choice.
# iOS, that screen: over the list of crates.
mobile-crates = { $count ->
    [one] Built with one open-source crate, under its own licence:
   *[other] Built with { $count } open-source crates, each under its own licence:
}
# Both apps, a recent document's line under its name: the page it was left on.
mobile-recent-meta = Page { $page } of { $count }
# Both apps, how many pages: iOS's recent document's line under its name; Android's scanner page stack; the Pages sheet's header in Select mode, how many are picked.
mobile-page-count = { $count ->
    [one] { $count } page
   *[other] { $count } pages
}
# Android, when a recent document was opened less than a minute ago.
mobile-just-now = Just now
# Both apps, a recent document's menu item.
mobile-remove-recent = Remove from recents
# Android, the pill after a recent document was removed from the list (beside Undo).
mobile-removed-recent = Removed from recents
# Both apps, the pill after a scan was deleted in Home's Scans tab (beside Undo; the file goes once it closes).
mobile-scan-deleted = Scan deleted
# Both apps, the menu item (a recent's long press, the document's name in its bar) that renames the file.
mobile-rename = Rename…
# Both apps, the title and button of the prompt for a file's new name.
mobile-rename-title = Rename
# Both apps, the label of a file's name field (Save as PDF after a scan, Rename).
mobile-file-name = Name
# Both apps, under a file's name field when it's empty.
mobile-name-empty = Enter a name.
# Both apps, under a file's name field: characters a file name can't have; $chars lists the ones typed.
mobile-name-characters = A name can’t have { $chars } in it.
# Both apps, under a file's name field when another file there has that name; $name is that file's name.
mobile-name-taken = There’s already a file named “{ $name }”.
# Both apps, the title when a new scan is saved under a name its folder already has; $name is the file name.
mobile-name-taken-title = “{ $name }” already exists
# Both apps, that question's text (its buttons: Keep both, Replace, Cancel).
mobile-name-taken-about = Replace it, or keep both?
# Both apps, that question's button putting the new file in place of the old one.
mobile-replace = Replace
# Both apps, that question's button keeping both files (the new one gets a number after its name).
mobile-keep-both = Keep both
# Both apps, the title when a file can't be renamed where it's stored (another app's, or storage that doesn't rename).
mobile-cant-rename = This file can’t be renamed
# Both apps, that alert's text, beside Save a copy.
mobile-cant-rename-about = Where it’s stored doesn’t let it be renamed. Save a copy under a new name instead.
# Both apps, the button a swipe on a recent document uncovers; tapped, it removes it from the list (the file stays).
mobile-remove = Remove
# Both apps, Home's tab of recent documents.
mobile-tab-recents = Recents
# Both apps, Home's tab listing every PDF on the device.
mobile-tab-all-pdfs = All PDFs
# Both apps, Home's Scans tab when there are no scans yet (with Scan a document).
mobile-scans-empty = Documents you scan and save as a PDF are listed here.
# Both apps, the button in Home's search field that empties it (screen reader).
mobile-clear-search = Clear search
# Both apps, said to a screen reader once typing in Home's search stops: how many PDFs match in the tab showing.
mobile-search-results = { $count ->
    [one] { $count } PDF found
   *[other] { $count } PDFs found
}
# Android, All PDFs before it may list anything, above its two buttons (List all PDFs, Add folder).
mobile-all-pdfs-about = See every PDF on this device, or only the ones in a folder you choose.
# iOS, All PDFs while no folder is picked, beside Add folder: why it lists only the app's folder.
mobile-all-pdfs-about-ios = iOS lets an app see only the folders you choose. Add one to list its PDFs here.
# Android, the button asking for access to every file, to list every PDF.
mobile-all-pdfs-list-all = List all PDFs
# Both apps, the button picking a folder whose PDFs are listed.
mobile-all-pdfs-add-folder = Add folder
# Both apps, All PDFs' menu item listing the picked folders (to remove one).
mobile-all-pdfs-folders = Folders…
# Both apps, the title of that list of picked folders.
mobile-all-pdfs-folders-title = Folders
# Both apps, that list's note: removing a folder only stops listing it.
mobile-all-pdfs-folders-about = Their PDFs are listed here. Removing a folder takes it off this list; its files stay where they are.
# Both apps, the placeholder and label of Home's search field, above its tabs (filters every tab by name as you type).
mobile-all-pdfs-search = Search PDFs
# Both apps, All PDFs' button choosing the order.
mobile-all-pdfs-sort = Sort
# Both apps, an All PDFs sort order: by name.
mobile-sort-name = Name
# Both apps, an All PDFs sort order: by when each was last changed.
mobile-sort-date = Date modified
# Both apps, an All PDFs sort order: by size.
mobile-sort-size = Size
# Both apps, an All PDFs sort order: by folder.
mobile-sort-folder = Folder
# Both apps, an All PDFs sort order: smallest, earliest or A first.
mobile-sort-ascending = Ascending
# Both apps, an All PDFs sort order: largest, latest or Z first.
mobile-sort-descending = Descending
# Both apps, All PDFs when there are none.
mobile-all-pdfs-none = No PDFs found.
# Both apps, a Home tab when nothing in it matches the search; $query is what was typed.
mobile-all-pdfs-no-match = No PDFs match “{ $query }”.
# Both apps, the button that opens a menu of more actions (screen reader).
mobile-more = More
# Both apps, the button that goes back (screen reader; iOS: the reader's, while the document has unsaved changes).
mobile-back = Back
# Android, the reader's search button.
mobile-search = Search
# Android, the search field's hint.
mobile-search-hint = Search in document
# Android, the button that closes the search bar (screen reader).
mobile-close-search = Close search
# Both apps, the button that goes to the previous search hit (screen reader).
mobile-previous-match = Previous match
# Both apps, the button that goes to the next search hit (screen reader).
mobile-next-match = Next match
# Both apps, which search hit is shown, of how many ("3 of 12").
mobile-match-count = { $current } of { $count }
# Both apps, when a search found nothing.
mobile-no-matches = No matches
# Both apps, the search bar's chevron before the field: shows or hides the replace row (its label).
mobile-replace-toggle = Replace
# Both apps, the replace row's field: the text each match becomes (its placeholder and label).
mobile-replace-with = Replace with
# Both apps, the replace row's button: replaces the match stepped to.
mobile-replace-match = Replace
# Both apps, the replace row's button: replaces every match.
mobile-replace-all = Replace all
# Both apps, after a replace: how many matches were replaced ("Replaced 3").
mobile-replaced = { $count ->
    [one] Replaced { $count }
   *[other] Replaced { $count }
}
# Both apps, after a replace, after "Replaced 3 ·": how many matches couldn't be replaced.
mobile-not-replaced = { $count ->
    [one] { $count } not replaced
   *[other] { $count } not replaced
}
# Both apps, the replace notice's button: lists why matches weren't replaced, by reason, with their pages.
mobile-show-details = Show details
# Both apps, why matches weren't replaced: replacing them would have moved the rest of their line.
mobile-replace-skipped-layout = { $count ->
    [one] { $count } match couldn’t be replaced without changing its line’s layout
   *[other] { $count } matches couldn’t be replaced without changing their lines’ layout
}
# Both apps, why matches weren't replaced: they start on one line and end on the next.
mobile-replace-skipped-lines = { $count ->
    [one] { $count } match runs across two lines
   *[other] { $count } matches run across two lines
}
# Both apps, why matches weren't replaced: they're partly in one text style, partly in another.
mobile-replace-skipped-styles = { $count ->
    [one] { $count } match mixes text styles
   *[other] { $count } matches mix text styles
}
# Both apps, why matches weren't replaced: they're in text the editor can't change yet.
mobile-replace-skipped-text = { $count ->
    [one] { $count } match is in text that can’t be edited yet
   *[other] { $count } matches are in text that can’t be edited yet
}
# Both apps, why matches weren't replaced: another reason.
mobile-replace-skipped-other = { $count ->
    [one] { $count } match couldn’t be replaced cleanly
   *[other] { $count } matches couldn’t be replaced cleanly
}
# Both apps, after a reason and " · ": the pages those matches are on ("pages 4, 5").
mobile-replace-pages = { $count ->
    [one] page { $pages }
   *[other] pages { $pages }
}
# iOS (iPad), the menu bar's Edit menu: shows the search field with its replace row.
mobile-replace-menu = Replace…
# Android, while a search runs.
mobile-searching = Searching…
# iOS, while a search runs.
mobile-finding = Finding…
# Both apps, the sheet with the document's outline and page thumbnails, and its button; also reading mode's Contents (the outline, or the headings found).
mobile-contents = Contents
# Both apps, the page thumbnails (a tab of that sheet on Android, a sheet of its own on iOS).
mobile-pages = Pages
# Both apps, the tab of the contents sheet with the document's outline.
mobile-outline = Outline
# Both apps, the page indicator over the pages ("12 / 340").
mobile-page-of = { $page } / { $count }
# Both apps, a page's name for a screen reader; iOS's page indicator ("Page 12 of 340").
mobile-page-of-count = Page { $page } of { $count }
# Both apps, a page thumbnail's name for a screen reader.
mobile-page = Page { $page }
# Both apps, the menu item and dialog title that jump to a page by its number.
mobile-go-to-page = Go to page
# Both apps, that dialog's button.
mobile-go = Go
# Both apps, a sheet's button that closes it; on Android also a note's or text box's dialog's button that keeps its words, and the selected annotation's bar's close button.
mobile-done = Done
# Both apps, the button that dismisses an alert.
mobile-ok = OK
# Both apps, the Go to page field's hint.
mobile-page-number = Page number, 1 to { $count }
# Both apps, the button that shares the document with another app.
mobile-share = Share
# iOS, the menu over selected text: copies it.
mobile-copy = Copy
# iOS, the home screen while a document opens; $name is its file name.
mobile-opening = Opening “{ $name }”…
# Both apps, the title of the view shown in a document's place when it can't be opened; $name is its file name.
mobile-cant-open = Can’t open “{ $name }”
# Android, under that title; $reason is one sentence saying why (without its full stop).
mobile-cant-open-body = { $reason }. Open it again from where it’s stored, or open another file.
# Both apps, that view's button (opens the file picker).
mobile-open-another = Open another file
# Android, why a document can't be opened: the file it came from isn't there any more.
mobile-gone = It may have been moved or deleted, or the app it came from no longer lets us read it
# Android, the name shown for a document whose file name isn't known.
mobile-document = Document
# iOS, why a document can't be opened: it's protected by a password.
mobile-error-encrypted = It’s encrypted in a way this app can’t open.
# Both apps, why a document can't be opened: reading the file failed.
mobile-error-io = The file couldn’t be read.
# Both apps, why a document can't be opened: it isn't a PDF, or it's damaged beyond reading.
mobile-error-invalid = It isn’t a PDF this app can read.
# Both apps, why a document can't be opened, for anything else; $error is a technical reason in English from the PDF engine; keep it as it is.
mobile-error-other = Something went wrong reading it ({ $error }).
# Both apps, the title of the prompt for a protected document's password; $name is its file name.
mobile-password-title = “{ $name }” is protected
# Both apps, under that title.
mobile-password-body = Enter its password to open it.
# Both apps, the prompt's password field.
mobile-password = Password
# Both apps, under the field when Open is pressed with nothing typed.
mobile-password-empty = Enter the password
# Both apps, under the field when the password typed didn't open the document.
mobile-password-wrong = That password didn’t open it. Try again.
# Both apps, the prompt's button that opens the document with the password typed.
mobile-open = Open
# Both apps, the Settings row that opens the system's setting for the app's own language (Android 13 and up).
mobile-language = Language
# Both apps, page colours in the reader menu and appearance settings.
mobile-dark-pages = Dark pages
# Both apps, explanation under the dark pages switch in Settings.
mobile-dark-pages-about = Use light text on dark paper without changing the file.
use-dark-pages = Use dark pages
dark-pages-default = Dark pages by default
# Both apps, the reader's More menu, a switch: darkens the pages (and what's around them) without changing their colours.
mobile-dim-pages = Dim pages
# Both apps, the list of a search's matches, each with the words around it: its title, and on iOS the search bar's button that opens it.
mobile-matches = Matches
# Android, what the screen reader says for the match count ("3 of 12"), which opens that sheet.
mobile-show-matches = Show all matches
# Android, the reader's More menu, its first line: where the open file is, a folder's name or the app it came from ("From Download", "From Chrome").
mobile-from = From { $place }
# Android, the reader's More menu: shows the open file's folder in the Files app (or the downloads list).
mobile-open-location = Open location
# Android, the reader's More menu: prints the document as it is, through the system's print panel.
mobile-print = Print
# Android, an action the screen reader offers on the pages: goes to the next page.
mobile-next-page = Next page
# Android, an action the screen reader offers on the pages: goes to the previous page.
mobile-previous-page = Previous page
# Both apps, the reader's menu: zooms so each whole page fits the screen.
mobile-fit-page = Fit page
# Both apps, the reader's menu: zooms so the pages fill the screen's width.
mobile-fit-width = Fit width
# Android, the button on the screen shown when a document's file is gone (moved, deleted, or no longer readable): opens the file picker to find it again.
mobile-choose-again = Choose the file again
# Both apps, a button that tries again what failed (opening a document's file on Android, saving it on iOS).
mobile-try-again = Try again
# iOS, why a document can't be opened: its file isn't where it was any more.
mobile-moved = It’s no longer where it was. Open it again from Files.
# iOS (iPad), the menu bar's Edit menu: shows the search field.
mobile-find = Find…
# iOS (iPad), the menu bar's Edit menu: goes to the next match.
mobile-find-next = Find next
# iOS (iPad), the menu bar's Edit menu: goes to the previous match.
mobile-find-previous = Find previous
# iOS (iPad), the menu bar's View menu.
mobile-zoom-in = Zoom in
# iOS (iPad), the menu bar's View menu.
mobile-zoom-out = Zoom out
# iOS (iPad), the button that shows the sidebar of thumbnails and outline.
mobile-show-sidebar = Show sidebar
# iOS (iPad), the same button while the sidebar shows: hides it.
mobile-hide-sidebar = Hide sidebar
# iOS (iPad), the sidebar's edge, dragged to make it wider or narrower (VoiceOver's name for it).
mobile-resize-sidebar = Resize sidebar
# iOS (iPad), a recent document's menu item: opens it in a window of its own.
mobile-open-in-new-window = Open in new window
# iOS (iPad), a tab's menu: moves the tab, as it is, into a window of its own.
mobile-move-to-new-window = Move to new window
# iOS (iPad), a screen reader's action on a tab: moves it one place towards the start of the strip.
mobile-move-tab-left = Move left
# iOS (iPad), a screen reader's action on a tab: moves it one place towards the end of the strip.
mobile-move-tab-right = Move right
# iOS, the menu over selected text: shows the dictionary's entry for it (Apple's “Look Up”).
mobile-look-up = Look up
# Both apps, the menu over selected text: selects the whole document's text; the Pages sheet's header in Select mode: picks every page.
mobile-select-all = Select all
# iOS, a link on a page, as a screen reader names it when no text is under it.
mobile-link-to-page = Link to page { $page }
# iOS, a link to a website, as a screen reader names it when no text is under it; $site is the site's name.
mobile-link-to-site = Link to { $site }
# iOS, the reader's More menu: prints the document as it is.
mobile-print-dialog = Print…
# iOS, the reader's More menu: copies all the text of the page in view.
mobile-copy-page-text = Copy page text
# Both apps, the button under 'No tables found', and the app's own action in the system share sheet: export the document to Word.
mobile-export-to-word = Export to Word
# Both apps, the app's own action in the system share sheet: pick pages of the document to share as a new PDF.
mobile-share-pages = Share pages…
# Both apps, the app's own action in the system share sheet: the document's tables as an Excel workbook.
mobile-export-to-excel = Export to Excel
# iOS, the reader's More menu: opens the Files app where the document is (Apple's Files app).
mobile-show-in-files = Show in Files
# iOS, the reader's More menu, a line saying where the document is; $folder is its folder's name.
mobile-in-folder = In “{ $folder }”
# iOS, what a screen reader says when a search ends: how many matches it found.
mobile-match-total = { $count ->
    [one] { $count } match
   *[other] { $count } matches
}
# iOS, the button of the view in a document's place when it can't be found or read any more: opens the file picker to choose it again.
mobile-open-from-files = Open from Files…
# iOS, why a document can't be opened: the app or place it came from no longer lets this app read it.
mobile-no-access = This app may no longer read it there. Open it again from Files.
# iOS, why a document can't be opened: it's damaged or isn't a PDF.
mobile-damaged = It’s damaged, or it isn’t a PDF.
# Both apps, why a document can't be opened: it's a PDF cut short before any of its pages.
mobile-truncated = It’s cut short: none of its pages are in the part that’s there.
# Both apps, the menu over selected text, and a markup tool: highlights it, as with a highlighter pen.
mobile-highlight = Highlight
# Both apps, the menu over selected text: underlines it.
mobile-underline = Underline
# Android, the text selection's menu: strikes the selected text through.
mobile-strike-through = Strike-through
# Both apps, markup tool: freehand drawing with a pen or a finger.
mobile-ink = Ink
# Both apps, markup tool: a sticky note on the page; also the note's text field's placeholder.
mobile-note = Note
# Both apps, markup tool: draws a rectangle.
mobile-rectangle = Rectangle
# Both apps, markup tool: draws an arrow.
mobile-arrow = Arrow
# Both apps, markup tool: a box of text typed onto the page.
mobile-text-box = Text box
# Both apps, under a text box's field when its text has letters no font on the device has.
mobile-text-unsupported = This text uses letters no font on this device can show.
# Both apps, the markup tools' colour button, and its list's name.
mobile-colour = Colour
# Both apps, an annotation colour.
mobile-colour-yellow = Yellow
# Both apps, an annotation colour.
mobile-colour-green = Green
# Both apps, an annotation colour.
mobile-colour-blue = Blue
# Both apps, an annotation colour.
mobile-colour-purple = Purple
# Both apps, an annotation colour.
mobile-colour-red = Red
# Both apps, an annotation colour.
mobile-colour-black = Black
# Both apps, the markup tools' button: undoes the last change.
mobile-undo = Undo
# Both apps, the markup tools' button: redoes what was undone.
mobile-redo = Redo
# Both apps, a selected note's or text box's menu: changes its text.
mobile-edit-text = Edit text
# Both apps, a selected annotation's menu: deletes it.
mobile-delete = Delete
# Both apps, the reader's search field's hint: it finds the document's text and the app's commands.
mobile-search-text-and-commands = Search text and commands
# Both apps, the heading over the commands that match what's typed in the reader's search.
mobile-commands = Commands
# Both apps, a command in the reader's search: adds a note to the page (the desktop's Add note).
mobile-add-note = Add note
# Both apps, a command in the reader's search: adds a box of typed text to the page (the desktop's Add text box).
mobile-add-text-box = Add text box
# Both apps, a command in the reader's search: puts a picture from the photos on the page (the desktop's Add image…).
mobile-add-image = Add image…
# Both apps, a command in the reader's search and the selected pages' menu: turns the pages a quarter turn counter-clockwise (the desktop's Rotate left).
mobile-rotate-left = Rotate left
# Both apps, a command in the reader's search: turns the selected pages (else the page in view) a quarter turn clockwise (the desktop's Rotate right).
mobile-rotate-right = Rotate right
# Both apps, a command in the reader's search: saves the selected pages (else the page in view) as a new PDF, put where the person picks (the desktop's Extract pages…).
mobile-extract-pages = Extract pages…
# Both apps, a command in the reader's search: removes the selected pages (the desktop's Delete pages).
mobile-delete-pages = Delete pages
# Both apps, the picked pages' More menu and the reader's search: puts a copy of each right after it (the desktop's Duplicate pages).
mobile-duplicate-pages = Duplicate pages
# Both apps, reading mode, beside a page's number when the page has no text to read (a picture, a scan without text).
mobile-page-no-text = No text on this page
# Both apps, reading mode's Aa button and its panel's name (screen reader): the text's size, font and theme.
mobile-text-options = Text options
# Both apps, reading mode's Aa panel: the slider that makes the text smaller or larger (screen reader).
mobile-text-size = Text size
# Both apps, under reading mode's Aa panel: the text's size begins at the system's text size (Dynamic Type, font size), then follows the slider.
mobile-size-from-system = Size starts from the system text size
# Both apps, reading mode's Aa panel: text set in a typeface with serifs (one short word).
mobile-serif = Serif
# Both apps, reading mode's Aa panel: text set in a typeface without serifs (one short word).
mobile-sans = Sans
# Both apps, reading mode's theme: light or dark as the system is (one short word).
mobile-theme-auto = Auto
# Both apps, reading mode's theme: warm, paper-coloured background with brown text (one short word).
mobile-sepia = Sepia
# Both apps, reading mode: a figure drawn from its page, as a screen reader names it; $page is the page's number.
mobile-figure-page = Figure, page { $page }
# Both apps, reading mode: a table drawn from its page, as a screen reader names it; $page is the page's number.
mobile-table-page = Table, page { $page }
# Both apps, reading mode, under a table drawn from its page: shows its cells as text instead.
mobile-as-text = As text
# Both apps, reading mode, under a table shown as text: shows it drawn as it is on its page again.
mobile-as-on-page = As on the page
# Both apps, reading mode, under a table (and a figure's hint): goes back to the pages, at that table or figure.
mobile-show-on-page = Show on page
# Both apps, reading mode: a footnote's mark (∗, †, 1) as a screen reader says it, in its paragraph; $n is the footnote's number.
mobile-footnote = Footnote { $n }
# Both apps, reading mode's Contents for a document with no outline when no headings were found in it.
mobile-no-headings = No headings found
# Both apps, the reader's reading mode switch (a toggle with a page-of-text icon, selected while reading): its name for a screen reader, and the tablet's More menu item.
mobile-reading-mode = Reading mode
# Both apps, reading mode, under a page's number when the page is mostly a form: it's read and filled in as the page (Show on page goes there).
mobile-page-form = This page is a form: fill it in on the page
# Both apps, the picked pages' More menu and the reader's search: an empty page after the last picked page (else the page in view), its size (the desktop's Insert blank page).
mobile-insert-blank-page = Insert blank page
# Both apps, the Watermark sheet's style choice: text at an edge of the pages (beside Watermark, across them).
mobile-stamp = Stamp
# Both apps, the Stamp sheet's button that stamps the pages.
mobile-add-stamp = Add stamp
# Both apps, Add's item and the reader's search for text stamped on the pages, its sheet's title, and its style choice: large faint text across the page.
mobile-watermark = Watermark
# Both apps, the Stamp sheet's text field's label.
mobile-stamp-text = Text
# Both apps, under the Stamp sheet's text field: $number, $total and $file are codes the person types ({page}, {pages}, {file}), shown as they are.
mobile-stamp-text-help = { $number }, { $total } and { $file } are filled in.
# Both apps, under the Stamp sheet's text field when Add stamp is tapped with no text.
mobile-stamp-text-needed = Type the stamp’s text.
# Both apps, the Stamp sheet's label over the 3 × 3 grid of where the stamp goes.
mobile-stamp-position = Position
# Both apps, a place in the Stamp sheet's grid, as a screen reader names it.
mobile-at-top-left = Top left
# Both apps, a place in the Stamp sheet's grid.
mobile-at-top = Top
# Both apps, a place in the Stamp sheet's grid.
mobile-at-top-right = Top right
# Both apps, a place in the Stamp sheet's grid.
mobile-at-left = Left
# Both apps, a place in the Stamp sheet's grid.
mobile-at-centre = Centre
# Both apps, a place in the Stamp sheet's grid.
mobile-at-right = Right
# Both apps, a place in the Stamp sheet's grid.
mobile-at-bottom-left = Bottom left
# Both apps, a place in the Stamp sheet's grid.
mobile-at-bottom = Bottom
# Both apps, a place in the Stamp sheet's grid.
mobile-at-bottom-right = Bottom right
# Both apps, the Stamp sheet's slider: the text's size in points.
mobile-stamp-size = Size
# Both apps, the Stamp sheet's slider: how see-through the stamp is.
mobile-stamp-opacity = Opacity
# Both apps, the Stamp sheet's choice of pages (when some are picked): every page.
mobile-stamp-all-pages = All pages
# Both apps, the Stamp sheet's choice of pages: the picked ones; $count how many.
mobile-stamp-selected-pages = { $count ->
    [one] Selected page
   *[other] { $count } selected pages
}
# Both apps, under the Stamp sheet's text field when the core refuses the text: a character the standard fonts (Western European) can't show.
mobile-stamp-cant-set = Some of these characters can’t be stamped: the stamp’s font has Western European letters only.
## Stamps on the phones: Add ▸ Stamp's sheet, a new stamp, a placed one. (mobile-stamp and mobile-add-stamp are the watermark sheet's.)
# Both apps, Add ▸ Stamp (and the iPad's toolbar): puts a stamp, such as Approved or a company seal, on the page.
mobile-stamps = Stamp
# Both apps, the stamps sheet's title.
mobile-stamps-title = Stamps
# Both apps, the stamps sheet's group of the person's own stamps.
mobile-stamps-mine = Your stamps
# Both apps, the stamps sheet's group of built-in stamps (Approved, Draft…).
mobile-stamps-standard = Standard
# Both apps, the stamps sheet's header button: a new stamp.
mobile-stamps-new = New
# Both apps, the title of the menu (iOS) or sheet (Android) of where a new stamp comes from.
mobile-stamps-new-from = New stamp from
# Both apps, a new stamp from a picture in Photos (the gallery).
mobile-stamps-photos = Photos
# Both apps, a new stamp from a photo taken now (the paper is taken out).
mobile-stamps-camera = Camera
# Both apps, a new stamp from a file (an image or a PDF's first page).
mobile-stamps-files = Files
# Both apps, a new stamp from an image copied.
mobile-stamps-paste = Paste
# Both apps, a new stamp of words typed.
mobile-stamps-text = Text
# Both apps, the new text stamp's title.
mobile-stamps-new-title = New stamp
# Both apps, the new text stamp's field: its words (lines after the first are smaller).
mobile-stamps-words = Words
# Both apps, the words field's placeholder: an example stamp's word, as on an invoice.
mobile-stamps-words-empty = Paid
# Both apps, before the buttons that put a field into the words.
mobile-stamps-add = Add
# Both apps, a button: puts the date (filled in when placed) into the words.
mobile-stamps-field-date = Date
# Both apps, a button: puts the person's name (filled in when placed) into the words.
mobile-stamps-field-name = Name
# Both apps, a button: puts the page number (filled in when placed) into the words.
mobile-stamps-field-page = Page
# Both apps, the new text stamp's frame choice.
mobile-stamps-border = Border
# Both apps, no frame around the stamp's words.
mobile-stamps-border-none = None
# Both apps, one frame around the stamp's words.
mobile-stamps-border-box = Box
# Both apps, two frames, one inside the other.
mobile-stamps-border-double = Double
# Both apps, the stamp's name in the person's stamps.
mobile-stamps-name = Name
# Both apps, the new text stamp's button: keeps it and places it.
mobile-stamps-save = Save stamp
# Both apps, under the words field when Save is pressed with none.
mobile-stamps-need-words = Type the stamp’s words first.
# Both apps, when Paste finds no image copied.
mobile-stamps-no-image = There’s no image to paste.
# Both apps, when an image can't be made a stamp; $error is a technical reason in English.
mobile-stamps-cant-use = Can’t use this image: { $error }
# Both apps, deletes one of the person's own stamps (menu item, swipe).
mobile-stamps-delete = Delete stamp
# Both apps, a standard stamp's word, as stamps print it.
mobile-stamp-approved = Approved
# Both apps, a standard stamp's word, as stamps print it.
mobile-stamp-rejected = Rejected
# Both apps, a standard stamp's word, as stamps print it.
mobile-stamp-draft = Draft
# Both apps, a standard stamp's word, as stamps print it.
mobile-stamp-final = Final
# Both apps, a standard stamp's word, as stamps print it.
mobile-stamp-confidential = Confidential
# Both apps, a standard stamp's word, as stamps print it.
mobile-stamp-received = Received
# Both apps, a standard stamp's word, as stamps print it.
mobile-stamp-reviewed = Reviewed
# Both apps, a standard stamp's word, as stamps print it.
mobile-stamp-for-comment = For comment
# Both apps, a placed stamp as the screen reader names it; $words are its words or its name.
mobile-stamps-named = Stamp: { $words }
# Both apps, a placed stamp's menu: turns it a quarter clockwise.
mobile-stamps-turn = Turn 90°
# Both apps, the screen reader's action on a placed stamp: turns it 15° clockwise.
mobile-stamps-turn-right = Turn clockwise
# Both apps, the screen reader's action on a placed stamp: turns it 15° anticlockwise.
mobile-stamps-turn-left = Turn anticlockwise
# Both apps, a placed stamp's menu: how faint it's drawn.
mobile-stamps-opacity = Opacity
# Both apps, a placed stamp's menu: keeps it in the person's stamps.
mobile-stamps-save-mine = Save to my stamps
# Both apps, a brief message once Save to my stamps is done.
mobile-stamps-saved = Saved to your stamps
# Both apps, the screen reader's action on a placed stamp: moves it up.
mobile-stamps-move-up = Move up
# Both apps, the screen reader's action on a placed stamp: moves it down.
mobile-stamps-move-down = Move down
# Both apps, the screen reader's action on a placed stamp: makes it bigger.
mobile-stamps-bigger = Make bigger
# Both apps, the screen reader's action on a placed stamp: makes it smaller.
mobile-stamps-smaller = Make smaller
# Both apps, Settings' section for stamps.
mobile-stamps-settings = Stamps
# Both apps, under Settings' name field for stamps.
mobile-stamps-your-name-about = Standard stamps carry it with the date.
# Both apps, Settings: writes the person's stamps into one file, to share.
mobile-stamps-export = Export stamps
# Both apps, Settings: adds the stamps in such a file.
mobile-stamps-import = Import stamps
# Both apps, after Import stamps; $count is how many were added.
mobile-stamps-imported = { $count ->
    [one] One stamp imported.
   *[other] { $count } stamps imported.
}
# Both apps, when Export or Import fails; $error is a technical reason in English.
mobile-stamps-cant-file = Can’t do that: { $error }
# Both apps, a command in the reader's search when a page number is typed, and an outline entry's long-press menu: goes to that page; $page is its number.
mobile-go-to-page-number = Go to page { $page }
# Both apps, the notice when a damaged file was read repaired (Android: under the reader's bar; iOS: over the pages, with Save a copy…), the desktop's words; $app is the app's name.
mobile-repaired-notice = This file was damaged. { $app } repaired it for viewing; the file on disk is unchanged.
# Both apps, the dot after a document's name while it has unsaved changes (screen reader; one word).
mobile-edited = Edited
# Both apps, the title of the alert after saving a document's changes failed; $name is its file name.
mobile-save-failed = Couldn’t save “{ $name }”
# Both apps, under that title when the file couldn't be written.
mobile-save-failed-about = The file is as it was, and your changes are still here (and kept in case the app closes). Try again, or save a copy somewhere else.
# Android, a scan draft's menu on Home: throws the draft away.
mobile-discard = Discard
# iOS, the menu over selected text: strikes it through.
mobile-strike = Strike-through
# iOS, the text box's text field's placeholder.
mobile-text = Text
# Both apps, the reader's Add (iOS's bar, Android's dock), its menu of what can be put on a page; on iOS also the button that puts a note or text box on the page once its text is typed.
mobile-add = Add
# Both apps, under that title when the file can't be changed where it is (another app's copy, a read-only folder).
mobile-save-read-only = It can’t be changed where it is. Save a copy to keep your changes; they’re kept here meanwhile.
# Android, the alert when leaving with changes that couldn't be saved: leaves (the changes stay kept, offered again next time).
mobile-leave-anyway = Leave anyway
# Both apps, the markup bar's button that opens the signatures.
mobile-sign = Sign
# Both apps, the signatures sheet's title.
mobile-signatures = Signatures
# iOS, the button that makes a new signature, and that sheet's title.
mobile-sign-new = New signature
# iOS, under that title.
mobile-sign-new-about = Draw it, type it, or use a picture of it. It’s placed on the page as you see it here.
# iOS, how a new signature is made: drawn on the pad.
mobile-sign-draw = Draw
# iOS, how a new signature is made: typed, set in a script face.
mobile-sign-type = Type
# iOS, how a new signature is made: from a picture of it.
mobile-sign-image = Image
# Both apps, on the pad's line, before anything is drawn.
mobile-sign-here = Sign here
# iOS, the drawing pad, as a screen reader names it.
mobile-sign-pad = Signature pad
# iOS, the choice of the signature's ink (black or blue).
mobile-sign-ink = Ink
# iOS, the typed signature's field placeholder.
mobile-sign-your-name = Your name
# iOS, under a signature's picture.
mobile-sign-image-note = The paper is taken out; only the ink is placed.
# iOS, the button that keeps the new signature and places it.
mobile-sign-save = Save signature
# Both apps, under the pad when Save signature is pressed with nothing drawn.
mobile-sign-need-drawing = Draw your signature in the box first.
# Both apps, under the field when Save signature is pressed with nothing typed.
mobile-sign-need-name = Type your name first.
# Both apps, when Save signature is pressed with no picture chosen.
mobile-sign-need-image = Choose a picture of your signature first.
# iOS, a kept signature's menu: deletes it from this device.
mobile-sign-delete = Delete signature
# Both apps, the button that empties the signature pad (shown once something is drawn). On Android also Settings' Storage row's button: clears page images and thumbnails.
mobile-clear = Clear
# iOS, under the kept signatures: where they're kept.
mobile-sign-kept = Kept on this device only.
# iOS, the button that picks a signature's picture from Photos.
mobile-sign-from-photos = From Photos
# iOS, the button that picks a signature's picture from Files.
mobile-sign-from-files = From Files
# Both apps, the pill while filling a form in a certified document (signed by its author, allowing form filling).
mobile-form-certified = This document is certified: filling its form may invalidate the certification
# Both apps, the same pill for a certified document that allows no changes at all.
mobile-form-certified-locked = This document is certified against any change: filling its form invalidates the certification
# Both apps, the button over the keyboard that goes to the form's previous field.
mobile-previous-field = Previous field
# Both apps, the button over the keyboard that goes to the form's next field.
mobile-next-field = Next field
# iOS, the field in a combo box's list for text of one's own, its placeholder.
mobile-choice-other = Other
# Android, a kept signature, as a screen reader names it (a tap places it).
mobile-signature-n = Signature { $n }
# Android, the button beside a kept signature that deletes it.
mobile-delete-signature = Delete signature
# Android, under the kept signatures: they're stored in the app's own files, on this phone or tablet only.
mobile-kept-on-device = Kept on this device only.
# Android, the signature sheet's button that makes a new one, and the title over it.
mobile-new-signature = New signature
# Android, where a new signature comes from (Draw, Type, Image), as a screen reader names the choice.
mobile-signature-from = Signature from
# Both apps, a new signature drawn with a finger or a stylus (one word); also the reader's dock's Draw, which turns on drawing on the pages (a verb).
mobile-draw = Draw
# Android, a new signature typed as a name (one word).
mobile-type = Type
# Both apps, a new signature from a picture of it (one word); also Add ▸ Image in the reader, a picture put on the page.
mobile-image = Image
# Android, the label of the field a typed signature's name goes in.
mobile-sign-name = Name
# Android, that field's placeholder.
mobile-your-name = Your name
# Android, the box a signature is drawn in, as a screen reader names it.
mobile-signature-pad = Signature pad
# Android, in the box until a name is typed.
mobile-typed-empty = Your name, as a signature
# Android, in the box until a picture is chosen.
mobile-image-empty = A photo or scan of your signature on light paper
# Android, beside Choose image: what happens to the picture.
mobile-image-note = The paper is taken out; only the ink is placed.
# Android, the button that opens the system's photo picker for a signature's picture.
mobile-choose-image = Choose image…
# Android, the button that keeps the new signature and places it.
mobile-save-signature = Save signature
# Android, under the box when the chosen file can't be read as a picture.
mobile-not-a-picture = That picture can’t be read. Try another.
# Android, Home's button (and its empty list's second action) that opens the camera to scan pages into a new PDF.
mobile-scan-document = Scan a document
# Android, the reader's More menu: scans pages with the camera, added after the page in view.
mobile-scan-pages = Scan pages
# Android, at the top of the camera while scanning into a new document (kept in the app's Scans folder).
mobile-scan-new-pdf = New PDF in Scans
# Android, at the top of the camera while scanning into an open document; $page is the page the scans follow, $name the document.
mobile-scan-after-page = After page { $page } · { $name }
# Android, the camera's close button (the scan is kept, to resume).
mobile-close = Close
# Android, the camera's torch button, as a screen reader names it.
mobile-torch = Torch
# Android, the camera's shutter, as a screen reader names it.
mobile-capture-page = Capture page
# Android, the camera's switch that takes a page by itself once it's held steady (one short word), and the colour mode that picks text or colour by itself.
mobile-auto = Auto
# Android, that switch as a screen reader names it.
mobile-auto-capture = Auto-capture
# iOS, a switch's state as VoiceOver says it (the camera's Auto-capture).
mobile-on = On
# iOS, the same, off.
mobile-off = Off
# Android, the camera's guidance when no page is in view.
mobile-line-up-page = Line up the page
# Android, the camera's guidance when a page is found but still moving.
mobile-hold-steady = Hold steady
# Android, the camera's guidance when the page is held steady and can be taken.
mobile-page-found = Page found
# Android, the camera's guidance when the page is too small in the frame.
mobile-move-closer = Move closer
# Android, the camera's page stack, as a screen reader names it.
mobile-pages-captured = { $count ->
    [one] { $count } page captured
   *[other] { $count } pages captured
}
# Android, the review's button that goes back to the camera for more pages.
mobile-keep-scanning = Keep scanning
# Android, the review's button that opens the page's corners to move.
mobile-crop = Crop
# Android, turns a scanned page a quarter turn.
mobile-rotate = Rotate
# Android, takes the selected page again with the camera.
mobile-retake = Retake
# Android, a scanned page's colour mode for text: black and white, smallest (one short word).
mobile-text-mode = Text
# Android, a scanned page's colour mode that keeps every colour (one short word).
mobile-colour-mode = Colour
# Android, the review's main button; $name is the open document the pages go into.
mobile-add-pages = { $count ->
    [one] Add { $count } page to { $name }
   *[other] Add { $count } pages to { $name }
}
# Android, the review's main button for a new document.
mobile-save-as-pdf = Save as PDF
# Android, a scanned page in the review, as a screen reader names it; $size is its size in the file.
mobile-scanned-page = Page { $page }, scanned, { $size }
# Android, puts a page's corners back where the camera found them.
mobile-reset = Reset
# Android, the pill over the reader after scanned pages were added (beside Undo).
mobile-pages-added = { $count ->
    [one] { $count } page added
   *[other] { $count } pages added
}
# Android, Home's row for a scan closed before its pages were added.
mobile-unfinished-scan = Unfinished scan
# Android, under that row's title: how many pages, and the document they're for.
mobile-scan-for = { $count ->
    [one] { $count } page for { $name }
   *[other] { $count } pages for { $name }
}
# Android, that row's button: back to the camera with its pages.
mobile-resume-scan = Resume scan
# Android, in the camera's place when the app may not use the camera.
mobile-camera-off = Camera access is off. Turn it on in Settings.
# Android, the button beside that: the app's page in the system's settings.
mobile-open-settings = Open settings
# Android, in the camera's place when it couldn't be started.
mobile-camera-failed = Couldn’t use the camera. Try again.
# Android, in the review when adding or saving the pages failed (they stay in the scan).
mobile-scan-not-saved = { $count ->
    [one] Couldn’t save. Your page is kept.
   *[other] Couldn’t save. Your { $count } pages are kept.
}
# Android, a pill while the text recognition models download (the first time a scan needs them); $percent is how much has come.
mobile-getting-ocr = Getting text recognition · { $percent }%
# Android, the file name of a scan saved with no document open (in the app's Scans folder); $date like 2026-11-29, $time like 14.32.
mobile-scan-untitled = Scan { $date } { $time }
# Android, over the camera when a photo couldn't be written to the scan (a full disk, as a rule); shown until a page is kept.
mobile-page-not-kept = Couldn’t keep that page. Free up some space, then take it again.
# iOS, the system's question about the camera (Info.plist's NSCameraUsageDescription): why the app wants it.
mobile-camera-usage = To scan pages into PDFs. The photos stay in the app.
# iOS, a scanned page's corner in the corner editor, as a screen reader names it (moved with swipes up and down).
mobile-corner-top-left = Top left corner
# iOS, the same, another corner.
mobile-corner-top-right = Top right corner
# iOS, the same, another corner.
mobile-corner-bottom-right = Bottom right corner
# iOS, the same, another corner.
mobile-corner-bottom-left = Bottom left corner
# iOS, on the camera and in the scan's review when a page or a change couldn't be written to the device (the scan so far is kept).
mobile-scan-write-failed = Couldn’t keep that. Check the space on this device and try again.
# Both apps, the scanner's auto-capture control: the option that takes pages only with the shutter (one short word).
mobile-manual = Manual
# Both apps, over the camera right after a page is taken (beside Undo); $page is its number in the scan.
mobile-scan-page-added = Page { $page } added
# Both apps, a scanned page's menu: moves it one place earlier.
mobile-move-left = Move left
# Both apps, a scanned page's menu: moves it one place later.
mobile-move-right = Move right
# Both apps, a scanned page's menu: opens the manual margin brush editor to clean a thumb or edge shadow.
mobile-clean-margin = Clean margin
# Both apps, scan review banner when a finger or thumb appears to overlap printed text (non-destructive retake nudge).
mobile-thumb-over-text = Thumb may cover text
# Both apps, manual margin brush editor: label beside the brush size slider.
mobile-brush = Brush
# Both apps, manual margin brush editor: applies the text-safe harmonic fill to the brushed margin.
mobile-apply = Apply
# Both apps, manual margin brush editor: confirmation pill after applying the text-safe margin fill.
mobile-text-protected = Text protected · 0 ink px touched
# Both apps, a scanned page's menu, last: deletes the page from the scan.
mobile-delete-page = Delete page
# Both apps, on a scanned page's preview while it's being made (cut along its corners, flattened).
mobile-straightening = Straightening…
# Both apps, under the scan review's title: the scan's size in the file ($size, like 296 kB), and that its text can be searched.
mobile-scan-size = { $size } · searchable
# Android, under the scan review's title instead of mobile-scan-size when text recognition's models couldn't be downloaded (offline): the scan's size ($size, like 296 kB), and that its text can't be searched.
mobile-scan-size-unsearchable = { $size } · not searchable
# Android, the scan review, under its title when text recognition's models couldn't be downloaded (offline), beside Try again (which downloads them and reads the pages).
mobile-scan-unread = Text recognition couldn’t be downloaded, so this scan won’t be searchable. Connect to the internet and try again.
# Both apps, the scan review's colour mode control (Auto, Text, Colour), as a screen reader names it.
mobile-colour-mode-label = Colour mode
# Both apps, the camera's tip when it's too dark to find the page and the torch is off (its action, Turn on light, follows).
mobile-tip-dark = More light helps
# Both apps, the action in the too-dark tip: switches the torch on.
mobile-tip-dark-action = Turn on light
# Both apps, the camera's tip when it's too dark with the torch on, or no torch.
mobile-tip-dark-no-torch = Find more light
# Both apps, the camera's tip when the picture is blurred or moving.
mobile-tip-moving = Hold the phone still
# Both apps, the camera's tip when the page hardly stands out from what it lies on.
mobile-tip-contrast = Try a darker surface
# Both apps, the camera's tip when the page runs past the edge of the picture.
mobile-tip-partial = Move back a little
# Both apps, drawing's tool in the drawing pill: draws freehand lines (the desktop's pen).
mobile-pen = Pen
# Both apps, the help shown for a moment as the dock's Highlight comes on: a finger drawn across text highlights it.
mobile-highlight-hint = Drag across text to highlight it
# Both apps, the help shown for a moment after Add ▸ Note: a tap on the page places the note there.
mobile-note-hint = Tap where the note goes
# Both apps, the help shown for a moment after Add ▸ Text box: a tap (or a drag, for its size) places the box there.
mobile-text-box-hint = Tap where the text goes
# Both apps, said for a moment when the reader's Undo is tapped with nothing to undo.
mobile-nothing-to-undo = Nothing to undo
# Both apps, Edit text's note on a line of a block that can't be changed as a paragraph; $why is the editor's reason (in English).
mobile-text-line-only = Changed a line at a time: { $why }
# Both apps, the bar's button while a paragraph is being changed: change only the line the caret is on (the desktop's Option-click).
mobile-text-one-line = Edit one line
# Both apps, the bar's button for a paragraph told wrong: split it in two before the caret's line.
mobile-text-split = Split before this line
# Both apps, the bar's button for a paragraph told wrong: join it with the block below it.
mobile-text-join = Join with the next
# Both apps, the bar's note when a paragraph as typed is too long for the space below it.
mobile-text-wont-fit = It doesn’t fit in the space below it
# Both apps, the bar's button that sets the paragraph smaller to fit; $size is the type size it'd be, in points.
mobile-text-fit = Fit ({ $size } pt)
# Both apps, said after the note above when even a tenth smaller won't fit.
mobile-text-fit-none = A tenth smaller, it still doesn’t fit
# Both apps, the bar's button that sets the paragraph over what's below it.
mobile-text-overlap = Let it overlap
# Both apps, the button offered after a paragraph got a line or more shorter: pull the text below up into the space.
mobile-text-close-up = Close up the space
# Both apps, the title of the message after saving a signed file whose text was changed.
mobile-text-saved-signed = Saved as an update
# Both apps, that message's explanation.
mobile-text-saved-signed-about = The file is signed, so the text you replaced is still in its history.
# Both apps, the title of the message when Edit text finds text it can't change there (the reason follows, from the editor).
mobile-text-not-editable = This text can’t be edited
# Both apps, Edit text's note under the field as it's typed; $count characters, $font the line's font, $other the standard font that sets them.
mobile-text-substituted = { $count ->
    [one] { $count } character isn’t in { $font }: it’s set in { $other }
   *[other] { $count } characters aren’t in { $font }: they’re set in { $other }
}
# Both apps, Edit text's note under the field: characters no font has, so the line can't be changed to it; $font the line's font.
mobile-text-cant-set = { $count ->
    [one] { $count } character can’t be set: neither { $font } nor the standard fonts have it
   *[other] { $count } characters can’t be set: neither { $font } nor the standard fonts have them
}
# Both apps, the Pages sheet's button that starts picking pages (Done ends it).
mobile-select = Select
# Both apps, the Pages sheet's title while picking pages, before any is picked.
mobile-select-pages = Select pages
# Both apps, the Pages sheet's + menu: its title, the gap new pages go into (after the last picked page, else the page in view); also the + button's name for a screen reader. $page is the page before the gap.
mobile-insert-after-page = Insert after page { $page }
# Both apps, the Pages sheet's + menu: puts an empty page into that gap, the size of the page before it.
mobile-blank-page = Blank page
# Both apps, the Pages sheet's + menu: every page of a PDF the person picks goes into that gap.
mobile-insert-file = From file…
# Both apps, an outline entry's long-press menu: picks its section's pages in the Pages sheet (Select mode), for the bar's actions; $from and $to are the section's first and last page.
mobile-select-page-range = Select pages { $from }–{ $to }
# Both apps, the same, for a section that's one page.
mobile-select-one-page = Select page { $page }
# Both apps, the picked pages' action: saves them as a new PDF (the document stays as it is).
mobile-extract = Extract
# Both apps, a page menu's item (iOS: long press on a thumbnail): Extract, which asks where the new PDF goes.
mobile-extract-more = Extract…
# Both apps, the suggested name of the PDF Extract makes; $name the document's (without .pdf), $pages the pages ("2–3, 5").
mobile-extracted-name = { $count ->
    [one] { $name }, page { $pages }
   *[other] { $name }, pages { $pages }
}
# Both apps, said for a moment after Extract wrote its file; $name the file's.
mobile-extracted = Saved “{ $name }”
# Both apps, said when every page is picked and Delete is tapped: a PDF can't have none.
mobile-keep-one-page = A document keeps at least one page
# iOS, the error pill when turning, deleting, duplicating, moving or adding pages failed.
mobile-couldnt-change-pages = Couldn’t change the pages
# iOS, the error pill when Delete is tapped with every page picked (mobile-keep-one-page under it).
mobile-couldnt-delete-pages = Couldn’t delete every page
# iOS, the error pill when a PDF couldn't be put in after a page; $name is its file name.
mobile-couldnt-add-file = Couldn’t add “{ $name }”
# iOS, the error pill when the pages picked couldn't be saved as a new PDF (Extract).
mobile-couldnt-save-pages = Couldn’t save the pages
# iOS, the error pill when the pages picked couldn't be made into a PDF to share.
mobile-couldnt-share-pages = Couldn’t share the pages
# iOS, the error pill when Share's Word or Excel file couldn't be made.
mobile-couldnt-export = Couldn’t export the document
# iOS, the error pill when a text box typed on the page couldn't be kept.
mobile-couldnt-keep-text-box = Couldn’t keep the text box
# iOS, under an error pill's title: nothing was changed, and what to do.
mobile-as-it-was = The document is as it was. Try again.
# Both apps, a wide window's top bar: the small ▾ beside a tool, which opens its options; $name is the tool (Highlight), as the desktop's tool-options.
mobile-tool-options = { $name } options
# iOS, said until dismissed when an edit made before last time's unsaved changes were restored (as the document opens) brought them back instead of being made (its page numbers may name other pages now).
mobile-restored-first = Changes from last time are back. Try that again.
# Android, the error pill over the pages when pages from another PDF (Pages ▸ + ▸ From file…) couldn't be put in; $name is that file's name.
mobile-insert-failed = Couldn’t add pages from “{ $name }”
# Android, an error pill's button: shows what went wrong, in the engine's words.
mobile-details = Details

## The Windows setup (apps/setup): one small window, one button that becomes its progress.

# The setup window's title.
setup-title = { $name } setup
# Under the app's name: what it is, in a few words.
setup-tagline = A fast PDF reader
# Linux: the desktop entry's GenericName, what kind of app it is in launchers (its Comment is setup-tagline).
desktop-generic-name = PDF Reader
setup-install = Install
setup-uninstall = Uninstall
setup-try-again = Try again
setup-close = Close
# Progress, inside the bar the button became.
setup-closing = Closing { $name }…
setup-installing = Installing… { $percent }%
setup-finishing = Getting { $name } ready…
# After 8 s of setup-finishing: most of the wait is Windows checking the new program, once.
setup-checking = Windows is checking { $name } (only this once)…
setup-removing = Removing { $name }…
# Uninstall's window, before and after.
setup-uninstall-note = Your settings and documents stay.
setup-removed = { $name } is removed. Your settings stay.
# Errors, under the app's name, until the next try.
setup-still-running = { $name } is still open. Close it, then try again.
setup-empty = This setup has no app in it. Download it again.
setup-failed = Couldn’t install: { $reason }
setup-remove-failed = Couldn’t remove it: { $reason }

## The default PDF reader: Settings' row, and a toast that offers it once.

default-app = Default PDF reader
default-app-is = { $name } opens PDF files.
default-app-other = Another app opens PDF files.
# Windows: apps can't make themselves the default there; Set as default opens its Default apps.
default-app-other-windows = Another app opens PDF files. Windows lets only you change that, in its settings.
default-app-set = Set as default
# Windows lets only the person choose: Default apps opened on the app.
default-app-choose = In Default apps, choose { $name } for .pdf files.
default-app-failed = Couldn’t make { $name } the PDF reader: { $reason }
default-app-toast = Open PDFs with { $name }
default-app-toast-about = PDF files open in another app now.

## Windows: the app's own offers, once installed (the setup has no options).

# Settings: text recognition's models (PP-OCR), fetched when a scan first needs them.
ocr-models = Text recognition
ocr-models-about = Reads scans better. 31 MB, downloaded when first needed.
# The row on the Text recognition page (not its title again).
ocr-models-row-title = Recognition models
ocr-models-download = Download
ocr-models-try-again = Try again
ocr-models-ready = Downloaded
ocr-models-percent = { $percent }%
# In the pill row while they download, or why they didn't.
ocr-models-downloading = Getting text recognition… { $percent }%
ocr-models-failed = Couldn’t download text recognition: { $reason }. Try again in Settings.
ocr-models-row-failed = Couldn’t download: { $reason }.
ocr-models-offline = no internet connection
ocr-models-stopped = the download stopped (curl { $code })
# Linux: the models come over the system's curl, which isn't there.
ocr-models-no-curl = curl isn’t installed
ocr-models-damaged = a file arrived damaged

## Agents working in the window (OpenCode, and other apps through MCP).

# Edit ▸ Undo while an agent's edit is next; $agent is its name (OpenCode, Claude), $label what it said the edit does.
agents-undo-title = Undo { $agent }: { $label }
# The pill over the pages while an agent works, as a screen reader names it; $agent is its name, $document the file's name.
agents-working = { $agent } is working in { $document }
# The pill after Stop, to a screen reader; $agent is its name.
agents-stopped = You stopped { $agent }. Its changes are kept.
agents-stop = Stop
agents-resume = Resume
# After Stop: take back what the agent changed in the document.
agents-undo-changes = Undo its changes
# The pill over the pages while an agent works: its step in a few words, after the agent's name.
agents-step-reading = Reading
agents-step-marking = Marking up
agents-step-redacting = Redacting
# Pages rotated, cropped or resized.
agents-step-turning = Turning pages
# Pages moved, added or removed.
agents-step-arranging = Arranging pages
agents-step-writing = Writing
# The agent works in a document that isn't the one in front; $document is the file's name.
agents-in-document = Working in { $document }
# The agent needs a locked file's password from the person.
agents-waiting-password = Waiting for the password
# After Stop.
agents-stopped-step = Stopped
# The agent's turn ended in an error.
agents-failed = Couldn’t finish
# Takes the pill of an agent that couldn't finish away.
agents-dismiss = Dismiss
# What a screen reader says at each new step; $agent is its name, $step one of the steps above.
agents-said = { $agent }: { $step }
# Settings: the section's heading.
agents-section = Agents
agents-opencode = OpenCode
# A small label beside OpenCode in Settings: the feature is new.
agents-beta = Beta
agents-opencode-about = Let OpenCode’s agent work in this window: open, read, point things out, highlight and save. You see what it does and can stop it.
agents-opencode-connected = Connected. OpenCode’s agent can work in this window.
agents-opencode-not-running = Connected. OpenCode isn’t running; its agent can work here once it starts.
# $version is OpenCode's version, as 2.2.0.
agents-opencode-too-old = This OpenCode ({ $version }) can’t connect to apps yet. Update it to 2.3.1 or later.
agents-opencode-not-installed = OpenCode isn’t installed. With it, its agent can work with your PDFs in this window.
agents-opencode-not-ours = The address OpenCode registered doesn’t belong to OpenCode running as you, so nothing is sent to it.
agents-connect = Connect
agents-disconnect = Disconnect
agents-get-opencode = Get OpenCode
agents-update-opencode = Update OpenCode
# Settings: the row for agents in other apps.
agents-local = Other apps
# The switch's label for screen readers; $app is this app's name.
agents-local-switch = Let other apps control { $app } (MCP)
agents-local-about = Let other apps control { $app } (MCP): Claude, Cursor, Codex and others start it as a server, with Copy setup.
# $count is a number.
agents-local-connected = Connected apps: { $count }
agents-copy-setup = Copy setup
agents-copy-claude = For Claude Desktop
agents-copy-cursor = For Cursor
agents-copy-codex = For Codex
agents-copy-json = As JSON
# Settings, while an agent works; $agent is its name.
agents-working-now = { $agent } is working now.
# What an agent app's call gets while the server is off; $app is this app's name.
agents-local-off-error = { $app }’s MCP server is off. Switch on “Let other apps control { $app }” in { $app }’s Settings, under Agents, then try again.
agents-local-not-listening = { $app } didn’t start its MCP server in time. Open { $app }, check Settings, under Agents, then try again.
# The offer to connect OpenCode, bottom right; $app is this app's name.
agents-offer-title = Use { $app } with OpenCode
agents-offer-about = OpenCode is on this computer. Connect it, and its agent can open, read and highlight your PDFs in this window while you watch.
# Connect OpenCode's dialog, while it connects (after Connect, on the offer or in Settings).
agents-connecting = Connecting to OpenCode…
agents-connecting-about = Looking for OpenCode on this computer.
# Connect OpenCode's dialog once connected.
agents-connected-title = All set up
# $app is this app's name.
agents-connected-about = You can now talk to OpenCode and let it control { $app }.
# Connect OpenCode's dialog when it couldn't connect; one of the reasons below, or Settings' own, follows.
agents-connect-failed = Couldn’t connect to OpenCode
# Connected, OpenCode's server isn't running: it connects when the server starts.
agents-opencode-not-started = OpenCode isn’t running. Start it and it connects on its own, or try again.
# OpenCode gave no answer in time.
agents-connect-silent = OpenCode didn’t answer. Check that it’s running, then try again.
agents-open-settings = Open settings
agents-try-again = Try again
# Edit menu: stop the agent working in the window (its later calls are refused until Resume).
agents-stop-menu = Stop the agent
agents-resume-menu = Resume the agent
# Settings, Agents: OpenCode's command is up to date but its background server still runs the old one; $installed and $running are versions (2.4.3, 2.2.6).
agents-opencode-server-old = OpenCode is updated ({ $installed }), but its background server still runs the old version ({ $running }). Restart the server to connect; open OpenCode sessions reconnect.
# Button: restarts OpenCode's background server.
agents-restart-server = Restart OpenCode server
# In place of the button while OpenCode updates.
agents-updating-opencode = Updating OpenCode…
# In place of the button while OpenCode's server restarts.
agents-restarting-server = Restarting the OpenCode server…
# The update failed; $reason is OpenCode's own message, in English.
agents-update-failed = Couldn’t update OpenCode: { $reason }
# The restart failed; $reason is OpenCode's own message, in English.
agents-restart-failed = Couldn’t restart the OpenCode server: { $reason }

# Reading mode: the document as one column of text. The command and the toolbar's control's name.
reading-mode = Reading mode
# View menu, in reading mode: the text a size up or down (⌘+ and ⌘− do it too).
reading-bigger = Bigger text
reading-smaller = Smaller text
# Reading mode's toolbar button, when the tools show their words (its tooltip says Reading mode).
reading-read = Read
# The Aa button's tooltip, and its popover's name.
reading-text-and-theme = Text size and theme
# The text's size in the Aa popover; $size is a number of points.
reading-points = { $size } pt
# The Aa popover's typefaces, and the name of that choice.
reading-serif = Serif
reading-sans = Sans
reading-face = Typeface
# The Aa popover's reading themes, and the name of that choice. Auto follows the app's light or dark.
reading-theme = Theme
reading-theme-auto = Auto
reading-theme-light = Light
reading-theme-sepia = Sepia
reading-theme-dark = Dark

## Settings ▸ General: the theme colour, the colour of primary buttons, switches and checkboxes.

# Settings row's title.
theme-colour = Theme colour
# That row's description.
theme-colour-about = Primary buttons, switches and checkboxes, and the focus, the selection, the current page and the active tool, in this colour.
# The command palette's command that sets one ($colour: a theme colour's name, below).
theme-colour-named = Theme colour: { $colour }
# The theme colours, as their swatches' tooltips and a screen reader name them: Black and white is the text colour, as without one; Verdigris is the brand's own, the green patina on copper; the others are msg-bot's palette, named after things of their colour.
theme-colour-black-and-white = Black and white
theme-colour-verdigris = Verdigris
theme-colour-harbor = Harbor
theme-colour-lagoon = Lagoon
theme-colour-sage = Sage
theme-colour-lavender = Lavender
theme-colour-rose = Rose
theme-colour-clay = Clay
theme-colour-slate = Slate
theme-colour-heather = Heather
# Reading mode: a figure drawn from its page, as a screen reader names it (its alt text follows); $page is the page's number. The mobile apps' mobile-figure-page.
reading-figure-page = Figure, page { $page }
# Reading mode: a table drawn from its page, as a screen reader names it; $page is the page's number. The mobile apps' mobile-table-page.
reading-table-page = Table, page { $page }
# A footnote's mark, and its pop-up, as assistive technology says it; $mark is the mark (1, *, †).
reading-footnote = Footnote { $mark }
# Under a figure or table: opens the page view there.
reading-show-on-page = Show on page
# Reading mode, under a page's number when the page is mostly a form (the flow's "reflows": false): it's read and filled in as the page (Show on page goes there). The mobile apps' mobile-page-form says the same.
reading-page-form = This page is a form: fill it in on the page
# Reading mode, beside a page's number when the page has no text to read (a picture, a scan without text). The mobile apps' mobile-page-no-text says the same.
reading-page-no-text = No text on this page
# Under a table: show its cells as text, or as the page draws it.
reading-as-text = As text
reading-as-on-page = As on the page
# The sidebar in reading mode: the document's contents.
reading-contents = Contents
# Contents when the document has no outline: none found, or still looking.
reading-no-headings = No headings found
reading-finding-headings = Finding the headings
# Both apps, the reader's More menu: opens the Export sheet, which writes the document as a Word or Excel file to share or save.
mobile-export = Export
# Both apps, the reader's More menu: opens the Export sheet (Word or Excel).
mobile-export-menu = Export…
# Both apps, the Export sheet, a choice: a Word document (.docx).
mobile-export-word = Word
# Both apps, under Word in the Export sheet: what the file has.
mobile-export-word-about = Headings, lists, tables and figures, ready to edit.
# Both apps, the Export sheet, a choice: an Excel workbook (.xlsx).
mobile-export-excel = Excel
# Both apps, under Excel in the Export sheet: what the file has.
mobile-export-excel-about = Each table on a sheet of its own.
# Both apps, the Export sheet's button: writes the file and saves it where the user picks, in Files.
mobile-save-to-files = Save to Files…
# Both apps, the Export sheet: a screen reader's name for the spinner in a button while the file is written.
mobile-exporting = Exporting…
# Both apps, the Export sheet when writing the file failed; $error says why (the core's words).
mobile-export-failed = Couldn’t export: { $error }
# Both apps, the Export sheet when the file couldn't be written (a full disk, as a rule).
mobile-export-cant-write = Couldn’t export: the file couldn’t be written.
# Both apps, the Export sheet when an Excel export found no tables (the report's count), said under Excel; no file is made.
mobile-export-no-tables = No tables found in this document.
# Both apps, reading mode: a figure's or tile's action (TalkBack and VoiceOver), opening the image viewer.
mobile-open-image = Open image
# Both apps, the image viewer's title and its accessibility name: the picture's place among the document's ($n of $count, numbers) and its page ($page).
mobile-image-position = Image { $n } of { $count } · page { $page }
# Both apps, the image viewer: the accessibility action (and button) that steps to the next picture.
mobile-image-next = Next image
# Both apps, the image viewer: the accessibility action (and button) that steps to the previous picture.
mobile-image-previous = Previous image
# Both apps, the image viewer: shares the picture through the system's share sheet (to save it to Photos or Files).
mobile-image-save = Save image…
# Both apps, the image viewer: copies the picture to the clipboard.
mobile-image-copy = Copy image
# Both apps, the file name a shared picture gets: the document's name ($name, without .pdf) and the picture's number ($n).
mobile-image-file-name = { $name } image { $n }
# Both apps, the image viewer: said for a moment once the picture is copied.
mobile-image-copied = Copied
# Both apps, the image viewer: said when the picture couldn't be saved or shared.
mobile-image-save-failed = Couldn’t save the image
# Both apps, a 3D model's box on a page: the small pill on it (the letters on it, as short as can be).
mobile-scene3d-badge = 3D
# Both apps, a 3D model's box: its action (TalkBack and VoiceOver) and button, opening the model to turn it.
mobile-scene3d-open = Open 3D model
# Both apps: TalkBack's and VoiceOver's name for the open model.
mobile-scene3d-model = 3D model
# Both apps, over the model's picture while the model is read, when that takes a moment.
mobile-scene3d-loading = Preparing 3D model…
# Both apps, over a model that couldn't be read (its picture stays).
mobile-scene3d-error = Couldn’t open 3D model
# Both apps, the 3D toolbar: puts the camera back where the file has it.
mobile-scene3d-reset = Reset view
# Both apps, the 3D toolbar: the model's named views.
mobile-scene3d-views = Views
# Both apps, the Views list: the view the file opens with.
mobile-scene3d-default-view = Default view
# Both apps, the 3D toolbar: how the model is drawn (Solid, Wireframe…).
mobile-scene3d-render-mode = Render mode
# Both apps, the 3D toolbar: the lights on the model.
mobile-scene3d-lighting = Lighting
# Both apps, the 3D toolbar: the model's parts, each with its eye.
mobile-scene3d-parts = Parts
# Both apps, the Parts list: a part's eye, which hides it; $name is the part's name from the file.
mobile-scene3d-hide-part = Hide { $name }
# Both apps, the Parts list: a hidden part's eye, which shows it again.
mobile-scene3d-show-part = Show { $name }
# Both apps, the Parts list: shows every part again.
mobile-scene3d-show-all = Show all
# Both apps, the 3D toolbar: a plane cutting through the model to see inside.
mobile-scene3d-section = Cross-section
# Both apps, the 3D toolbar: the model fills the screen.
mobile-scene3d-expand = Expand
# Both apps, the 3D toolbar while the model fills the screen: back to its place on the page.
mobile-scene3d-restore = Show in page
# Both apps, the Render mode list (one at a time): lit surfaces.
mobile-scene3d-solid = Solid
# Both apps, render mode: lit surfaces with every edge drawn over them.
mobile-scene3d-solid-wireframe = Solid wireframe
# Both apps, render mode: lit surfaces with only their outlines drawn.
mobile-scene3d-solid-outline = Solid outline
# Both apps, render mode: see-through surfaces.
mobile-scene3d-transparent = Transparent
# Both apps, render mode: see-through surfaces with every edge drawn over them.
mobile-scene3d-transparent-wireframe = Transparent wireframe
# Both apps, render mode: flat surfaces with outlines, as a drawing.
mobile-scene3d-illustration = Illustration
# Both apps, render mode: lit surfaces with outlines.
mobile-scene3d-shaded-illustration = Shaded illustration
# Both apps, render mode: edges only.
mobile-scene3d-wireframe = Wireframe
# Both apps, render mode: edges only, coloured by the lights.
mobile-scene3d-shaded-wireframe = Shaded wireframe
# Both apps, render mode: edges only, those behind surfaces hidden.
mobile-scene3d-hidden-wireframe = Hidden wireframe
# Both apps, render mode: the model's points only.
mobile-scene3d-vertices = Vertices
# Both apps, render mode: the model's points only, coloured by the lights.
mobile-scene3d-shaded-vertices = Shaded vertices
# Both apps, render mode: each part as the box around it.
mobile-scene3d-bounding-box = Bounding box
# Both apps, render mode: each part as a see-through box around it.
mobile-scene3d-transparent-bounding-box = Transparent bounding box
# Both apps, render mode: each part as a see-through box around it, its edges drawn.
mobile-scene3d-transparent-bounding-box-outline = Transparent bounding box outline
# Both apps, the Lighting list (one at a time): the lights the model's file brings.
mobile-scene3d-light-artwork = From the file
# Both apps, lighting: the lights CAD programs use (CAD stays as it is).
mobile-scene3d-light-cad = CAD
# Both apps, lighting: plain white lights.
mobile-scene3d-light-white = White
# Both apps, lighting: bright daylight.
mobile-scene3d-light-day = Day
# Both apps, lighting: warm and cool night lights.
mobile-scene3d-light-night = Night
# Both apps, lighting: strong lights with sharp contrast.
mobile-scene3d-light-hard = Hard
# Both apps, lighting: red, green and blue lights.
mobile-scene3d-light-primary = Primary colours
# Both apps, lighting: blue lights.
mobile-scene3d-light-blue = Blue
# Both apps, lighting: red lights.
mobile-scene3d-light-red = Red
# Both apps, lighting: lights from the six sides of a cube.
mobile-scene3d-light-cube = Cube
# Both apps, lighting: one light from where the viewer is, as a lamp on the head.
mobile-scene3d-light-headlamp = Headlamp
# Both apps, lighting: no lights, plain colours.
mobile-scene3d-light-none = None
# Both apps, the Cross-section sheet, a choice beside X, Y and Z: no cut.
mobile-scene3d-section-off = Off
# Both apps, the Cross-section sheet: the axis the plane cuts across (the letters as in maths).
mobile-scene3d-axis-x = X
# Both apps, the Cross-section sheet: the Y axis.
mobile-scene3d-axis-y = Y
# Both apps, the Cross-section sheet: the Z axis.
mobile-scene3d-axis-z = Z
# Both apps, the Cross-section sheet: the slider that moves the plane through the model.
mobile-scene3d-section-position = Position
# Both apps, the Views list: a view the file gives no name; $n is its number.
mobile-scene3d-view-n = View { $n }
# Both apps, the Parts list: a part the file gives no name; $n is its number.
mobile-scene3d-part-n = Part { $n }

## Settings ▸ General ▸ Settings file: the person's settings and shortcuts in one file, and what in it is ignored.

# Settings ▸ General: the row for the file that holds the person's settings and shortcuts.
settings-file = Settings file
settings-file-about = Your settings and shortcuts, in a file you can edit, back up or copy to another computer.
# Button: replace the settings with a file the person picks.
settings-file-import = Import…
# Button: save a copy of the settings file.
settings-file-export = Export…
# Title of the file dialog Import opens.
settings-file-import-title = Import settings
# Title of the save dialog Export opens.
settings-file-export-title = Export settings
# $file is the picked file's name, $why the reason (technical, in English).
settings-file-import-failed = { $file } doesn’t read ({ $why }), so nothing was imported.
settings-file-export-failed = Can’t export the settings: { $why }
settings-file-no-folder = This computer has no folder for settings.
# Toast title and note under Settings ▸ General ▸ Settings file when browser storage is full or disabled.
settings-storage-unavailable = Settings won’t be kept
settings-storage-unavailable-about = Browser storage is full or turned off. Changes stay until you close this tab; export settings to keep a copy.
# $file is the settings file's name (settings.toml), $why where and why it doesn't read.
settings-file-broken = { $file } doesn’t read ({ $why }). Until it’s fixed, the defaults apply and changes aren’t saved.
# $version is the number the file states.
settings-file-version = { $file } says version { $version }; this version of the app reads version 1.
# $key is an entry's name in the file (reading.size); keep it as is. The next ones too.
settings-file-unknown = { $key } isn’t a setting; it’s left as it is.
settings-file-not-number = { $key } should be a whole number; it’s ignored.
settings-file-not-text = { $key } should be text in quotes; it’s ignored.
# Keep true and false as they are: they're what the file must say.
settings-file-not-switch = { $key } should be true or false; it’s ignored.
settings-file-not-list = { $key } should be a list of text in quotes; it’s ignored.
# $keys is what the file says for it (cmd+shift+k).
settings-file-not-shortcut = { $key }: “{ $keys }” isn’t a shortcut; it’s ignored.
settings-file-not-command = { $key } isn’t a command; it’s left as it is.

## The keymap: where a command's keys work (Settings ▸ Keyboard shortcuts groups them so), who keeps a system shortcut, and the commands that are keys only (in no menu).

# Settings ▸ Keyboard shortcuts: the headings commands are grouped under, by where their keys work.
scope-field = Text fields
scope-menu = Menus and popovers
scope-modal = Dialogs and Settings
scope-selection = Selection and sidebar
scope-tool = Tools
scope-document = Document
scope-global = General
# What has a system shortcut (macOS: Help's search; Spaces; Mission Control; keyboard access to the menu bar and Dock. Linux: typing a character by its code).
sys-help = Help
sys-spaces = Desktops
sys-mission-control = Mission Control
sys-keyboard-access = Keyboard navigation
sys-unicode-input = Unicode input
# Commands that are keys only: their names in Settings and the palette.
scroll-up = Scroll up
scroll-down = Scroll down
scroll-left = Scroll left
scroll-right = Scroll right
previous-screen = Previous screen
next-screen = Next screen
# Space: a screen down when let go; held, a drag moves the page.
next-screen-or-pan = Next screen, or pan while held
first-page = First page
last-page = Last page
page-above = Page above
page-below = Page below
page-left = Page to the left
page-right = Page to the right
open-the-page = Go to the page
select-page-before = Select the page before
select-page-after = Select the page after
add-page-before = Add the page before
add-page-after = Add the page after
select-all-pages = Select all pages
fold-or-parent = Fold, or go to the parent
unfold-or-child = Unfold, or go to the first child
fold-all-inside = Fold everything inside
unfold-all-inside = Unfold everything inside
# The outline with the keyboard on it: Shift+Up and Shift+Down pick the entry above or below as well.
add-entry-above = Add the entry above
add-entry-below = Add the entry below
delete-selected = Delete what’s selected
remove-last-mark = Remove the last mark
previous-choice = Previous choice
next-choice = Next choice
choose = Choose
first-match = Go to the first match
finish-editing = Finish editing
next-field = Next form field
previous-field = Previous form field
press-field = Press the field
previous-command = Previous command
next-command = Next command
run-command = Run the command
previous-settings-page = Previous Settings page
next-settings-page = Next Settings page
remove-tool = Remove the tool
move-tool-left = Move the tool left
move-tool-right = Move the tool right
stop-scanning = Stop scanning
# The About window's ⌘W; "About" is that window.
close-about = Close About
previous-page = Previous page
next-page = Next page
# The palette and Settings: the next pages scanned replace the selected pages (the pages' menus say how many).
rescan-selected-pages = Rescan selected pages

# Reading mode's image viewer: a figure opened from the column, the document's others a step away.
scope-image-viewer = Image viewer
reading-open-image = Open image
image-left = Image on the left
image-right = Image on the right
image-next = Next image
image-previous = Previous image
image-first = First image
image-last = Last image
image-fit = Fit image
image-save = Save image…
image-copy = Copy image
image-position = Image { $n } of { $count } · page { $page }
image-file-name = { $name } image { $n }
image-saved = Saved
image-copied = Copied
image-save-failed = Couldn’t save the image

# A page's 3D model: the pill on its box, the model open in its place or filling the window, its floating toolbar and popovers, and its keys.
# Settings ▸ Keyboard shortcuts: the group the 3D model's keys are listed under.
scope-scene3d = 3D model
# The small pill on a 3D model's box before it's opened (the letters on it, as short as can be).
scene3d-badge = 3D
# Tooltip and screen reader name of that pill: opens the model in its box, to turn it.
scene3d-open = Open 3D model
# A screen reader's name for the open model, and for its toolbar.
scene3d-model = 3D model
# Over the model's picture while the model is read, when that takes a moment.
scene3d-loading = Preparing 3D model…
# Over a model that couldn't be read (its picture stays); the engine's reason follows.
scene3d-error = Couldn’t open 3D model
# 3D toolbar: puts the camera back where the file has it.
scene3d-reset = Reset view
# 3D toolbar: the model's named views, its popover's name.
scene3d-views = Views
# Views popover: the view the file opens with.
scene3d-default-view = Default view
# Views popover: a view the file gives no name; $n is its number.
scene3d-view-n = View { $n }
# 3D toolbar: how the model is drawn, its popover's name.
scene3d-render-mode = Render mode
# Render modes (one at a time): lit surfaces.
scene3d-solid = Solid
# Render mode: lit surfaces with every edge drawn over them.
scene3d-solid-wireframe = Solid wireframe
# Render mode: see-through surfaces.
scene3d-transparent = Transparent
# Render mode: flat surfaces with outlines, as a drawing.
scene3d-illustration = Illustration
# Render mode: lit surfaces with outlines.
scene3d-shaded-illustration = Shaded illustration
# Render mode: edges only.
scene3d-wireframe = Wireframe
# Render mode: edges only, those behind surfaces hidden.
scene3d-hidden-wireframe = Hidden wireframe
# Render mode: the model's points only.
scene3d-vertices = Vertices
# Render mode: each part as the box around it.
scene3d-bounding-box = Bounding box
# 3D toolbar: the lights on the model, its popover's name.
scene3d-lighting = Lighting
# Lighting (one at a time): the lights CAD programs use (CAD stays as it is).
scene3d-light-cad = CAD
# Lighting: plain white lights.
scene3d-light-white = White
# Lighting: bright daylight.
scene3d-light-day = Day
# Lighting: warm and cool night lights.
scene3d-light-night = Night
# Lighting: one light from where the viewer is, as a lamp on the head.
scene3d-light-headlamp = Headlamp
# Lighting: the lights the model's file brings.
scene3d-light-artwork = From the file
# Lighting: red, green and blue lights.
scene3d-light-primary = Primary colours
# Lighting: lights from the six sides of a cube.
scene3d-light-cube = Cube
# Lighting: no lights, plain colours.
scene3d-light-none = None
# 3D toolbar: the model's parts, its popover's name.
scene3d-parts = Parts
# Parts popover: a part the file gives no name; $n is its number.
scene3d-part-n = Part { $n }
# Parts popover: a part's eye, which hides it; $name is the part's name from the file.
scene3d-hide-part = Hide { $name }
# Parts popover: a hidden part's eye, which shows it again.
scene3d-show-part = Show { $name }
# Parts popover: tooltip of a part's name, which shows that part and hides the others.
scene3d-isolate-part = Show only { $name }
# Parts popover: shows every part again.
scene3d-show-all = Show all
# 3D toolbar: a plane cutting through the model to see inside, its popover's name.
scene3d-section = Cross-section
# Cross-section popover, a choice beside X, Y and Z: no cut.
scene3d-section-off = Off
# Cross-section popover: the axis the plane cuts across (the letters as in maths).
scene3d-axis-x = X
scene3d-axis-y = Y
scene3d-axis-z = Z
# Cross-section popover: the slider that moves the plane through the model.
scene3d-section-position = Position
# The slider's value: how far through the model the plane is, $n a number from 0 to 100.
scene3d-percent = { $n }%
# 3D toolbar: the model fills the window.
scene3d-expand = Expand
# 3D toolbar while the model fills the window: back to its place on the page.
scene3d-restore = Show in page
# Keys only (Settings ▸ Keyboard shortcuts and the palette): turn the open model.
scene3d-orbit-left = Turn model left
scene3d-orbit-right = Turn model right
scene3d-orbit-up = Turn model up
scene3d-orbit-down = Turn model down
# Keys only: move the camera toward the model, and away from it.
scene3d-zoom-in = Move closer to model
scene3d-zoom-out = Move away from model
# Settings ▸ General, a switch: models a document marks to open with their page do so by themselves.
settings-3d-open = Open 3D models automatically
# Under that switch.
settings-3d-open-about = Models a document marks to open with their page open by themselves, a moment after it’s opened. Off, they wait for a click.
# Settings ▸ General, a switch (desktop): whether a launch brings back the documents left open last time.
settings-reopen = Reopen documents on launch
# Under that switch. Unsaved changes are offered back after a crash whatever it says.
settings-reopen-about = Bring back the documents left open last time. Off, only the files you open appear; unsaved changes are still offered back.
# Settings ▸ General, a switch: whether the files closed last are kept and listed.
settings-recent-files = Keep recent files
# Under that switch; turning it off clears the list.
settings-recent-files-about = Show the files you closed last when no document is open, and under Open recent. Off, none are kept and the list is cleared.
# Settings ▸ Keyboard shortcuts: between a command's two shortcuts (Ctrl+Shift+P or Ctrl+K).
shortcuts-or = or
# Windows: a shortcut refused because Ctrl+Alt is AltGr there.
shortcuts-altgr = Ctrl+Alt types characters on many keyboards (AltGr): use Ctrl+Shift, or Alt alone.
# macOS: a shortcut refused because Option alone types a character (the symbols are keys: Option, Command, Control).
shortcuts-option-types = ⌥ alone types a character: add ⌘ or ⌃.
# Tooltip of a shortcut Windows keeps (Alt+F4 for Exit).
shortcuts-set-by-windows = Set by Windows
# Return in Keyboard shortcuts' notice: the two commands trade shortcuts (its name in the list).
swap-shortcuts = Swap shortcuts
# The palette and Settings: opens the right-click menu of the selected text, under it (Shift+F10 or the Menu key on Windows and Linux).
selection-menu = Show the selection’s menu

# Outline panel: the heading over a generated outline under review.
suggested-outline = Suggested outline
# Under that heading: how many entries it has.
suggested-outline-entries = { $count ->
    [one] { $count } entry
   *[other] { $count } entries
}
# Under that heading, when some entries are unticked: how many are kept of how many.
suggested-outline-kept = { $kept } of { $count ->
    [one] { $count } entry
   *[other] { $count } entries
}
# The screen reader's name of the choice between Headings and Contents page.
outline-source = Made from
# Segmented choice: make the outline from the headings.
outline-source-headings = Headings
# Segmented choice: make the outline from the contents page's links.
outline-source-contents = Contents
# Caption under the suggested outline's header, only when the document already has an outline; $count is its entries. One short line.
outline-replaces = Replaces the current outline ({ $count })
# Button: keep the generated outline (its ticked entries).
use-outline = Use outline
# Instead of Use outline, when every entry is unticked.
outline-none-kept = No entries ticked.
# Button beside that: tick every entry again.
keep-all-entries = Tick all entries
# Note after using a generated outline in place of one (with Undo).
outline-replaced = Outline replaced.
# Note after using a generated outline where there was none (with Undo).
outline-added = Outline added.
# View menu, the toolbar's button and the sidebar on the right: the document's notes (sticky notes, and highlights with a comment).
notes = Notes
# View menu: picks the document's next note.
next-note = Next note
# View menu: picks the document's previous note.
previous-note = Previous note
# View menu, the ⋯ menu and the palette: notes' markers on the pages, on or off (checked in the ⋯ menu); highlights stay.
show-notes = Show notes
# The notes sidebar's search field, its placeholder and name.
search-notes = Search notes
# The notes sidebar of a document without notes; an Add note button follows.
notes-empty = Notes you add show here.
# The notes sidebar when its search matches none; $query is what was typed.
notes-no-match = No notes match “{ $query }”.
# Button under it: empties the search field.
clear-search = Clear search
# Under a note in the notes sidebar: how many replies (from other apps) it has.
note-replies = { $count ->
    [one] { $count } reply
   *[other] { $count } replies
}
# A note's marker on the page, as a screen reader names it; $text is its first words.
note-marker = Note: { $text }
# A highlight's comment marker, as a screen reader names it; $quote is the highlighted words, $text the comment's first words.
comment-marker = Comment on “{ $quote }”: { $text }
# Both apps: the tab beside Contents in the pages sheet listing the document's notes (sticky notes, and highlights with a comment), and its heading.
mobile-notes = Notes
# Both apps, the reader's menu (a switch): notes' markers on the pages, on or off; highlights stay.
mobile-show-notes = Show notes
# Both apps: the Notes tab's search field, its placeholder.
mobile-search-notes = Search notes
# Both apps: the Notes tab of a document without notes.
mobile-notes-empty = Notes you add show here.
# Both apps: the Notes tab when its search matches none; $query is what was typed.
mobile-notes-no-match = No notes match “{ $query }”.
# Both apps: under a note in the Notes tab and its bubble: how many replies (from other apps) it has.
mobile-note-replies = { $count ->
    [one] { $count } reply
   *[other] { $count } replies
}
# Both apps: a note's marker on the page, as VoiceOver and TalkBack name it; $text is its first words.
mobile-note-marker = Note: { $text }
# Both apps: a highlight's comment marker, as VoiceOver and TalkBack name it; $quote is the highlighted words, $text the comment's first words.
mobile-comment-marker = Comment on “{ $quote }”: { $text }

# Both apps, the reader's More menu: makes a smaller copy of the PDF (as the desktop's reduce-file-size).
mobile-reduce-file-size = Reduce file size…
# Both apps, the Reduce file size sheet's title.
mobile-reduce-title = Reduce file size
# Both apps, the Reduce file size sheet: a compression level (one word each, as the desktop's).
mobile-reduce-lossless = Lossless
# Both apps, the Reduce file size sheet: a compression level.
mobile-reduce-balanced = Balanced
# Both apps, the Reduce file size sheet: a compression level.
mobile-reduce-smallest = Smallest
# Both apps, the Reduce file size sheet: the levels' group, as VoiceOver and TalkBack name it.
mobile-reduce-compression = Compression
# Both apps, the Reduce file size sheet: what Lossless does.
mobile-reduce-lossless-about = Streams are packed and recompressed; the pages look exactly the same.
# Both apps, the Reduce file size sheet: what Balanced does.
mobile-reduce-balanced-about = Also: images finer than 150 dpi are scaled down and saved as JPEG, good for reading and printing.
# Both apps, the Reduce file size sheet: what Smallest does.
mobile-reduce-smallest-about = Also: images finer than 72 dpi are scaled down and saved as JPEG at lower quality, for the screen.
# Both apps, the Reduce file size sheet: while the smaller copy is made.
mobile-reduce-working = Working out the size…
# Both apps, the Reduce file size sheet: the copy couldn't be made; $error is the core's reason.
mobile-reduce-cant = Can’t compress: { $error }
# Both apps, the Reduce file size sheet: $size is the file's size (12.5 MB); nothing is offered to save.
mobile-reduce-no-smaller = { $size } now; compressing wouldn’t make it smaller.
# Both apps, the Reduce file size sheet: $before and $after are sizes, $percent a number: "12.5 MB → 3.1 MB, 75% smaller".
mobile-reduce-smaller = { $before } → { $after }, { $percent }% smaller
# Both apps, the Reduce file size sheet: the fourth choice beside the levels, a copy made to fit under a size (as the desktop's reduce-target).
mobile-reduce-target = Target size
# Both apps, the Reduce file size sheet: what Target size does.
mobile-reduce-target-about = The finest copy that fits under the size picked: images are scaled down and saved as JPEG only as far as it takes, never below 72 dpi.
# Both apps, the Reduce file size sheet: the sizes to fit under and the field for another, as VoiceOver and TalkBack name them.
mobile-reduce-target-sizes = Size to fit under
# Both apps, the Reduce file size sheet: the field for another size to fit under; a number alone is in MB.
mobile-reduce-target-other = Other size
# Both apps, the Reduce file size sheet: under that field while what's typed isn't a size; the units as mobile-reduce-size-mb and -kb show them.
mobile-reduce-target-invalid = Enter a size like 2 MB or 500 KB
# Both apps, the Reduce file size sheet: $before and $after are sizes, $percent a number, $target the size picked: "12.5 MB → 1.9 MB, 85% smaller, under 2 MB".
mobile-reduce-target-met = { $before } → { $after }, { $percent }% smaller, under { $target }
# Both apps, the Reduce file size sheet: the file already fits, so nothing is offered to save; $size is its size, $target the size picked.
mobile-reduce-target-already = { $size } now; already under { $target }.
# Both apps, the Reduce file size sheet: nothing readable fits; $after is the smallest readable copy's size, $target the size picked.
mobile-reduce-target-missed = Smallest readable copy is { $after }, still over { $target }
# Both apps, the Reduce file size sheet: said when the document is digitally signed.
mobile-reduce-signed = Reducing removes the digital signature; Save copy keeps the signed file.
# Both apps, the Reduce file size sheet: said when the document has unsaved edits.
mobile-reduce-unsaved-kept = Your unsaved changes are saved with it.
# Both apps, the Reduce file size sheet's button: saves the smaller copy where the person picks, beside the original to start with.
mobile-reduce-save-copy = Save copy…
# Both apps: the smaller copy's suggested name; $name is the document's name.
mobile-reduce-file-name = { $name } (reduced).pdf
# Both apps, the Reduce file size sheet: puts the smaller copy in the original file's place (asks first).
mobile-reduce-replace = Replace original…
# Both apps: asked before the smaller copy replaces the original; $name is the document's name.
mobile-reduce-replace-question = Replace “{ $name }” with the smaller copy?
# Both apps: the question's button that replaces the original; $name is the document's name.
mobile-reduce-replace-button = Replace “{ $name }”
# Both apps, the Reduce file size sheet: a size in binary megabytes (as the desktop's size-mb); $size is a number already formatted for the language.
mobile-reduce-size-mb = { $size } MB
# Both apps, the Reduce file size sheet: a size in binary kilobytes (as the desktop's size-kb).
mobile-reduce-size-kb = { $size } KB
## Video and sound on the pages: the play pill, the transport bar, the audio capsule, full screen, the question before a clip on the web opens, and what a clip that won’t play says.

# Settings ▸ Keyboard shortcuts: the group of keys that work while a video or sound on a page plays.
scope-media = Video and sound
# A video or sound on a page: its play button (its tooltip, and what the screen reader says).
media-play = Play
# A video or sound playing: its pause button.
media-pause = Pause
# The play button once a video or sound has played to its end.
media-play-again = Play again
# The play pill beside a video or sound on a page; $title is its name from the PDF (or the word for video or sound).
media-play-named = Play { $title }
# A video on a page that has no name of its own; also the kind on its card.
media-video = Video
# A sound on a page that has no name of its own; also the kind on its card.
media-sound = Sound
# What the screen reader calls a video on a page; $title is its name.
media-video-named = Video: { $title }
# What the screen reader calls a sound on a page; $title is its name.
media-sound-named = Sound: { $title }
# Turns a playing video’s or sound’s sound off.
media-mute = Mute
# Turns a playing video’s or sound’s sound back on.
media-unmute = Unmute
# The transport bar’s scrub (where the video or sound is), as the screen reader names it.
media-position = Playback position
# The transport bar’s time: where it is and how long it is ($time and $length like 0:12 and 1:45, left to right).
media-time = { $time } / { $length }
# What the screen reader says of the scrub: 0:12 of 1:45.
media-time-said = { $time } of { $length }
# Shows a playing video over the whole window.
media-enter-full-screen = Enter full screen
# Back from full screen to where the video was.
media-leave-full-screen = Leave full screen
# Moves a playing video off its page into a small panel over the pages; also the command.
media-open-floating = Open in a floating window
# Puts the video in the floating panel back on its page.
media-put-back = Put back on the page
# Stops a video or sound and closes its controls; the picture on the page comes back.
media-close-player = Close the player
# Under a video on a page that couldn’t be played.
media-cant-play = Couldn’t play this video
# Under a sound on a page that couldn’t be played.
media-cant-play-sound = Couldn’t play this sound
# Under media-cant-play and media-cant-play-sound: why.
media-cant-play-about = This system has no player for this kind of file.
# Under a video or sound this app doesn’t play (a kind it doesn’t know, a damaged clip).
media-unsupported = This kind of media isn’t supported
# Under a video made with Flash.
media-flash = This video uses Flash, which isn’t supported
# Under media-flash: what to do.
media-flash-about = Flash stopped playing in 2020. Ask for a version of this file without it.
# Under a video or sound that’s a separate file the document only names.
media-file-outside = This media is stored outside the document
# Under media-file-outside: why it isn’t played.
media-file-outside-about = The document only names its file, and this app doesn’t open files a document names.
# Under a video or sound whose web address this app refuses (a user name in it, or not a web link).
media-refused = This media links somewhere this app won’t open
# Saves a video or sound kept in the document as a file of its own.
media-save = Save media…
# An error pill: saving a video or sound as a file failed.
media-save-failed = Couldn’t save the media
# The suggested name of a saved video or sound that has none of its own (the extension is added): one lowercase word.
media-file-name = media
# A dialog asked before a video or sound the document links to on the web is opened in the browser.
media-ask-title = Open remote media?
# Under media-ask-title; $host is the web address’s host, in full (example.com).
media-ask-body = This document links to media at { $host }.
# Under media-ask-body when the address starts with http:// rather than https://.
media-ask-unencrypted = The link isn’t encrypted: others on the network could see or change what it opens.
# The dialog’s button that opens the link in the browser.
media-open-in-browser = Open in browser
# Command (Settings ▸ Keyboard shortcuts, the palette): plays or pauses the video or sound playing.
media-play-or-pause = Play or pause
# Command: 5 seconds back in the video or sound playing.
media-seek-back = Seek back 5 seconds
# Command: 5 seconds on in the video or sound playing.
media-seek-forward = Seek forward 5 seconds
# Command: turns the sound of the video or sound playing off, or back on.
media-mute-or-unmute = Mute or unmute
# Command: shows the video playing over the whole window, or back.
media-play-full-screen = Play full screen

# Both apps, a video or sound on a page: its play button, and TalkBack's and VoiceOver's name for the badge over it.
mobile-media-play = Play
# Both apps, a video or sound playing: its pause button.
mobile-media-pause = Pause
# Both apps — replay button on an ended embedded sound or video.
mobile-media-play-again = Play again
# Both apps, a video or sound playing: turns its sound off.
mobile-media-mute = Mute
# Both apps, a video or sound playing: turns its sound back on.
mobile-media-unmute = Unmute
# Both apps, a video playing: shows it on the whole screen.
mobile-media-fullscreen = Full screen
# Both apps, a video on the whole screen: back to the page.
mobile-media-exit-fullscreen = Exit full screen
# Both apps, a video or sound playing: stops it and closes its controls.
mobile-media-close = Close
# Both apps: a video on a page, as TalkBack and VoiceOver name it (before its title, if it has one).
mobile-media-video = Video
# Both apps: a sound on a page, as TalkBack and VoiceOver name it (before its title, if it has one).
mobile-media-audio = Audio
# Both apps: saves a video or sound kept in the document as a file of its own (the share sheet follows).
mobile-media-share = Save media…
# Both apps, the error pill: a video or sound on a page couldn't be played.
mobile-media-unsupported = Couldn’t play this media
# Both apps, the error pill, under mobile-media-unsupported: why.
mobile-media-unsupported-detail = This format isn’t supported on this device.
# Both apps, the error pill: the page's media is Flash.
mobile-media-flash = This media uses Flash, which isn’t supported
# Both apps: asked before a video or sound the document links to on the web is opened in the browser.
mobile-media-external-title = Open remote media?
# Both apps, under mobile-media-external-title; $host is the web address's host (example.com).
mobile-media-external-body = This document links to media at { $host }.
# Both apps, that question's button: opens the link in the browser.
mobile-media-external-open = Open in browser
# Both apps, the error pill: the page's video or sound is a file the document only names, not one it keeps.
mobile-media-external-file = This media is stored outside the document

## Both apps: document scripts (PDF JavaScript in forms).

# Both apps, Settings ▸ General, a switch: whether documents’ scripts (PDF JavaScript in forms) run.
mobile-scripts-setting = Run document scripts
# Both apps, under that switch.
mobile-scripts-setting-about = Forms can check what’s typed, work out totals and ask questions. Scripts run confined: they can’t reach your files, and a print or a link asks you first.
# Both apps, Settings ▸ Sounds, a switch shown while sounds are on: a beep when a document’s script asks for one (app.beep).
mobile-sounds-beep = Script beeps
# Both apps, under that switch.
mobile-sounds-beep-about = The system’s alert sound when a document’s script asks for a beep.
# Both apps, neutral notice under the top bar: the document has scripts and the setting is off.
mobile-scripts-off-notice = This document has scripts, and document scripts are off, so some of its fields may not respond.
# Both apps, neutral notice under the top bar: the document’s scripts were stopped (Stop scripts, or paused).
mobile-scripts-stopped-notice = This document’s scripts are stopped, so some of its fields may not respond.
# Both apps, neutral notice under the top bar: a script ran too long or used too much memory, so the document’s scripts ended.
mobile-scripts-failed-notice = This document’s scripts stopped: one ran too long or used too much memory.
# Both apps, the notices’ button: run this document’s scripts.
mobile-scripts-turn-on = Turn on
# Both apps, a script’s dialog (app.alert): its title, naming the document; never a title the script chose.
mobile-script-alert-title = Message from “{ $file }”
# Both apps, a script’s dialog (app.response): its title, naming the document; never a title the script chose.
mobile-script-response-title = “{ $file }” asks
# Both apps, a script’s dialog, under its title: whose dialog this is, and whose it is not; $app is the app’s name.
mobile-script-from-document = From this document — not { $app }
# Both apps, a script’s dialog (app.response), under a masked answer field: where the answer goes.
mobile-script-password-hint = Your answer goes to this document’s script, not { $app }.
# Both apps, a script’s dialog: the button that goes on (OK, or Yes).
mobile-script-continue = Continue
# Both apps, a script’s yes-or-no dialog: the button that doesn’t (No).
mobile-script-dont-continue = Don’t continue
# Both apps, a script’s dialog, at its foot: stop this document’s scripts until they’re turned on again.
mobile-scripts-stop = Stop scripts
# Both apps, a script’s question (app.response): the answer field’s label.
mobile-script-answer = Your answer
# Both apps, neutral pill that stays: a document’s scripts opened dialogs too fast, so they were paused.
mobile-scripts-paused = This document opened too many dialogs, so its scripts are paused.
# Both apps, that pill’s button: run them again.
mobile-scripts-resume = Resume
# Both apps, confirmation dialog’s title: a document’s script asked to open a link; $host is its address.
mobile-script-link-title = Open { $host }?
# Both apps, under that title; $link is the link as it will open.
mobile-script-link-about = This document’s scripts want to open { $link }.
# Both apps, under that title, when the address carries what's typed in the form; $fields names those fields, $host is where it would go.
mobile-script-link-leak-warning = This address includes text from your form ({ $fields }). Opening it will share that data with { $host }.
# Both apps, that dialog’s button: opens the link.
mobile-script-open-link = Open link
# Both apps, neutral pill: an action asked to open something that isn’t a web or email link.
mobile-script-link-refused = This document tried to open a link that isn’t a web or email address. It wasn’t opened.
# Both apps, confirmation dialog’s title: a document’s script asked to reset the form.
mobile-script-reset-title = Clear the form’s fields?
# Both apps, under that title.
mobile-script-reset-about = This document’s scripts asked to clear what’s filled in. You can undo it.
# Both apps, that dialog’s button.
mobile-script-reset = Clear fields
# Both apps, neutral pill: a script asked to send the form to a server; $host is where, $app the app’s name.
# Both apps, neutral pill: an action asked to open another file or app (a Launch action).
mobile-script-launch-refused = This document tried to open another file or app. It wasn’t opened.
# Both apps, neutral pill: a submit no click asked for; $host is where, shown as the resolver sees it.
mobile-action-submit-auto-refused = This document tried to send the form to { $host } automatically. Nothing was sent.
# Both apps, neutral pill: a submit to a plain http address; $host is where.
mobile-action-submit-http-refused = This document tried to send the form to { $host } without encryption. Nothing was sent.
# Both apps, neutral pill: a submit to a local or private address; $host is where.
mobile-action-submit-private-refused = This document tried to send the form to a local or private address ({ $host }). Nothing was sent.
# Both apps, neutral pill: a submit to anything that isn’t a valid http(s) address.
mobile-action-submit-scheme-refused = This document tried to send the form to an unsupported address. Nothing was sent.
# Both apps, confirmation dialog’s title: a person clicked to send the form; $host is where.
mobile-submit-title = Send form to { $host }?
# Both apps, under that title; $url is the whole destination, never shortened.
mobile-submit-about = This document wants to send form data to { $url }.
# Both apps, above the fields that will be sent; $format is the data format.
mobile-submit-fields-heading = Fields to send ({ $format })
# Both apps, under that heading when the form has no filled fields.
mobile-submit-fields-empty = No filled fields.
# Both apps, above what is sent when the whole document goes.
mobile-submit-whole-heading = What’s sent
# Both apps, under that heading: the whole document is sent as a PDF.
mobile-submit-whole-pdf = The whole document (PDF)
# Both apps, the form data format.
mobile-submit-format-html = HTML form
# Both apps, the form data format.
mobile-submit-format-fdf = FDF
# Both apps, the form data format.
mobile-submit-format-xfdf = XFDF
# Both apps, that dialog’s button.
mobile-submit-send = Send form
# Both apps, status pill while the request is in flight; $host is where.
mobile-submit-sending = Sending form to { $host }…
# Both apps, status pill: the server accepted the form; $status is the HTTP status.
mobile-submit-sent = Form sent to { $host } (HTTP { $status }).
# Both apps, status pill: the server answered with an error; $status is the HTTP status.
mobile-submit-http-error = Couldn’t send form to { $host }. The server returned HTTP { $status }.
# Both apps, status pill: no connection was made.
mobile-submit-network-error = Couldn’t send form to { $host }. Check your connection and try again.
# Both apps, status pill: the destination resolves to a local or private address.
mobile-submit-private-error = Didn’t send form to { $host }. It points to a local or private network address.
# Both apps, under a form field, in the danger colour: its scripts refused what was typed and said nothing about why; Cancel puts the field back as it was.
mobile-field-invalid = This field doesn’t take what was typed. Change it, or tap Cancel to put it back.
## Layers (optional content): the toolbar's Layers button and its panel.

# The toolbar button that shows or hides the Layers panel.
layers = Layers
# The button's tooltip (DESIGN.md: an icon-only button names its action).
layers-help = Show or hide document layers
# The panel's button that puts every layer back as the document has it.
layers-reset = Reset layers
# Under layers-reset.
layers-reset-help = Restore the document’s default layer visibility
# A layer's switch, and its accessible name when it's off.
layer-show = Show { $name }
# A layer's switch when it's on: what pressing it does.
layer-hide = Hide { $name }
# A locked layer's state, in place of its switch.
layer-locked = Locked by document
# A locked layer's tooltip, naming it.
layer-locked-help = { $name } is locked by the document and cannot be toggled
# The name of a layer the document doesn't name: $n is its place among the layers, from 1.
layer-unnamed = Layer { $n }
# A radio-button layer's tooltip: its group shows one at a time.
layer-radio-help = Only one layer in this group can be shown at a time
# A layer's disclosure arrow, opening its nested layers.
layer-expand = Expand { $name }
# A layer's disclosure arrow, closing its nested layers.
layer-collapse = Collapse { $name }
# The panel with nothing to show: a document without layers.
layers-empty = This document has no layers.

## Both apps: layers (optional content).

# Both apps, the layers panel's title and its button.
mobile-layers = Layers
# Both apps, the button that puts every layer back as the document has it.
mobile-layers-reset = Reset layers
# Both apps, a layer's switch, and its accessible name when it's off.
mobile-layer-show = Show { $name }
# Both apps, a layer's switch when it's on: what pressing it does.
mobile-layer-hide = Hide { $name }
# Both apps, a locked layer's state, in place of its switch.
mobile-layer-locked = Locked by document
# Both apps, the name of a layer the document doesn't name: $n is its place among the layers, from 1.
mobile-layer-unnamed = Layer { $n }
# Both apps, a radio-button layer's hint: its group shows one at a time.
mobile-layer-radio-group = Only one layer in this group can be shown at a time

## Presenting: full screen, one page at a time.

# View ▸ Present: shows the document full screen, one page at a time, with its transitions.
present = Present
# The presentation's HUD button that leaves it (full screen too).
exit-presentation = Exit presentation
# The HUD's button that goes to the page before.
previous-slide = Previous slide
# The HUD's button that goes to the next page.
next-slide = Next slide
# The HUD's button that stops the page's automatic advance (/Dur).
pause-auto-advance = Pause auto-advance
# The same button once automatic advance is paused.
resume-auto-advance = Resume auto-advance
# Settings' name for presentation's keys (Esc, the arrows, Space, P).
scope-presentation = Presentation
# A notice over a document that asks to open full screen (/PageMode /FullScreen), before it is presented.
fullscreen-notice = This document is set to open as a full-screen presentation.
# That notice's button: it starts the presentation (Close puts the notice away).
fullscreen-notice-action = Present

## Links to other documents (/GoToR).

# The question about a file outside this document’s folder; $name is the file’s name.
gotor-confirm-title = Open { $name }?
# Why the question is asked: the link climbs out of this document’s folder.
gotor-confirm-body-parent = { $name } is outside this document’s folder.
# Why the question is asked: the link names an absolute path.
gotor-confirm-body-absolute = { $name } is elsewhere on this computer.
# Why the question is asked: the link goes through a shortcut out of the folder.
gotor-confirm-body-symlink = { $name } links to a file outside this document’s folder.
# The question's button that opens the file.
gotor-confirm-open = Open file
# The file picker's title for a document link a platform without folders can only match by name.
gotor-sandboxed-title = Find { $name }
# Why the picker opens.
gotor-sandboxed-body = This document links to another PDF that isn’t open. Choose the file to open it.
# The name the file should have, under the picker's explanation.
gotor-sandboxed-body-hint = It’s named { $name }.
# The picker's button.
gotor-sandboxed-pick = Choose file…
# A pill: a document link names a file that isn’t there.
gotor-not-found = Couldn’t find { $name }.
# A pill: a document link’s name is refused (a web address, a device, a hidden name).
gotor-blocked = Couldn’t open { $name }.
# A pill: the file is there but isn’t a PDF, or can’t be read.
gotor-open-failed = Couldn’t open { $name }.

## Both apps: presenting.

# Both apps, the button that shows the document full screen, one page at a time.
mobile-present = Present
# Both apps, the button that leaves presentation.
mobile-exit-presentation = Exit presentation
# Both apps, the button that goes to the page before.
mobile-previous-slide = Previous slide
# Both apps, the button that goes to the next page.
mobile-next-slide = Next slide
# Both apps, the button that stops the page's automatic advance (/Dur).
mobile-pause-auto-advance = Pause auto-advance
# Both apps, the same button once automatic advance is paused.
mobile-resume-auto-advance = Resume auto-advance
# Both apps, a notice over the first presentation of a document.
mobile-fullscreen-notice = You’re presenting. Tap Done to leave.
# Both apps, the file picker's title for a document link matched by name; $name is its file name.
mobile-gotor-sandboxed-title = Find { $name }
# Both apps, why the picker opens.
mobile-gotor-sandboxed-body = This document links to another PDF that isn’t open. Choose the file to open it.
# Both apps, the picker's button.
mobile-gotor-sandboxed-pick = Choose file…
# Both apps, a pill: a document link's name is refused.
mobile-gotor-blocked = Couldn’t open { $name }.

# Settings ▸ General, section heading grouping document scripts, embedded audio/video, and 3D models.
settings-active-content = Active content
# Settings ▸ General ▸ Active content, a switch: whether embedded audio and video play.
settings-media = Audio and video
# Under that switch.
settings-media-about = Play audio and video embedded in a PDF.
# Settings ▸ General ▸ Active content, a switch: whether embedded interactive 3D models open.
settings-3d = 3D models
# Under that switch.
settings-3d-about = Open interactive 3D models embedded in a PDF.
# Both apps, Settings ▸ General, section heading grouping document scripts, embedded audio/video, and 3D models.
mobile-settings-active-content = Active content
# Both apps, Settings ▸ General ▸ Active content, a switch: whether embedded audio and video play.
mobile-settings-media = Audio and video
# Both apps, under that switch.
mobile-settings-media-about = Play audio and video embedded in a PDF.
# Both apps, Settings ▸ General ▸ Active content, a switch: whether embedded interactive 3D models open.
mobile-settings-3d = 3D models
# Both apps, under that switch.
mobile-settings-3d-about = Open interactive 3D models embedded in a PDF.

## Tablet tabs (Android and the iPad): the reader's tab strip, its menus and keys.
# Both apps, a tablet reader's tab strip: as Android's keyboard shortcuts list heads its group, and as a screen reader names it on the iPad.
mobile-tabs = Tabs
# Both apps, the + at the end of a tablet reader's tab strip: opens a document in a new tab (Ctrl+T, ⌘T in the iPad's View menu).
mobile-new-tab = New tab
# Both apps, a tablet reader's tab menu and the × on the active tab (Ctrl+W, ⌘W in the iPad's View menu).
mobile-close-tab = Close tab
# Both apps, a tablet reader's tab menu: closes every tab but this one, asking about each with unsaved changes.
mobile-close-other-tabs = Close other tabs
# Both apps, a tablet reader's tab menu, and its speaker: silences that tab's video or sound.
mobile-mute-tab = Mute tab
# Both apps, a tablet reader's tab menu, and its speaker: turns that tab's sound back on.
mobile-unmute-tab = Unmute tab
# Both apps, the button at the end of a tablet reader's tab strip when the tabs don't fit: lists every tab.
mobile-all-tabs = All tabs
# Both apps, touch and hold the + of a tablet reader's tab strip: the tabs closed lately.
mobile-recently-closed = Recently closed
# Both apps, Android's keyboard shortcuts list and the iPad's View menu: opens the tab closed last again (Ctrl+Shift+T, ⇧⌘T).
mobile-reopen-closed-tab = Reopen closed tab
# Both apps, Android's keyboard shortcuts list and the iPad's View menu (Ctrl+Tab, ⇧⌘] and ⌃Tab).
mobile-show-next-tab = Show next tab
# Both apps, Android's keyboard shortcuts list and the iPad's View menu (Ctrl+Shift+Tab, ⇧⌘[ and ⌃⇧Tab).
mobile-show-previous-tab = Show previous tab
# Both apps, Android's keyboard shortcuts list and the iPad's View menu: Ctrl+1 to Ctrl+8, ⌘1 to ⌘8; $n is the tab's place.
mobile-show-tab-n = Show tab { $n }
# Both apps, Android's keyboard shortcuts list and the iPad's View menu (Ctrl+9, ⌘9).
mobile-show-last-tab = Show last tab
# Both apps, a tablet reader's tab, to a screen reader: its place in the strip.
mobile-tab-of = Tab { $current } of { $count }
# Both apps, a tablet reader's tab, to a screen reader: its video or sound is playing.
mobile-tab-playing = Playing
# Both apps, a tablet reader's tab, to a screen reader: its sound is off.
mobile-tab-muted = Muted

## Google Drive, in the browser app: a PDF opened with Drive's "Open with" or made by its "New" menu, and saved back to Drive.
# The browser app, a dialog's title before Google's sign-in window: Google Drive's "Open with" asked the app to open one of the person's files.
drive-open-title = Open this PDF from Google Drive?
# Under drive-open-title. $app is the app's name; it can reach only the Drive files opened or created with it.
drive-open-about = Sign in with Google to open it. { $app } sees only the files you open or create with it.
# The browser app, a dialog's title before Google's sign-in window: a save to Google Drive needs a sign-in (a new file's first save, or the last sign-in ran out after its hour).
drive-save-title = Save “{ $name }” to Google Drive?
# Under drive-save-title: nothing is lost while it waits.
drive-save-about = Sign in with Google to save it. Your changes stay here until then.
# The dialog's button that opens Google's sign-in window: Google's own wording for it in this language.
drive-sign-in = Sign in with Google
# Toast while a file downloads from Google Drive.
drive-opening = Opening from Google Drive…
# Toast while a file uploads to Google Drive.
drive-saving = Saving “{ $name }” to Google Drive…
# Toast once a save reached Google Drive.
drive-saved = Saved to Google Drive
# Toast: the person may view this Google Drive file but not change it.
drive-read-only = “{ $name }” is view-only in Google Drive
# Under drive-read-only: the file can't be saved over; Save makes the person's own copy in Drive (drive-menu-save-as), Download a copy on the device.
drive-read-only-about = Save makes a copy of your own in Google Drive; Download keeps one on this device.
# Toast title: a file from Google Drive didn't open; Drive's reason follows under it.
drive-open-failed = Couldn’t open the file from Google Drive
# Toast title: a save didn't reach Google Drive (the changes stay unsaved); Drive's reason follows under it.
drive-save-failed = Couldn’t save “{ $name }” to Google Drive
# Under drive-open-failed: the Drive file isn't a PDF.
drive-not-pdf = “{ $name }” isn’t a PDF.
# Toast title: Google's sign-in or Google Drive couldn't be reached; the reason follows under it.
drive-unreachable = Couldn’t reach Google Drive
# Button on the toast after drive-open-failed or drive-save-failed.
drive-try-again = Try again
# The browser app's File menu on a Google Drive file's tab: Save, which saves back to the file in Google Drive (in place of save).
drive-menu-save = Save (Drive)
# The browser app's File menu on a Google Drive file's tab: saves the document as a new file in Google Drive, after asking its name.
drive-menu-save-as = Save as (Drive)…
# The browser app's File menu on a Google Drive file's tab, in place of save-as: saves a copy to this device (the browser's download or save dialog).
drive-menu-download = Download…
# Title of the dialog drive-menu-save-as opens.
drive-save-as-title = Save as a new file in Google Drive
# Under drive-save-as-title.
drive-save-as-about = The new PDF goes to your Google Drive, and this tab works on it from now on.
# The dialog's field: the new file's name.
drive-save-as-name = File name
# The browser app's All commands, once Google Drive is signed in to: forgets the sign-in this browser keeps.
drive-disconnect = Disconnect Google Drive
# Toast after drive-disconnect.
drive-disconnected = Disconnected from Google Drive

## The browser's touch-first reader (mobile browsers): Home and its sheets.

# Home with no documents yet: under its title, why files are safe.
web-files-stay-local = Your files stay on this device.
# Home's button that opens a PDF from Google Drive.
web-open-from-drive = Open from Google Drive
# The save sheet's button that saves a copy to Google Drive.
web-save-to-drive = Save to Google Drive
# The Privacy sheet's title, and its row in Settings.
web-privacy = Privacy
# The Privacy sheet's text.
web-privacy-about = PDFs you open and your reading position are kept only on this device, in browser storage, for quick reopening, until you remove them or the browser evicts them to make room. Clear them in Settings. Only files you choose to share or send to Google Drive leave your browser.
# The sheet listing the markup and edit tools.
web-markup-and-edit = Markup and edit
# The sheet for choosing where a copy is saved.
web-save-copy = Save a copy
# The sheet for reordering pages.
web-arrange-pages = Arrange pages
# More's row that opens the export and reduce sheet.
web-export-reduce = Export or reduce file size
# Under Contents when a document has no outline.
web-no-outline = This document has no outline.
# Reading mode's row that closes reading and returns to the page.
web-return-to-pdf = Return to PDF
# Settings' row that empties the recent files list.
web-clear-recents = Clear recent files
# Arrange pages' row that moves a page one place earlier.
web-move-earlier = Move earlier
# Arrange pages' row that moves a page one place later.
web-move-later = Move later
# Export sheet's row for a plain text file.
web-export-plain-text = Plain text
# Export sheet's row for a Markdown file.
web-export-markdown = Markdown
# Under the text recognition sheet's title.
web-ocr-about = Download recognition models if needed and recognise scanned pages on this device.
# Under the redaction confirmation's explanation.
web-redact-about-properties = Matching text in document properties, bookmarks and annotations is removed too.
# The Pages sheet's buttons that step back and forward through thumbnails.
web-previous = Previous
web-next = Next
# The list of recent files on Home, and a recent row’s action label; $name is the file name.
web-recent-files = Recent files
# Remove a recent file; $name is its file name.
web-remove-recent = Remove { $name } from recent files
# The release notes cover the whole product, including native apps.
web-release-scope = Highlights across all apps. Features vary by device.

## What's new: what changed in the version the person is running, after an update.

# All apps, the what's-new view or menu item's title.
whats-new = What’s new
# All apps, the heading over the changes in a version; $version is the version ("0.2.0").
whats-new-in = What’s new in v{ $version }
# All apps, the notice after updating to a new version; $version is the version now running.
now-using = You’re now using v{ $version }
# All apps, the button or menu item that opens what's new.
see-whats-new = See what’s new

## P0 engine tools: properties inspector, permissions, flatten, image export, split/merge, trim margins, snapshot

# File menu and Start screen: combine several PDF files into one document.
merge-pdfs = Merge PDFs…
# File menu: make a new PDF from image files.
create-pdf-from-images = Create PDF from images…
# Start screen drop zone hint: people can drop PDFs or image files; $keys is the shortcut (⌘O).
start-drop-hint-media = Drop PDFs or images here, or press { $keys }
# File -> Export submenu: save pages as PNG, JPEG or WebP images.
export-page-images = Images…
# Command palette and dialog title for export-page-images.
export-as-images = Export pages as images
# Page thumbnail context menu: export selected pages as images.
page-export-as-images = Export as images…
# File -> Export submenu: extract embedded images from the PDF.
export-embedded-images = Embedded images…
# Command palette and dialog title for export-embedded-images.
export-as-embedded-images = Export embedded images
# Edit menu: select every odd-numbered page in the Pages panel.
select-odd-pages = Select odd pages
# Edit menu: select every even-numbered page in the Pages panel.
select-even-pages = Select even pages
# Edit menu: reverse the order of selected pages or all pages.
reverse-pages = Reverse pages
# Page thumbnail context menu: reverse the selected pages.
page-reverse = Reverse
# Edit menu and Pages menu: split the PDF into separate files.
split-pdf = Split…
# Command palette: open the Split dialog.
split-pdf-long = Split PDF
# Edit menu and Document menu: permanently bake form fields and annotations into page content.
flatten-forms-and-markup = Flatten forms and markup…
# Edit menu and page context menu: drag a rectangle to copy or save a PNG of part of a page.
take-snapshot = Take snapshot
# Command palette: open Properties on Info with Remove all metadata checked.
remove-metadata-cmd = Remove all metadata…
# Command palette: open Encrypt in Restrictions only mode.
restrict-permissions-cmd = Restrict permissions…
# Crop bar button and Command palette: crop every page in scope to its drawn content.
crop-trim-margins = Trim margins
# Tooltip for crop-trim-margins.
crop-trim-margins-help = Crops each page to what it draws
# Command palette: open Properties on the Security tab.
show-security = Show security
# Command palette: open Properties on the Fonts tab.
show-fonts = Show fonts
# Command palette: open Properties on the Attachments tab.
show-attachments = Show attachments
# Command palette: open Properties on the Page boxes tab.
show-page-boxes = Show page boxes

# Properties inspector tabs.
props-tab-info = Info
props-tab-security = Security
props-tab-fonts = Fonts
props-tab-attachments = Attachments
props-tab-boxes = Page boxes
# Properties -> Info: checkbox to clear all Info fields and remove the XMP packet.
props-strip-metadata = Remove all metadata, XMP included
# Helper text under props-strip-metadata.
props-strip-metadata-note = Clears the fields above (type any you want to keep), and removes the application, producer, dates and the XMP packet.
# Properties -> Info: primary button label when props-strip-metadata is checked.
props-remove-metadata-btn = Remove metadata
# Properties -> Info facts labels.
meta-words = Words
meta-characters = Characters
meta-counting = Counting…
meta-tagged = Tagged
meta-language = Language
meta-pdfa = PDF/A
meta-fast-web-view = Fast web view
meta-yes = Yes
meta-no = No
# Hint pill after stripping metadata.
props-metadata-removed = Removed metadata

# Properties -> Security tab.
sec-not-protected = Not protected
sec-not-protected-about = Anyone can open, print, copy and change it.
sec-encryption = Encryption
sec-password-to-open = Password to open
sec-encrypted-metadata = Encrypted metadata
sec-what-people-can-do = What people can do
sec-honour-note = Apps choose whether to honour these restrictions.
sec-change-protection = Change protection…

# Properties -> Fonts tab.
fonts-summary = { $total ->
    [one] { $total } font
   *[other] { $total } fonts
}
fonts-summary-unembedded = { $total ->
    [one] { $total } font · { $unembedded } not embedded
   *[other] { $total } fonts · { $unembedded } not embedded
}
fonts-embedded-subset = Embedded subset
fonts-embedded = Embedded
fonts-not-embedded = Not embedded
fonts-pages = Pages { $pages }
fonts-page = Page { $page }
fonts-empty-title = No fonts
fonts-empty-about = Its pages have no text, or only images.

# Properties -> Attachments tab.
attach-empty-title = No attachments yet
attach-empty-about = Files attached here travel inside the PDF.
attach-add = Add attachment…
attach-save = Save attachment…
attach-remove = Remove attachment
attach-on-page = On page { $page }
attach-added-date = Added { $date }
attach-removed-hint = Removed “{ $name }”
attach-saved-hint = Saved “{ $name }”
attach-save-failed = Couldn’t save “{ $name }”
attach-add-failed = Couldn’t attach “{ $name }”

# Properties -> Page boxes tab.
boxes-page = Page
boxes-of = of { $total }
boxes-prev-page = Previous page
boxes-next-page = Next page
boxes-size = Size
boxes-orientation = Orientation
boxes-portrait = Portrait
boxes-landscape = Landscape
boxes-square = Square
boxes-rotation = Rotation
boxes-media = Media box
boxes-crop = Crop box
boxes-trim = Trim box
boxes-bleed = Bleed box
boxes-art = Art box
boxes-at = at { $x }, { $y }
boxes-same-as-crop = Same as crop box
boxes-same-as-media = Same as media box
boxes-sizes-heading = Sizes in this document
boxes-pages-range = Pages { $range } · { $desc }
boxes-page-single = Page { $page } · { $desc }

# Encrypt dialog: modes and granular permissions.
enc-protection = Protection
enc-mode-open = Password to open
enc-mode-restrict = Restrictions only
enc-restrict-about = Anyone can open it. Changing what it allows takes the permissions password.
enc-restrict-toggle = Restrict what people can do
enc-owner-password = Permissions password
enc-owner-verify = Verify permissions password
enc-allow-heading = Allow people to
enc-perm-print = Print
enc-perm-print-hq = Print in high quality
enc-perm-copy = Copy text and images
enc-perm-modify = Change content
enc-perm-annotate = Add comments
enc-perm-fill = Fill in forms
enc-perm-assemble = Insert, rotate and delete pages
enc-perm-accessibility = Read with screen readers
enc-encrypt-metadata = Encrypt metadata too
enc-restrict-button = Restrict permissions
enc-err-same-password = Use a different password from the one to open it.
enc-err-nothing-restricted = Nothing is restricted. Uncheck what people can’t do.

# Flatten forms and markup dialog.
flatten-title = Flatten forms and markup in “{ $name }”?
flatten-about = They become part of the page: no longer fillable or editable. Undo works until you save.
flatten-forms-check = { $count ->
    [one] Flatten form field ({ $count })
   *[other] Flatten form fields ({ $count })
}
flatten-markup-check = { $count ->
    [one] Flatten comment and markup ({ $count })
   *[other] Flatten comments and markup ({ $count })
}
flatten-scripts-warn = This form runs scripts (calculations, checks). Flattened fields stop running them.
flatten-signed-warn = Its digital signatures will no longer be valid.
flatten-btn-both = Flatten forms and markup
flatten-btn-forms = Flatten form fields
flatten-btn-markup = Flatten markup
flatten-choose-one = Choose what to flatten.
flatten-done-both = Flattened { $forms } fields and { $markup } comments
flatten-done-forms = { $count ->
    [one] Flattened { $count } form field
   *[other] Flattened { $count } form fields
}
flatten-done-markup = { $count ->
    [one] Flattened { $count } comment
   *[other] Flattened { $count } comments
}

# Export pages as images & embedded images dialogs.
img-export-format = Format
img-export-resolution = Resolution
img-export-quality = Quality
img-export-webp-note = WebP images are saved losslessly.
img-export-summary-each = { $count ->
    [one] { $count } image · { $w } × { $h } px
   *[other] { $count } images · { $w } × { $h } px each
}
img-export-summary-first = { $count } images · { $w } × { $h } px for page { $page }
img-export-size-warn = Page { $page } is { $w } × { $h } px; it may take a while.
img-export-btn-one = Export image…
img-export-btn-many = Export { $count } images…
img-export-folder-title = Choose a folder for the images
img-export-progress = Exporting page { $current } of { $total }…
img-export-replace-title = { $count ->
    [one] Replace { $count } image in “{ $folder }”?
   *[other] Replace { $count } images in “{ $folder }”?
}
img-export-replace-about = Existing files with the same names will be overwritten.
img-export-replace-btn = Replace images
img-export-done = { $count ->
    [one] Exported { $count } image
   *[other] Exported { $count } images
}
img-export-show-folder = Show in folder
img-export-failed = Couldn’t export the images
img-export-try-again = Try again

embed-format-original = Original
embed-skip-small = Skip images under 32 × 32 px
embed-counting = Counting images…
embed-summary = { $images ->
    [one] { $images } image on { $pages } pages
   *[other] { $images } images on { $pages } pages
}
embed-summary-one-page = { $images ->
    [one] { $images } image on 1 page
   *[other] { $images } images on 1 page
}
embed-empty = No images on these pages
embed-all-pages-btn = Export from all pages
embed-export-failed = Couldn’t export the embedded images

# Split PDF dialog.
split-title = Split “{ $name }”
split-mode = Split
split-mode-count = By page count
split-mode-at = At pages
split-mode-bookmarks = By bookmarks
split-pages-per-file = Pages per file
split-start-at = Start a new file at
split-start-at-placeholder = 5, 9, 14
split-err-count = Type a number from 1 to { $max }
split-err-pages = Type page numbers from 2 to { $max }
split-err-bookmarks = This document has no top-level bookmarks.
split-unsaved-note = Includes your unsaved changes.
split-btn = { $count ->
    [one] Split into { $count } file…
   *[other] Split into { $count } files…
}
split-folder-title = Choose a folder for the split PDFs
split-replace-title = { $count ->
    [one] Replace { $count } file in “{ $folder }”?
   *[other] Replace { $count } files in “{ $folder }”?
}
split-replace-btn = Replace files
split-done = { $count ->
    [one] Split into { $count } file
   *[other] Split into { $count } files
}
split-failed = Couldn’t split the document

# Merge PDFs dialog & Create PDF from images.
merge-title = Merge PDFs
merge-this-document = { $name } (this document)
merge-pages-count = { $count ->
    [one] { $count } page
   *[other] { $count } pages
}
merge-remove-file = Remove from list
merge-add-files = Add files…
merge-total = { $files } files · { $pages } pages
merge-btn = Merge { $count } files
merge-err-need-two = Add another file to merge.
merge-failed = Couldn’t merge the PDFs
merge-picker-title = Choose PDFs to merge
images-to-pdf-picker-title = Choose images for a new PDF
images-to-pdf-done = { $count ->
    [one] Made a PDF from { $count } image
   *[other] Made a PDF from { $count } images
}

# Trim margins (auto-crop).
trim-done = { $count ->
    [one] Trimmed { $count } page
   *[other] Trimmed { $count } pages
}
trim-done-skipped = { $count ->
    [one] Trimmed { $count } page · { $skipped } had nothing to trim
   *[other] Trimmed { $count } pages · { $skipped } had nothing to trim
}
trim-nothing = Nothing to trim on these pages

# Snapshot (region screenshot capture).
snapshot-prompt = Drag to capture an area
snapshot-save = Save…
snapshot-copy = Copy
snapshot-close = Close
snapshot-copied = Copied { $w } × { $h } px image
snapshot-saved = Saved snapshot
snapshot-copy-failed = Couldn’t copy the image
snapshot-save-failed = Couldn’t save the snapshot
snapshot-dpi-72 = 72 dpi
snapshot-dpi-144 = 144 dpi
snapshot-dpi-288 = 288 dpi
# Flatten dialog title when the document only has form fields (no comments or markup).
flatten-title-forms = Flatten form fields in “{ $name }”?
# Flatten dialog title when the document only has comments or markup (no form fields).
flatten-title-markup = Flatten markup in “{ $name }”?
# Export embedded images: when All pages is selected and the PDF contains zero embedded images.
embed-empty-all = This PDF has no embedded images.

## P1 vector/object-level PDF tools: impose, margins, size analyzer, watermarks, header/footer, colour spaces, greyscale, PDF/A, linearization

# File menu: export an archival PDF/A-2b copy.
save-as-pdfa = Save as PDF/A…
# Edit menu: arrange multiple pages per sheet or make a saddle-stitch booklet.
arrange-on-sheets = Arrange on sheets…
# Edit menu: inspect and remove watermarks or stamps.
remove-watermarks = Remove watermarks…
# Edit menu and Pages menu: add 6-slot running headers and footers.
header-footer = Add header and footer…
# Edit menu: convert pages to true vector and image greyscale.
convert-to-greyscale = Convert to greyscale…
# Command palette: open Arrange on sheets in Booklet mode.
make-booklet-cmd = Make a booklet…
# Command palette: open Page size in Margins mode.
add-margins-cmd = Add margins…
# Command palette: open Reduce file size showing the breakdown.
show-size-breakdown = Show file size breakdown
# Command palette: open Reduce file size with Fast web view checked.
save-fast-web-view-copy = Save a fast web view copy…
# Command palette: open Properties -> Pages scrolled to colour spaces.
show-colour-spaces = Show colour spaces
# Command palette: open Properties -> Pages scrolled to annotation counts.
show-annotation-counts = Show annotation counts

# Command palette search keywords (not shown as titles; comma-separated synonyms).
kw-arrange = n-up, 2-up, 4-up, pages per sheet, imposition, booklet, saddle stitch
kw-margins = expand page, bleed, page box
kw-greyscale = grayscale, black and white, monochrome
kw-fast-web = linearize, linearise, optimize for web
kw-pdfa = archive, archival, PDF/A-2b, long-term
kw-watermarks = delete watermark, stamp, background text
kw-header-footer = running head, footer, date, page number
kw-size = analyze, why so large, space used

# Arrange on sheets (N-up and booklet) dialog.
impose-title = Arrange on sheets
impose-mode = Layout
impose-mode-nup = Pages per sheet
impose-mode-booklet = Booklet
impose-per-sheet = Pages per sheet
impose-binding = Binding
impose-binding-left = Left edge
impose-binding-right = Right edge
impose-sheet = Sheet
impose-orientation = Orientation
impose-orient-portrait = Portrait
impose-orient-landscape = Landscape
impose-booklet-orient-note = Landscape sheets, two pages side by side.
impose-order = Order
impose-order-row-ltr = Across, then down
impose-order-col-ltr = Down, then across
impose-order-row-rtl = Right to left, then down
impose-booklet-padding = { $blanks ->
    [one] Sheets: { $sheets } · Pages: { $pages }. 1 blank page goes at the end.
   *[other] Sheets: { $sheets } · Pages: { $pages }. { $blanks } blank pages go at the end.
}
impose-gutter = Gutter
impose-margin = Margin
impose-auto-rotate = Turn pages to fit
impose-pages = Pages
impose-scope-all = All pages
impose-scope-selected = { $count ->
    [one] Selected page ({ $count })
   *[other] Selected pages ({ $count })
}
impose-scope-range = Pages…
impose-sheet-of = Sheet { $current } of { $total }
impose-prev-sheet = Previous sheet
impose-next-sheet = Next sheet
impose-foot-nup = { $sheets ->
    [one] { $pages } pages on 1 sheet ({ $paper }, { $orient }). Undo puts them back.
   *[other] { $pages } pages on { $sheets } sheets ({ $paper }, { $orient }). Undo puts them back.
}
impose-foot-booklet = { $sheets ->
    [one] { $pages } pages on 1 sheet, printed on both sides. Flip on the short edge.
   *[other] { $pages } pages on { $sheets } sheets, printed on both sides. Flip on the short edge.
}
impose-btn-nup = Arrange pages
impose-btn-booklet = Make booklet
impose-err-number = Type a number, 0 or more.
impose-err-tight = Margins leave no room for the pages. Make them smaller.
impose-done-nup = Arranged { $pages } pages on { $sheets } sheets
impose-done-booklet = Made a booklet on { $sheets } sheets
impose-failed = Couldn’t arrange the pages

# Page size dialog: Add margins mode.
size-mode-paper = Paper size
size-mode-margins = Margins
margin-top = Top
margin-bottom = Bottom
margin-left = Left
margin-right = Right
margin-link = Same on all sides
margin-content = Content
margin-keep = Keep in place
margin-centre = Centre on page
margin-foot-same = { $count ->
    [one] 1 page goes from { $from } to { $to }.
   *[other] { $count } pages go from { $from } to { $to }.
}
margin-foot-mixed = Adds margins to { $count } pages.
margin-btn = Add margins
margin-err-number = Type a number for each side, 0 or more.
margin-err-too-large = Pages can’t be larger than 5,080 × 5,080 mm.
margin-err-zero = Type a margin for at least one side.
margin-done = { $count ->
    [one] Added margins to { $count } page
   *[other] Added margins to { $count } pages
}

# Reduce file size: Size breakdown & Fast web view.
size-heading = What’s in this file
size-readout = { $category }: { $size }, { $share }% of the file
size-bar-now = Now
size-bar-copy = Copy
size-col-category = Category
size-col-size = Size
size-col-share = Share
size-col-copy = Copy
size-cat-images = Images
size-cat-fonts = Fonts
size-cat-content = Content streams
size-cat-metadata = Metadata & XMP
size-cat-attachments = Attachments
size-cat-annots = Annotations & forms
size-cat-structure = Structure
size-none = None
size-bytes-tip = { $bytes } bytes
size-superseded = Includes { $size } from { $updates } earlier saves, which every level removes.
size-reading = Reading the file…
size-failed = Couldn’t read what’s in this file.
reduce-linearize = Fast web view
reduce-linearize-help = The first page shows before the rest of the file arrives.

# Remove watermarks dialog.
wm-title = Remove watermarks
wm-select-all = Select all
wm-selected-count = { $selected } of { $total }
wm-kind-annotation = Watermark annotation
wm-kind-marked = Marked watermark
wm-kind-layer = Watermark layer
wm-kind-stamp = Stamp annotation
wm-kind-artwork = Repeated artwork
wm-places = { $count ->
    [one] { $count } place
   *[other] { $count } places
}
wm-scanning = Looking for watermarks · page { $current } of { $total }
wm-empty-title = No watermarks found
wm-empty-about = Looked on all { $pages } pages for watermark and stamp annotations, marked watermarks, watermark layers and repeated faint artwork.
wm-empty-add = Add watermark…
wm-scan-failed = Couldn’t look for watermarks
wm-foot = { $count ->
    [one] Removes { $count } watermark from { $pages } pages. Undo puts it back.
   *[other] Removes { $count } watermarks from { $pages } pages. Undo puts them back.
}
wm-foot-none = Check the watermarks to remove.
wm-btn = { $count ->
    [one] Remove { $count } watermark
   *[other] Remove { $count } watermarks
}
wm-done = { $count ->
    [one] Removed { $count } watermark
   *[other] Removed { $count } watermarks
}
wm-failed = Couldn’t remove the watermarks

# Add header and footer (6-slot mode in Stamps dialog).
hf-title = Add header and footer
hf-about = Words at the top and bottom of each page.
hf-position = Position
hf-words-at = Words at { $slot }
hf-chip-date = Date
hf-chip-page = Page
hf-chip-pages = Pages
hf-chip-title = Title
hf-chip-filename = File name
hf-chip-tip = Inserts { $token }: { $example }
hf-font = Font
hf-font-sans = Sans
hf-font-serif = Serif
hf-font-mono = Mono
hf-font-other = Other font…
hf-size = Size
hf-date-style = Date style
hf-from-edge = From edge
hf-skip-first = Leave out the first page
hf-err-unknown-macro = “{ $token }” can’t be filled in. Use one of the buttons below.
hf-err-empty = Type words in at least one place.
hf-foot = { $count ->
    [one] On { $count } page.
   *[other] On { $count } pages.
}
hf-btn = Add header and footer
hf-done = { $count ->
    [one] Added header and footer to { $count } page
   *[other] Added header and footer to { $count } pages
}

# Properties -> Pages tab: Colour spaces & Annotation counts.
props-tab-pages = Pages
props-colour-label = Colour
props-annots-label = Annotations
props-colour-heading = Colour in this document
props-colour-convert = Convert to greyscale…
props-colour-col-space = Colour space
props-colour-col-pages = Pages
props-colour-col-used = Used for
props-colour-output-intent = Output intent
props-colour-none = None
props-colour-images = { $count ->
    [one] Images ({ $count })
   *[other] Images ({ $count })
}
props-colour-text-drawings = text, drawings
props-annots-heading = Annotations in this document
props-annots-col-type = Type
props-annots-col-count = Count
props-annots-empty = No annotations

# Save as PDF/A dialog.
pdfa-title = Save as PDF/A
pdfa-about = An archival copy of “{ $name }”.
pdfa-standard = Standard
pdfa-standard-value = PDF/A-2b
pdfa-fonts-ok = { $count ->
    [one] { $count } font is embedded
   *[other] All { $count } fonts are embedded
}
pdfa-fonts-none = No fonts to embed
pdfa-fonts-missing = { $count ->
    [one] “{ $font }” isn’t embedded or on this computer. Install it, then check again.
   *[other] { $count } fonts aren’t embedded or on this computer ({ $font }). Install them, then check again.
}
pdfa-check-again = Check again
pdfa-colour = Adds an sRGB output intent
pdfa-colour-kept = Keeps existing output intent
pdfa-transparency = Transparency is kept (allowed in PDF/A-2)
pdfa-scripts-remove = { $count ->
    [one] 1 script gets removed
   *[other] { $count } scripts get removed
}
pdfa-scripts-none = No scripts
pdfa-attachments-remove = { $count ->
    [one] 1 non-PDF/A attachment gets removed
   *[other] { $count } non-PDF/A attachments get removed
}
pdfa-attachments-none = No attachments to remove
pdfa-password = The copy has no password
pdfa-metadata = XMP gets written
pdfa-signed-warn = Digital signatures won’t remain valid in the archival copy.
pdfa-btn = Save PDF/A copy…
pdfa-saved = Saved “{ $name }”
pdfa-failed = Couldn’t save the PDF/A copy

# Convert to greyscale dialog.
grey-title = Convert to greyscale
grey-include-markup = Markup and form fields too
grey-summary = { $pages ->
    [one] 1 page · Images: { $images } · Colour spaces: { $spaces }. Text stays selectable text.
   *[other] { $pages } pages · Images: { $images } · Colour spaces: { $spaces }. Text stays selectable text.
}
grey-btn = Convert to greyscale
grey-done = { $count ->
    [one] Converted { $count } page to greyscale
   *[other] Converted { $count } pages to greyscale
}
grey-failed = Couldn’t convert to greyscale
# Convert to greyscale: shown when selected pages already contain no colour.
grey-already = These pages are already greyscale.
## Standards and accessibility inspector & guided repair (#417)

# File menu: open the standards and accessibility inspector dialog.
check-accessibility = Check standards and accessibility…
# Command palette: open the standards dialog directly on the Repair pane.
repair-accessibility = Repair accessibility…
# Command palette keywords for check-accessibility.
check-accessibility-words = accessibility, a11y, pdf/ua, pdf/a, wcag, tagged, tags, structure, standards, conformance, verapdf, screen reader, inspector
# Command palette keywords for repair-accessibility.
repair-accessibility-words = alt text, alternate text, fix tags, tag pdf, language, title, decorative, artifact, wcag, pdf/ua, accessibility
# Dialog title for check-accessibility.
a11y-title = Check standards and accessibility
# Segmented pane labels inside the dialog.
a11y-pane-findings = Findings
a11y-pane-repair = Repair
# Section headers inside Findings.
a11y-sec-claims = Claims
a11y-sec-doc = Document and metadata
a11y-sec-fonts = Fonts and text
a11y-sec-structure = Structure
a11y-sec-person = Needs review
# Section summary: how many checks failed in this section.
a11y-sec-fails = { $fail } of { $total } fail
a11y-sec-all-pass = All { $total } pass
# Head strip states.
a11y-checking-pages = Checking { $pages } pages…
a11y-head-fails = { $fail ->
    [one] 1 check fails · { $review } need review
   *[other] { $fail } checks fail · { $review } need review
}
a11y-head-claim-fails = { $fail ->
    [one] Claims { $claim }, but 1 check fails
   *[other] Claims { $claim }, but { $fail } checks fail
}
a11y-head-all-pass = Passes all { $pass } checks · { $review } need review
a11y-head-repaired = Fixed { $fixed } of { $before } failing checks. { $remaining } still fail.
a11y-head-repaired-all = Fixed all { $fixed } failing checks.
a11y-head-undone = Undid the repair.
# Claims section text.
a11y-claims-note = What the file says it meets. A claim isn’t proof: the checks below test what can be tested here.
a11y-not-claimed = Not claimed
a11y-claimed = { $standard } claimed
a11y-checking = Checking…
a11y-fixed-now = Fixed now
a11y-needs-person = Review
a11y-go-to-page = Go to page { $page }
a11y-show-all = Show all { $count }
a11y-back-to-check = Back to check
a11y-jump-pill = Page { $page }, { $item }
# Repair pane head strip & automatic fixes.
a11y-repair-head = { $auto ->
    [one] Fixes 1 failing check. { $guided } need your input.
   *[other] Fixes { $auto } failing checks. { $guided } need your input.
}
a11y-repair-signed-warn = Repairing changes the signed document: its signatures will show it was modified.
a11y-auto = Fix structure and metadata
a11y-auto-note = Doesn’t change how pages look, and never writes alternate text.
a11y-what-changes = What changes ({ $count })
a11y-chg-mark-tagged = Mark the document as tagged
a11y-chg-display-title = Show the title instead of the file name
a11y-chg-tabs = { $count ->
    [one] Set tab order to follow the structure on 1 page
   *[other] Set tab order to follow the structure on { $count } pages
}
a11y-chg-xmp = Copy title and language into the XMP metadata
a11y-chg-build-tree = Build the structure tree from the page layout
a11y-chg-repair-tree = Repair the structure parent tree
a11y-chg-tag-text = { $count ->
    [one] Tag 1 untagged text run in reading order
   *[other] Tag { $count } untagged text runs in reading order
}
a11y-chg-artifacts = { $count ->
    [one] Mark 1 untagged graphic as decoration
   *[other] Mark { $count } untagged graphics as decoration
}
a11y-chg-link-annots = Link { $links } links and { $forms } form fields into the structure
a11y-chg-headings = { $count ->
    [one] Renumber 1 skipped heading level
   *[other] Renumber { $count } skipped heading levels
}
# Guided fixes: title, language, figures.
a11y-guided-title = Document title
a11y-use-heading = Use “{ $text }”
a11y-title-empty-err = Type a title, or leave the field blank.
a11y-guided-lang = Document language
a11y-lang-placeholder = e.g. en-US
a11y-lang-invalid = “{ $tag }” isn’t a language tag. Tags use hyphens, like en-US.
a11y-lang-unknown = Not a common language tag. It’ll be written as typed.
a11y-figures-heading = Figures without alternate text ({ $count })
a11y-figure-label = Page { $page } · figure { $index }
a11y-figure-placeholder = Describe what this figure shows
a11y-decorative = Decorative
a11y-decorative-note = Screen readers will skip it.
a11y-alt-weak = Say what the figure shows, not that it’s an image.
# Repair pane actions & empty/error states.
a11y-apply = { $count ->
    [one] Apply 1 fix
   *[other] Apply { $count } fixes
}
a11y-apply-step = Check a fix or describe a figure to apply.
a11y-repaired = { $count ->
    [one] Repaired accessibility: 1 check fixed
   *[other] Repaired accessibility: { $count } checks fixed
}
a11y-repair-failed = Couldn’t repair accessibility
a11y-nothing-title = Nothing to repair
a11y-nothing-about = Every check that can be fixed here passes.
a11y-show-findings = Show findings
a11y-perms-blocked = This file’s permissions don’t allow changes.
a11y-check-failed-title = Couldn’t check this file
a11y-check-failed-about = Its structure couldn’t be read.
a11y-check-again = Check again
# Properties -> Info: Standards summary row.
props-standards = Standards
props-standards-check = Check…
props-standards-summary-fails = { $fail ->
    [one] { $claim } · { $tagged } · 1 check fails
   *[other] { $claim } · { $tagged } · { $fail } checks fail
}
props-standards-summary-pass = { $claim } · { $tagged } · passes { $pass } checks
props-standards-none-claimed = None claimed
props-standards-tagged = tagged
props-standards-not-tagged = not tagged
# Repair pane: placeholder hint inside the Document title input.
a11y-title-placeholder = Add a document title

# All apps, tab layout and groups.
switch-vertical-tabs = Switch to vertical tabs
# All apps, tab layout and groups.
switch-horizontal-tabs = Switch to horizontal tabs
# All apps, tab layout and groups.
collapse-tab-rail = Collapse vertical tab bar
# All apps, tab layout and groups.
expand-tab-rail = Expand vertical tab bar
# All apps, tab layout and groups.
tabs-on-top = Tabs on top
# All apps, tab layout and groups.
tabs-on-side = Tabs on the side
# All apps, tab layout and groups.
tab-position = Tab position
# All apps, tab layout and groups.
new-tab-group = New tab group
# All apps, tab layout and groups.
add-new-tab-group = Add to new tab group
# All apps, tab layout and groups.
add-to-group = Add to group
# All apps, tab layout and groups.
remove-from-group = Remove from group
# All apps, tab layout and groups.
collapse-tab-group = Collapse group
# All apps, tab layout and groups.
expand-tab-group = Expand group
# All apps, tab layout and groups.
rename-tab-group = Rename group…
# All apps, tab layout and groups.
change-group-color = Change color
# All apps, tab layout and groups.
ungroup-tabs = Ungroup
# All apps, tab layout and groups.
close-tab-group = Close group
# All apps, tab layout and groups.
open-in-group = Open in group
# Desktop: the + on a tab group's chip, a new tab (the start screen) in that group.
new-tab-in-group = New tab in group
# All apps, tab layout and groups.
tab-group-name = Group name
# All apps, tab layout and groups.
resize-tab-rail = Resize vertical tab bar
# All apps, tab group colour.
group-teal = Teal
# All apps, tab group colour.
group-blue = Blue
# All apps, tab group colour.
group-purple = Purple
# All apps, tab group colour.
group-pink = Pink
# All apps, tab group colour.
group-red = Red
# All apps, tab group colour.
group-orange = Orange
# All apps, tab group colour.
group-yellow = Yellow
# All apps, tab group colour.
group-green = Green
plugins-title = Plugins
plugins-about = Plugins run locally. Enabling a plugin grants the permissions listed below.
plugins-import = Import plugin…
plugins-invalid = Couldn’t import this plugin. Check its format, size and identifier.
plugins-fault = This plugin stopped. Review its permissions before trying again.
plugins-disabled = Off
plugins-enabled = On
plugins-running = Running
plugins-reload = Reload plugin
plugins-remove = Remove plugin
plugins-run = Run command
plugins-read = Read document details and selection
plugins-edit = Propose edits for you to confirm
plugins-ui = Show controls
plugins-shader = Render an ink surface
plugins-gpu = Use offscreen graphics
plugins-storage = Keep local settings
plugins-preview = Draw a preview
plugins-busy = The preview is still rendering. Try again in a moment.
plugins-style = Signature style
plugins-standard = Standard
plugins-output = Generate text for you to copy or save
plugins-save-text = Save text…
plugins-save-failed = Couldn’t save this text. Choose a different file and try again.
plugins-import-hint = Choose a single TOML package, or select plugin.toml, main.js and an optional shade.wgsl together.
plugins-result = Plugin result
plugins-truncated = Only the first part of the selection is included.
plugins-apply = Apply changes
plugins-ocr = Recognize text
plugins-image = Save image…
plugins-go = Go to page
plugins-cancel = Cancel
plugins-stale = The page changed. Run the plugin again.
plugins-failed = Couldn’t apply the changes. Check the page and try again.
plugins-replay = Replay
plugins-hand = Handwriting
plugins-material = Ink
plugins-color = Color
plugins-annotations-read = Read annotations
plugins-outline-read = Read the outline
plugins-page-text = Read page text
plugins-links-resolve = Resolve links
plugins-page-preview = Read a page preview
plugins-export-text = Generate text for you to copy or save
plugins-export-image = Export an image
plugins-metadata-propose = Propose metadata changes for you to confirm
plugins-ocr-request = Request text recognition
plugins-page-shader = Shade a page
plugins-pdf-query = Query PDF page details
plugins-page-overlay = Draw overlays on the page
plugins-vector-recipe = Propose vector graphics for you to confirm
plugins-table-compute = Compute tables from page content
plugins-image-failed = Couldn’t save the image. Choose another file and try again.
plugins-ocr-failed = Couldn’t recognize text on this page. Try again.
# Type's ink material (a row of choices): ordinary vector ink, or a live effect painted as fountain pen, ballpoint, watercolour or liquid blood.
sign-material = Material
sign-plain = Plain
sign-blood = Liquid blood
sign-watercolor = Watercolor
sign-fountain = Fountain pen
sign-ballpoint = Ballpoint
# Type's handwriting style (a row of choices): slashing calligraphy, connected cursive, drafting print, relaxed, or vintage script.
sign-handwriting = Handwriting
sign-slash = Slash
sign-cursive = Executive
sign-print = Italic
sign-loose = Loose
sign-vintage = Vintage
# Button beside the pad: plays the typed signature's ink animation again.
sign-replay = Replay
# Under the pad when the live ink effect couldn't be made; Standard is the built-in signature style.
sign-ink-error = Couldn’t create the ink effect. Choose Standard instead.

## Sign a separate copy with a certificate.
cert-command = Sign with a certificate…
cert-title = Sign with a certificate
cert-about = Sign a copy of “{ $name }”. The original stays unchanged.
cert-source = Certificate source
cert-file = PKCS#12 file
cert-card = Card or token
cert-private = Unlock private certificates
cert-token-hint = Choose a token to unlock its certificates. You may need to enter your PIN again when you sign.
cert-pin-needed = Enter the token PIN.
cert-bad-url = Enter an HTTP or HTTPS URL without a username or password.
cert-open-failed = Couldn’t open a signing certificate. Check the file and password.
cert-module = Choose a trusted PKCS#11 library from your card or token provider. It will run on this computer.
cert-pick = Certificate
cert-issuer = Issued by { $issuer } · Expires { $date }
cert-pin = Token PIN
cert-field = Signature field
cert-new = Create a new field
cert-root = Choose a trusted timestamp root…
cert-save = Sign and save…
cert-filename = { $name } signed.pdf
cert-failure = Couldn’t sign the copy. { $error }
cert-reason = Reason (optional)
cert-location = Location (optional)
cert-details = Show signer details on the page
cert-artwork = Signature artwork
cert-no-art = None
cert-add-time = Add trusted timestamp
cert-server = Timestamp server
cert-custom = Custom server…
cert-url = Timestamp server URL
cert-no-eligible = No eligible signing certificates found. Choose a valid certificate that allows document signing.
cert-store-empty = No signing certificates found
cert-keychain-hint = Create or import a signing certificate in Keychain Access, then check again.
cert-windows-hint = Import a signing certificate with its private key into your Personal store, then check again.
cert-open-keychain = Open Keychain Access
cert-open-windows = Open Certificate Manager
cert-check-again = Check again
cert-store-failed = Couldn’t open the certificate manager. Try opening it manually.
cert-changed = The document changed. Reopen the signing dialog to review it.
# A refusal: signing appends to the file, and an encrypted one would be written decrypted.
cert-encrypted = A password-protected PDF can’t be signed. Remove its password, then sign a copy.
cert-about-field = Sign “{ $field }” in a copy of “{ $name }”.
cert-time-privacy = The server receives a hash of the signature and, for an archive timestamp, a hash of the document. The PDF stays on this device.

## Inspect existing digital signatures.
signatures-title = Signatures
signature-details = Signature details
signature-view-cert = View certificate
signature-view-version = View signed version
signature-version = Signed version
signature-checking = Checking signatures…
signature-empty = This document has no signatures.
signature-read-failed = Couldn’t check the signatures. Reopen the saved PDF and try again.
signature-changed = The document has unsaved changes. Reopen a saved copy to check its signatures.
signature-preview-failed = Couldn’t display the signed version.
signature-intact = Signed content is intact
signature-tampered = Signed content has changed
signature-invalid = Signature verification failed
signature-unsupported = Unsupported signature
signature-later = Later revisions exist
signature-latest = No later revisions
signature-coverage-unknown = Revision coverage unknown
signature-signer = Signer
signature-pdf-time = Time claimed in PDF
signature-cms-time = Time claimed by signer
signature-time = Signing time
signature-timestamp = Timestamp
signature-provider = Timestamp provider
signature-verified-time = Verified time
signature-absent = No timestamp
signature-verified = Verified
signature-failed = Failed
signature-unknown = Unknown
signature-unchecked = Not checked
signature-not-supported = Unsupported
signature-valid-at-timestamp = Valid at timestamp
signature-valid-at-signing = Valid at claimed time
signature-valid-now = Valid now
signature-permitted = Can sign documents
signature-trust = Signer trust
signature-trusted = Trusted
signature-untrusted = Untrusted
signature-root = Choose trusted root…
signature-root-hint = Choose a PEM root you trust for this check only. System trust settings won’t change.
signature-root-failed = Couldn’t read the root certificate. Choose a PEM certificate.
signature-revocation = Revocation
signature-issuer = Issuer
signature-serial = Serial number
signature-start = Valid from
signature-end = Expires
signature-fingerprint = SHA-256 fingerprint
signature-embedded = Embedded certificates
signature-yes = Yes
signature-no = No
signature-reason = Reason
signature-location = Location
signature-contact = Contact

sig-panel-view = View signatures
sig-panel-compare = Compare versions
sig-panel-current = Current version
sig-panel-missing = No page in this version
sig-panel-bytes = Byte ranges
sig-panel-changes = Allowed changes
sig-panel-none = None
sig-panel-forms = Fill forms and sign
sig-panel-notes = Fill forms, sign and annotate
sig-panel-system = Verified with a system root.
sig-panel-explicit = Verified with the selected root.
sig-panel-usage = The certificate does not allow document signing.
sig-panel-expired = A certificate in the chain has expired.
sig-panel-future = A certificate in the chain is not yet valid.
sig-panel-self = The certificate is self-signed.
sig-panel-roots = No system roots are available.
sig-panel-invalid = The certificate chain could not be verified.
sig-panel-root = The root certificate is not trusted.
sig-panel-intermediate = An intermediate certificate is missing.
sig-panel-issuer = The issuer is unknown.

web-sign-verify = Verify signatures
web-sign-save = Sign and download…
web-sign-key = Choose private key…
web-sign-pem = If the PEM file has no private key, choose a separate key file.
web-sign-invisible = Sign without a visible mark
web-sign-local = Signing happens in this browser. Your PDF and private key stay on this device.

cert-sign-new-local = Local
cert-sign-new-signer = Local signer
cert-sign-new-local-hint = Create a self-signed test certificate for this copy only. Other people won’t automatically trust it.
cert-sign-new-local-cert = Local self-signed certificate
cert-sign-new-generate = Create certificate
cert-sign-new-formats = Choose a PKCS#12, PEM or DER file. You can select a separate private key for PEM or DER.
cert-sign-new-key = Choose a separate private key…
cert-sign-new-kind = Signature type
cert-sign-new-approve = Approve the document
cert-sign-new-lock = Certify: no changes (P1)
cert-sign-new-forms = Certify: allow forms and signatures (P2)
cert-sign-new-notes = Certify: allow forms, signatures and comments (P3)
cert-sign-new-crls = Add revocation lists…
cert-sign-new-lt = For long-term validation, add current DER lists for the signer and timestamp authority chains.
cert-sign-new-archive = Add an archive timestamp
cert-sign-new-name-limit = Enter a name of up to 45 characters.
cert-sign-new-crl-limit = Choose up to 64 revocation lists totaling at most 32 MiB.

sig-panel-trailing = Unverified data follows the signed version
sig-panel-forbidden = Later changes are not allowed
sig-panel-permitted = Later changes are allowed
sig-panel-unclear = Couldn’t confirm whether later changes are allowed
sig-panel-good = Not revoked
sig-panel-revoked = Revoked
sig-panel-ltv = Long-term validation
sig-panel-root-hint = Choose a trusted PEM or DER root for this check only. System settings won’t change.

web-sign-format = PEM or DER file

sig-diff-revisions = Later revisions
sig-diff-fields = Changed fields
sig-diff-locked = Locked fields changed
sig-diff-content = Page content
sig-diff-evidence = Validation evidence
sig-diff-other = Other changes

# SyncTeX forward/inverse search and auto-reload (desktop Settings and page menu).
synctex-section = SyncTeX
synctex-enabled = SyncTeX integration
synctex-enabled-about = Allow LaTeX editors to jump to lines in this PDF and jump back to source.
synctex-editor = TeX editor
synctex-editor-about = Opens the source line behind a spot on the page.
synctex-editor-args = Editor arguments
synctex-editor-args-about = %file, %line and %column stand for the source; %file must be an argument of its own.
synctex-jump-to-source = Jump to TeX source
synctex-no-editor = Couldn’t open the source: no TeX editor is chosen.
synctex-editor-failed = Couldn’t open the source in your TeX editor.
synctex-no-match = No TeX source matches that spot on the page.
synctex-editor-choose = Choose…
synctex-editor-other = Other…
synctex-editor-program = Editor program
synctex-editor-program-about = Its name, or the path to it.
synctex-choose-editor = Choose editor
synctex-confirm-title = Open { $name } in your TeX editor?
synctex-confirm-body = { $name } is outside this document’s folder.
synctex-confirm-open = Open in editor
