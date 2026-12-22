# Design language

The reference for how Taskboard looks and behaves. The main window follows the owner's Taskboard mockup, a
light ClickUp-style window ([ADR 0017](adr/0017-the-main-window-follows-the-taskboard-mockup.md)); the Settings
window and the behavior (keys, scrollbars, overlays) follow Daybook's design language. Colors come only from
palettes ([ADR 0007](adr/0007-color-palettes.md)). Update this page with every change that builds or changes
an item.

## Principles

- **Built to the mockup.** Sizes, colors and type match it; nothing is redesigned. Where the mockup is
  silent, Daybook's behavior applies.
- **Light and fast.** The window opens instantly; nothing animates for show.
- **Fully keyboard-usable.** Every action is a command with a rebindable shortcut and a palette entry.
- **The sidebar decides which issues, the view tabs decide how.** A view only narrows its list further, with its
  own filter ([ADR 0038](adr/0038-filter-changes-are-drafts-until-the-view-is-saved.md)).
- **One word for each thing** in every label, menu item, palette title, toast and in the docs. Accessible names
  follow the visible labels.
- **Demo data in every picture** ([demo-data.md](../.claude/rules/demo-data.md)).
- **Stable controls**: a click never changes what is under the cursor, and nothing jumps ([below](#stable-controls)).

## Stable controls

The owner's rule (2026-10-30), for every control, list and popover:

- **A click never changes what is under the cursor.** Clicking the same spot again must do the same thing
  again: a toggle toggles back, a checkbox unticks. Only closing an overlay or menu and navigating away may
  replace what was clicked.
- **Lists don't re-sort while they are used.** A popover or picker keeps the order it opened with; ticking or
  switching an item changes only its box or switch (`ValuePicker`, `ColumnsPopover`). A row removed from a list
  on screen keeps its place, grayed, until the page is left (Bookmarks).
- **Controls keep their size.** A toggle shows its state in color and outline, never by adding an icon or text
  that changes its width (the Me chip). Buttons that only sometimes apply keep their slot, invisible, so their
  neighbors don't move (Settings → Shortcuts). New controls appear where the row has free room, not where they
  push others aside (Revert and Save View in the toolbar's middle).
- **Hovering never moves anything.** Hover changes color only, never layout, scroll position or order; a
  list that is its own scroller keeps its rows still when hovered after a scroll (`useListGlide`).
- **Nothing jumps; things move.** A control that appears fades in, and controls that change position glide to
  the new one (`useGlide` from @burrow/ui: the toolbar, the view tabs, the Board's columns; `useListGlide` for rows that move to another
  section, e.g. Settings → Statuses). Rows that grow or
  shrink animate their height (a group reveals or hides its rows from the bottom). A window resize may move
  things at once.
- **Folding follows the width only.** The toolbar folds items into "…" when the window narrows, never because
  of a click: the room Revert and Save View need is always kept (`toolbar/fit.ts`).

## Window

- **Frame** (`src/shell/Window.tsx`, `styles/shell.css`): a 264px sidebar on
  `--sidebar-bg` (the window background tinted with Taskboard's blue, see Tokens), beside the content panel: `--panel-bg`, inset 8px at the top and right (none toward the
  sidebar or the status bar below), 12px radius, `--shadow-panel`. Popovers anchor to the panel. The content column and every strip
  above the panel drag the window: each bar and the panel keep 8px of window above them (the column's 4px top
  padding plus a 34px strip's 4px around its 26px items), so there is always room to grab the window.
- **Traffic lights** are the native ones, inside the sidebar's top strip (`trafficLightPosition` 20, 24);
  the strip and empty chrome drag the window. There is no icon rail, a [status bar](#status-bar) under the panel ([ADR 0060](adr/0060-a-status-bar-under-the-panel.md)), and no top bar but the
  bookmarks bar ([ADR 0047](adr/0047-the-bookmarks-bar-is-an-opt-in-top-bar.md)) and, from a second tab, the tabs
  ([ADR 0050](adr/0050-tabs-in-the-main-window.md)).
- **Bookmarks bar** (`src/pins/BookmarksBar.tsx`, `styles/bookmarks-bar.css`; View → Show Bookmarks Bar ⇧⌘B,
  `view:toggleBookmarksBar`, checked while shown; `modes.json` `bookmarksBar`): the bookmarks in a 34px row on
  `--window-bg` above the panel, beside the traffic-light strip; with the sidebar hidden it sits in the title
  strip after the traffic lights. Turning it on grows its slot from 0, so the panel glides down (`--motion-slow`). Items
  are flat like sidebar rows (26px, 7px radius, 12.5px `--text-secondary`, `--fill-hover`): the status square, a
  folder or the view's tile (`ViewTile`: the tab's own icon and color, else the layout tile), and the bookmark's name (`pinName`, at most 220px, ellipsis). A click opens it, a drag
  moves it (`useDragReorder` across, the view tabs' drop line), right-click has Open, Rename Bookmark…, Use
  Original Name, Remove Bookmark and Show Bookmarks in Sidebar. What doesn't fit folds into the » button's menu,
  by the width only (`fitCount`), which ends with All Bookmarks. While the bar shows, the sidebar drops the
  Bookmarks row and the bookmarked lists under Home (the Home rows glide, `useHeightGlide`); the Bookmarks row's
  context menu has Show in Bookmarks Bar.
- **Tabs** (`src/shell/TabStrip.tsx`, `styles/tab-strip.css`; Rust's `nav/tabs.rs`): from the second tab a 34px
  strip under the bookmarks bar (its slot grows from 0, so the panel glides; one tab shows none). With the sidebar
  hidden and the bookmarks bar off, the tabs fade in in the title strip after the traffic lights instead; under
  the bookmarks there they start 8px in, in line with the panel. Each tab is
  "Level · View" (the level alone when it has one view), sharing the width between 110 and 220px, the strip
  scrolling sideways past that; the active tab is `--panel-bg` with `--shadow-raised`, the others flat like the
  bookmarks. A click shows a tab, × (on the active tab and the hovered one) or a middle click closes it, a drag
  moves it, right-click has New Tab, Close Tab and Close Other Tabs. A tab keeps its own Issue view and the drafts
  of its view; switching swaps them before the frame paints. Window → New Tab ⇧⌘T, Previous / Next Tab ⇧⌘[ / ⇧⌘],
  Reopen Closed Tab ⌥⌘T; File → Close Tab or Window ⌘W. "Open in New Tab" sits in the menus of Spaces, filter
  lists, Home rows, view tabs and list or view bookmarks. Every in-app link opens in a new tab on ⌘-click (behind)
  and ⇧⌘-click (shown): those, bookmarks of any kind, crumbs, related issues, the epic, issue keys in Jira's text,
  the preview's Full view, inbox rows and the palette's lists ([ADR 0050](adr/0050-tabs-in-the-main-window.md)).
  An issue opens in its own tab, at its view with its Issue view shown, by a ⌘ double-click on its row or card
  (behind; ⇧⌘ shows it) or Issue → Open in New Tab ⇧⌘↩ (shown); the double-click's ⌘-clicks leave the picks as
  they were. Such a tab is named by the issue's key and title. ⇧⌘1–⇧⌘9 show the first to ninth tab.
- **Sidebar** ([below](#sidebar)): ⌘\ or the sidebar toggle hides it; the panel then is unboxed: the full width
  between a 34px title strip (it keeps the traffic lights off the panel and holds the first bar, 20px after Back
  and Forward) and the status bar, with a `--hairline` toward each instead of an inset, radius and shadow. The state is kept in `ui_state.json`.
- **Back and Forward** (`src/shell/NavArrows.tsx`, [ADR 0052](adr/0052-back-and-forward-live-in-each-tabs-nav.md)):
  @burrow/ui's `HistoryButtons` (greyed while there is nowhere to go) that the frame draws 20px right of the traffic lights and level with them, in every layout: over the
  sidebar's top, or in the title strip ahead of the tabs or the bookmarks bar. They walk the active tab's places and
  issues (⌘[ and ⌘], Go → Back and Forward); a step back to an issue opens it in the Issue view again.
- **Sidebar toggle** (`src/shell/SidebarToggle.tsx`): a 26px button (panel icon 16/1.8, styled like Settings)
  that the frame, not the sidebar, draws 12px from the window's left edge in the bottom row, so it never moves:
  the sidebar footer's first item, or the status bar's while the sidebar is hidden. "Hide sidebar" or "Show
  sidebar" with the current shortcut; `aria-pressed` while the sidebar shows. It runs `view:toggleSidebar` and
  stays the same element, so focus stays on it.
- **Status bar** (`src/shell/statusBar/`, `styles/status-bar.css`, [ADR 0060](adr/0060-a-status-bar-under-the-panel.md)):
  a 32px row on `--window-bg` under the panel, level with the sidebar footer; the panel keeps no bottom gap above
  it, and its empty space drags the window. It holds what concerns the whole app, at its right end, ending at the
  panel's right edge, 12px `--text-tertiary`: the
  [sync state](#sync-state). Before them, while Taskboard asks Jira anything (`JiraActivityStatus`, Rust's
  `jira_activity`): a 10px spinner and the newest request in words, "Saving the status…", with "+N" for the others
  running; its tooltip lists them all. It fades in once requests have run 300ms, so quick ones never show, and
  stays through gaps under 250ms, so a menu's load and the change after it read as one. What concerns the view (its issue count) stays on the view line.
- **Content panel** (`main`, a flex column): the [header](#content-header), the [view tabs](#view-tabs), then
  the view body (`.content-panel__body`, its own stacking context with `isolation: isolate`, so a hovered row WebKit
  lifts onto a layer stays under the toolbar's popovers). The body stays and only its content changes: `MainBody` shows a view once
  its rows or Board are loaded and keeps the one before until then, so switching views, layouts or the narrowing
  never blanks it. Until the issue list the body is `SyncStatusView` (`src/shell/SyncStatusView.tsx`) says
  "Connect Jira in Settings" with an Open Settings button while no project is tracked; during a full sync
  "Loading your Jira issues" with a line and a 4px bar (`--accent` on `--fill-subtle`) per tracked project
  (fetched of Jira's estimate); afterwards "N issues in M Spaces" and the last sync; otherwise the sync state.

## Sidebar

`src/shell/Sidebar/` (`Sidebar.tsx` composes it on `@burrow/ui`'s `Sidebar` shell), styled in
`styles/sidebar.css` on Burrow's `sidebar/sidebar.css`. The tree comes from `useSidebar` (`sidebar_tree`), the
place from `useNav` (`nav_current`); a click runs `nav_go` through `useNavGo`. Search is the shell's fixed
header, `SidebarFooter` its fixed footer, and Home and the Spaces (`.sb-rows`, 16px apart) scroll together in its
body, the one scroll box. The rows are Taskboard's own (`.sb-row`), not Burrow's `SidebarRow`: ⌘-click opens a tab,
and a Space's row holds a chevron, a tile menu, + and renaming. `aria-current` marks the selected one, gray while the
window is inactive. Top to bottom:

- **Strip** (`.sidebar__strip`, a drag region) for the native window buttons: `--sidebar-strip-h` is 50px in
  `styles/shell.css`, so the search starts 8px under the content panel's top. 12px side inset
  (`--sidebar-inset`); 8px under the search.
- **Search**: 34px, 9px radius, a `--border` frame on `--panel-bg`, `--text-muted`; Search icon 15/2, the
  label, a "⌘K" key hint (11px, `--fill-subtle`, 5px radius). A click opens the [command palette](#command-palette).
- **Home** (`HomeRows`): Everything (`Layers2`), then the Home lists in Rust's order: Recently viewed
  (`History`, always right after Everything, also while Bookmarks sits in the bookmarks bar), Bookmarks (`Bookmark`)
  and global filter lists (`Folder`). Recently viewed is a normal view-backed page (tabs, toolbar, List, Table,
  Board): the issues opened in the Issue view in the last 24 hours, newest first, with a Last view column. 34px rows, 10px padding and gap, 8px radius, `--text-strong-body`; icons
  17/1.8; the count 12px `--text-muted`, hidden while Rust has none.
- **Counts** (`ListCount`): every list counts what its own filter returns, every status (its views' own conditions aside, [ADR 0067](adr/0067-every-count-is-what-its-list-shows.md)); Bookmarks counts its bookmarks. A list whose
  filter can't be used shows a warning marker with the reason instead.
- **Spaces** (`SpacesSection`): the "Spaces" header (12/600 `--text-muted`); Spaces are added in
  Settings → Projects, not here. Each Space (`SpaceRow`): 36px, the shared 12px chevron (`DisclosureChevron`, the one of every disclosure) in `--text-muted` at 0.4
  opacity, full while the Space has the pointer or holds the shown level, the 22px
  tile (6px radius, 11/800 letter on `--space-tile-N`) and the name; no count (only filter lists count). Once it
  has filter lists, hovering shows a 24px + on the right that adds one.
  The current Space has `--selection-bg` with `--selection-text` and a 600 name; the Space of the current
  filter list keeps no fill but a 600 name in `--text`.
- **Expanding**: the chevron toggles a Space (saved with `nav_set_expanded`); ⌥-click keeps only that Space
  expanded. The Space holding the current level always shows expanded.
- **Filter lists** (`FilterListTree`): indented 34px behind a 1px `--border` guide with 12px padding; 32px
  rows, 9px gap, `--text-secondary`, the list's icon 15/2 (the folder unless one was picked), name and count (`ListCount`; a list whose filter can't be
  used shows a muted `CircleAlert` with the reason as its tooltip instead). The current list is selected like
  a Space, 600. A Space without filter lists shows "+ New filter list" (30px, 13px, `--text-muted`); it and
  the Space row's + create "New filter list", open it and start renaming it.
- **Selected items edit in place**, like Finder: a first click on a Space or list selects it; a click on the
  selected one's name renames it, one on its tile or icon opens the look editor (`LookPopover`, saved with
  `space_update` or `list_set_look`) under it. A double-click renames as well. While the Issue view shows, a
  click on the selected one's name goes back to its view instead, like esc (`useSelectedClick`). The header and
  Home show the same tile.
- **Footer** (`SidebarFooter` in the shell's footer, under a `--hairline`): the status bar's 32px row
  (`--sidebar-footer-h`): the window's [sidebar toggle](#window), then Settings 4px after it (26px, gear 16/1.8),
  3px above the window's edge.
- **Hover**: rows, "+", Settings and the sidebar toggle take `--fill-hover`; the selected row keeps
  its fill.
- **Context menus** ([Menus](#menus)). A filter list: Rename, Icon and Color…, Duplicate, Add to Home or
  Remove from Home, Delete. A Space: Rename, Icon and Color…, Client label…, Space Settings…, Stop tracking.
- **Renaming** (@burrow/ui's `InlineText`, `required`), everywhere a name is renamed: the name turns into a
  field of the row's text height with the text in place, Burrow's field look and focus ring; ↩ or leaving the
  field saves a changed, non-empty name, esc keeps the old one; leaving the app keeps the field open. The
  header's title is the `InlineText` itself, so the focus goes back to it; a row, tab or bookmark shows the
  field only while renaming (`editing`), since a click on it opens. No rename uses a dialog. The field keeps the
  size of the name it replaces (Burrow's `field-sizing`), so starting a rename moves nothing: the header's title,
  a view tab (bold like the label, `header.css`) and a bookmark in the bar. Only a sidebar row and a Bookmarks
  page cell let the field fill their name slot (`shell.css`, `pins.css`), where nothing stands beside it.
- **Reordering** (`useDragReorder`): drag a Space, or a filter list within its Space, with the mouse; after
  4px a 2px `--accent` line shows where it lands, and the drop runs `space_move` or `list_move` with the new
  index. The dragged row dims to half.

## Content header

`src/shell/Header.tsx` and `HeaderTitle.tsx`, styled in `styles/header.css`: 58px on every level (room for its
tallest control, Open in Jira), 14px 24px 12px padding, a row with a 10px gap.

- A Space: the 28px tile (8px radius, 14/800) and the name (19/700).
- A filter list: a breadcrumb button with the 20px tile (6px radius, 10/800) and the Space name (13px
  `--text-tertiary`, opens the Space), "/" in `--text-faint`, the folder 15/2 in `--text-tertiary`, then the
  list name (19/700).
- The level shown is the selected one: a click on a Space's or list's name renames it in place, one on its
  tile or folder opens `LookPopover` under it.
- Everything and the Home lists: their sidebar icon (20/1.8, `--text-tertiary`) and name.
- **Open in Jira ↗** on the right for a Space and its lists: 32px, 12px padding, 8px radius, a `--border`
  frame, 13px `--text-secondary`; opens `<site>/browse/<KEY>`. Hidden elsewhere and without a site.

## Tiles and the look editor

Spaces, filter lists and views share one look (`components/look/`, Rust `look.rs`): an icon and a tile color.
The icon is one letter, digit or emoji (the first grapheme typed; ⌃⌘Space opens macOS's emoji picker) or the
name of a line icon from `components/look/icons.ts`; the color is one of the twelve `--space-tile-N`. `Tile`
draws the icon in `--text-on-accent` (white) on the color with a 5–8px radius; without a color (lists and views
only) the icon stands alone in the text color. A Space without an icon shows its name's first letter, a list
the folder, a view its layout's tile. `LookEditor`: a 32px preview, Icon / Letter or emoji, Reset, the 8-column
icon grid (general marks, then workflow, quality, shop, WordPress and tech icons) or the text field, then the swatches ("No color" first where allowed). `LookPopover` puts it under the
tile it changes: a click on the tile of the selected Space, list or view tab (sidebar, header, tabs; `LookButton`
and `SpaceLookButton`), on the tile in the Space settings header, or "Icon and Color…" in a context menu. The
Space settings' General group also shows it inline.

## View tabs

`src/shell/ViewTabs.tsx`, a `tablist` of the current level's views (`useViews`, `views_of`): 42px, 20px
padding, 2px gap, a `--hairline` bottom line.

- A tab: 8px padding, 7px gap, `--text-tertiary`; an 18px tile (5px radius) in `--view-list`,
  `--view-board` or `--view-table` with the white `List`, `Kanban` or `Table2` glyph (11/2.8), then the name.
  The current tab is `--text`, 600, with a 2px `--text` underline over the bar's line.
- After the tabs a 1px `--border` separator (10px inset) and "+ View" (`--text-muted`, also ⌘T): a menu
  captioned "New view" with a row per layout (its tile, name and a one-line hint) that adds a view of that
  layout named after it and opens it.
- At the line's right end the issue count (`ViewCount`, 12px `--text-muted`, tabular figures): "42 issues", every
  row the view shows after its narrowing (Me, the person chip, Filter drafts, the text field), from `total` of the
  view's own `view_rows` or `view_board` answer, so it always matches the rows. Its slot stays empty until the
  first answer; while the next one loads it keeps the last number. The sidebar's counts leave the view's own conditions out; the Filter popover shows this number.
- A click on a tab opens it; a click on the open tab's name renames it in place (so does a double-click), one
  on its tile edits the look. Drag a tab sideways to reorder (`useDragReorder` on the x axis, `view_move`), with
  a 2px `--accent` line where it lands; a drag is never a click.
- Right-click a tab: Rename (in place), Icon and Color…, Duplicate, a "Layout" group (a row per offered layout
  with its tile, the current one checked), Delete (red; disabled for the only view; deleting the current view
  opens the level's default).
- ⌘1–⌘9 open the nth tab.

## Status language

One language for every Jira status (`src-tauri/src/status_style/`): six styles (status types), Backlog,
To do, In progress, In review, Blocked and Done. Jira's category decides To do (`new`; Backlog when the name
contains "backlog") and Done (`done`); otherwise a name containing "review" is In review, one containing
"block" is Blocked, everything else In progress. The Group menu and the Columns popover also offer Status type:
one group, Board column or pill per style, whatever the status is called; the Board orders them Backlog first. Settings → Statuses
chooses a status's style for every Space; a Space's settings (Settings → Spaces → the Space → Statuses) override
it for that Space only.

- **StatusSquare** (`components/issue/StatusSquare.tsx`): the only status marker, a filled 10 × 10 square,
  radius 3, in `--status-*-square` (To do gray, Backlog lighter). No rings or outlines anywhere. In List and
  Table rows and on Board cards it is a `StatusSquareButton` (`writes/StatusSquareButton.tsx`): its tooltip
  names the status, and while status changes to Jira are on a click selects the row and opens the status menu
  under the square (as D does; D anchors there too). The hover shades a 3px `--cell-hover-bg` halo; the square
  keeps its size, with a 5px wider hit area.
- **StatusPill**: caps, text only, symmetric padding, `--status-*-bg/fg/border`. Variants: default (26 high,
  12/700, 7 radius, 1px border, dashed for Backlog), `peek` (24, 11/700, no border), `activity` (20, 10/700), `tab` (the List's
  group tab: 30, 0.04em, top corners 8, all corners when closed; To do uses `--status-todo-tab-*`).
- **EpicChip** (22, 12/500, `--epic-N-*`): Jira's epic color (`ghx-label-N`) maps to the
  nearest of the five tints; an epic without one gets a tint from its id.
- **Avatar** (26, white 9/700 initials on `--avatar-N`): the connected account is always `--avatar-1`, other
  people one of the rest by a stable hash of their account id. In a stack each has a 2px `--avatar-ring` border
  and overlaps by 6. A person with a Jira profile picture shows it instead of the initials, round and covering
  the circle (`object-fit: cover`), as a `data:` URL from `user_avatar` (`queries/avatars.ts`, stale after an
  hour); people on Jira's default (Gravatar) picture and the demo people keep their initials
  ([ADR 0032](adr/0032-avatars-come-from-atlassians-avatar-host-through-rust.md)).
- **PriorityFlag** (14, `--flag-*`, Lowest shares Low's color),
  **CommentCount** (12, bubble icon), label chips (22, `--label-N-*` by a hash of the name).

## List view

`src/views/list/`, fed by `view_rows` (`views/query.rs`): Rust filters, groups and sorts, the page only draws.

- The list canvas is `--list-bg` under a `--hairline`; padding 22 24 64 52 (a 30px chevron gutter; the bottom room keeps the last rows clear of the bulk bar).
- Each group is a white card (radius 10, top-left 0, `--shadow-group-card`, `--row-hairline` between rows)
  with its **tab** sitting on it: a status pill (`tab` variant; for other groupings a neutral tab with the
  Space's own tile (its icon and color, `Mark` in `GroupHeader.tsx`), avatar, epic color or flag) and the count. Clicking the tab toggles the group; a closed group is
  the tab alone. Groups are 44 apart; Done starts closed.
- **Column headers** sit in each group's tab row (11/600 caps, 0.05em, `--text-muted`), bottom-aligned with
  the tab; there is no global header row. Without grouping the one card has the headers and no tab.
- The **chevron** lives in the gutter, hidden until the pointer or focus is in its group, and turns −90° when
  closed.
- **Columns** share one grid (`--list-columns`): the title takes the rest, every other column is as wide as
  its header or its widest cell across all loaded rows of the view (`measure.ts`, canvas text metrics,
  cached), so columns line up across groups, but no column is wider than 200 (`MAX_COLUMN_WIDTH`); a longer
  value, such as a long epic name, truncates and shows in full on hover. Gap 20, rows padded 16.
- Rows 44: mono key, the subtask glyph, the status square right before the summary, comment count, then
  the cells. Long titles wrap onto more lines by default and the row grows (each row is measured); "Wrap long
  titles" in the Columns popover turns that off per view, and titles truncate instead (`view.wrap_titles`). A
  wrapped title is one flow: the key, the subtask glyph and the square lead it, the comment count and child count
  follow its last word, and its lines start under the key. The Table
  always truncates at a fixed row height; Board cards always wrap. A clicked row is selected (`--selection-bg`).
  A cell without a value shows a muted "—" (`EMPTY`, `views/list/columns.tsx`), in the List and the Table alike.
- An issue's labels show as small tags (`row-labels`, 18px `label-chip`s) after its title in the List, the
  Table and on Board cards, unless the view shows the Labels field. The Columns popover lists the field as
  "Labels (column)" ("Labels (card field)" on a Board) and has a "Labels (inline)" switch (`view.inline_labels`,
  on by default) for every layout.
- Labels never leave their cell. A label is at most as wide as its cell and ends in an ellipsis (the whole name
  shows on hover). With wrapped titles, inline labels flow after the title's last word and wrap like text,
  and the Labels column's chips wrap onto more lines in the cell; the row grows to fit. With "Wrap long titles"
  off, both stay on the row's one line and are cut at the cell's edge; the title comes first and truncates
  only when the cell is narrower than the title itself, and inline labels fill what it leaves.
- Rows are virtualized (`@tanstack/react-virtual`): a card is drawn from its pieces (the header item, then
  rows that know whether they are first, middle, last or the only one).
- **Subtasks** are the children of the view's results at any depth and of any type, and follow the view's
  mode ([ADR 0040](adr/0040-subtasks-are-the-children-of-a-views-results.md)). Hidden: a row with children shows
  "⟨glyph⟩ 3" after its title (`ChildCount`; the subtask glyph of `components/issue/SubtaskIcon.tsx`, a circle top
  left, a line down bending right into a circle bottom right, lucide style), muted 12px like the comment count,
  "3 child issues" as its tooltip. List: a subtask is a row like any other, with the glyph before its title.
  Hierarchy: each result's subtree follows it, every level indented 24 more (`list-row--child`, the row's
  `--depth`); a 16px caret (`SubtaskCaret`) collapses or expands its subtree at any level: a top-level row's sits
  in the gutter left of the card, under its group's chevron; a nested row's just before its key, right of the indent guide's branch. Like the group's
  chevron it shows only while its row has the pointer (or it has focus). A collapsed row shows the count chip.
  Collapsed rows are kept per view (`places.json`); expanded is
  the default.
- **Indent guides** (`views/list/hierarchy.ts` → `treeGuides`, drawn by `TreeGuides`): in Hierarchy the rows draw a
  quiet tree in `--tree-guide` (1px, square corners): each parent's line runs down from under it (under its key's first
  letter in the List, under its caret in the Table) past its children and stops at its last child; each child is marked by
  a 6px tick off the line. A nested List row's separator starts at its key, so the tree stays clear of the row
  lines. For the row under the pointer (else the selected row) the path up to its top-level ancestor turns
  `--tree-guide-path`: each level's line runs straight down to the next row on the path and curves into it, 9px
  long with a 4px radius, and the ticks it passes draw in (`--motion-base`, the curve `--motion-slow`).

## Sticky headers

What scrolled past stays at the top of the List and the Table (`views/list/stickyStack.ts` → `stickyTracks`,
`useStickyStack`): the header of the group the rows at the top belong to, then in Hierarchy each ancestor of those
rows, outermost first; in the Table below its own header. Each group header and parent in view gets a copy that
lies exactly over it, `position: sticky` inside a track spanning the item and its group or subtree (`list-track`,
`table-track`): the browser holds it at the top, below what sticks above it, and pushes it out where the track
ends, so it moves with the scroll itself and never lags, jumps or doubles. An unscrolled view draws no copies;
while an issue is dragged none show, and while a group opens or closes its rows' copies wait. A click on a stuck
row scrolls to it, so it sits right below what sticks above it; the keys keep the selected row clear of the stack
too.

## Picking issues

Issues are picked for a bulk change (`views/list/picking.ts`, the store's `picked` per view, never saved; the
Board's `views/board/useBoardPicks.ts`):
- **⌘-click** adds or removes a row or card; the first one also picks the selected row, as Finder does. **⇧-click**
  picks the rows from the selected one to the clicked one (the press selects no text). **X** picks the selected row or drops it. **⌘A** picks every row the
  view shows (in a text field or the Issue view it stays Select All); **⇧J / ⇧K** (⇧↓ / ⇧↑) add the row past the
  picks' bottom or top edge. J/K move the current row (still highlighted) and keep the picks. **Esc**, a plain click and opening the preview drop
  the picks.
- **The checkbox** (`PickBox`) toggles its row alone. It is drawn, not native: 14px, radius 4, a 1.5px
  `--pick-line` outline (`--pick-line-hover` under the pointer), ticked a `--pick-fill` square with a `--pick-check`
  tick. It fades in (`--motion-base`) while its row or card has the pointer or once ticked; no other box shows. In the List it sits in the gutter 42 left of the row,
  centered on the subtask caret's line, and the whole gutter counts as the row's, so the pointer keeps the box on
  its way there; in the Table in the row's 24px left inset (the spacer it replaces); on a Board card at the end of
  the title's first line, in room the title always keeps free.
- **The group box** (`GroupBox`, beside `PickBox`) picks all of a group's issues, or drops them when all are
  picked; the other picks stay. It is the same box, ticked when all are picked and a dash (`indeterminate`) when
  some are, and its clicks never reach the header, so the group doesn't collapse. It covers every row of the group,
  those of a collapsed group and the subtasks under a parent in Hierarchy too (`toggleGroup`, `groupRowIds` in
  `picking.ts`; the picks keep the view's whole order, `viewOrder`, so a collapsed group's picks survive the next
  click). It shows like a row's box: while its header has the pointer, or once ticked or dashed. In the List it sits
  in the header's gutter at the rows' boxes' x (42 left), on the chevron's line; in the Table in the heading's 24px
  inset at the rows' boxes' x, on the tab's line, with the chevron narrowed to 16 between it and the tab. An
  ungrouped List has it in its column-header row, an ungrouped Table in its sticky header's inset, and there it
  picks every row. A Board column has it in its title, just before the collapse button (the cards' boxes sit where
  that button is). It is always laid out, invisible until it shows, so nothing moves.
- Picked rows and cards get the neutral `--picked-bg` (a picked card also `--border-strong`), apart from the
  accent's selection; the current row keeps its selection highlight, picked or not. Picking closes the
  preview, which shows one issue. A ⌘ or ⇧ click or double-click opens nothing, and a narrowing that hides a picked
  row leaves it out. Leaving the view drops the picks.
- **The bulk bar** (`writes/BulkBar.tsx`) fades in centered 16 over the view's bottom while anything is picked: the
  count, then Status, Assign and Priority (menus, `writes/bulkMenus.tsx`), Mark Read and Bookmark, and × to drop the
  picks. Every button keeps its slot: one whose kind of change is switched off is greyed with the reason as its
  tooltip, and a menu's button shows pressed while its choices load, a spinner in its icon's place (same size, so
  nothing moves) and "Status: asking Jira…" (or its own name) as its tooltip. **D**, **A** and **⇧P** open the same menus
  under the bar's buttons while issues are picked. The menus offer only what every picked issue allows (statuses by
  name, reachable or already set; the priorities every edit screen offers; me and whoever is on every picked issue's
  Space's team). The changes go side by side; one toast says what happened ("Moved to Done: 5 issues", or
  "… 4 of 5 issues. NW-1043: …" with the first refusal) with **Change back** for those that changed. The picks stay
  for the next change. The bar hides while an issue is dragged; toasts rise above it; the List and the Table keep
  64 after their last row so it scrolls clear of the bar.

## Peek

⌥ + hover over any issue (anything marked `data-issue-id`: List and Table rows, Board cards, related and child
issues, bookmarked issues, epic chips) shows a 380px card beside it after 150 ms (`issue/hoverPeek/`): key ·
type, the 16/700 title, status pill, epic, priority and assignees, and the description fading out at 360px. It
sits on the right of the element when there is room, else on the left, never takes the pointer and hides when
⌥ is released or the pointer leaves the issue. Nothing navigates and nothing counts as read.

## Issue preview

`src/issue/Peek.tsx` (the code still calls it peek), shown by `shell/CurrentPeek.tsx`: clicking a row in a List
or Table view selects it and opens a 540px panel over the right of the content panel, its full height. The header,
tabs, toolbar and view keep their width beneath it, so nothing reflows or moves ([Stable controls](#stable-controls));
the rows' title, key and status stay visible on the left. It slides in with a shadow on its left edge and no scrim,
and slides out when closed. When the narrowing (text filter, Me, a filter draft) drops the previewed issue from the
results, the preview closes; the row stays selected for when it comes back.

What a click opens is the view's choice (Columns → Open issues in: Default, Preview, Full view; `view.open_with`,
null for Default) or else Settings → Behavior → Open issues in (`behaviour.openIssuesIn`, Preview unless changed;
`useIssueOpening`). Full view opens the Issue view at once, the row still selected. A double-click on a List or Table row
always opens the Issue view, and only it: a click selects the row at once, but a closed preview waits out the
system's double-click interval (`useRowClicks`, the `double_click_ms` command) and a double-click cancels it. An
open preview follows the click at once. A Board always opens the Issue view.

- Header 50: mono key · type text, then the issue actions (`issue/IssueActions.tsx`, the Issue view's too): Mark as
  read or unread, Bookmark (with bookmarks), Copy as Markdown, Open in Jira (`ExternalLink`), Full view, Close. They
  sit at 0.65 opacity behind a transparent border and fade to full with a border and tint on hover; Close is always
  at full strength. Copy as Markdown (`issue_markdown`, also the `issue.copyMarkdown` command, unbound by default)
  copies front matter (source URL, pull requests, status, assignee, Developer, priority), the title, every other
  filled content field as a `##` section, the other web links and the comments, oldest first.
- Body: title 22/750, one line of chips (status pill `peek`, epic chip, release outline chip, priority,
  assignee), the pull requests, the sanitized description, the other web links, the latest three activity items with "All activity".
- Footer 36: the keys.
- Hovering a row shows its toolbar at the end of the title: Mark as read (unread rows) or Mark as unread, Copy
  key, Bookmark, Open in Jira (`RowActions`). Assigning to me or unassigning has no button: I does it
  (only while changes to Jira are on, [writes.md](writes.md)).

## Change tracking

An issue is unread while the sync recorded a change after the owner last read it, or while the owner marked it
unread (`src-tauri/src/changes/`). The UI says read and unread; the code says seen and unseen.

- Rows, cards and sidebar counts carry no unread marker ([ADR 0059](adr/0059-the-inbox-lists-unread-issues.md));
  the inbox lists what is unread. Changed epic children and related issues in the Issue view keep `--changed-bg`.
- A row or card whose issue changes while it is on screen (a sync brought a change, or your own change settled:
  `Row.updatedAt` moved) flashes once: `useFlash` (@burrow/ui) sets `data-flash` (@burrow/ui's
  `motion.css`), an accent wash that fades over 1.2 s without moving anything; none under reduced motion. Rows scrolled in later
  don't flash.
- The Since-yesterday banner (`SinceBanner`, `--banner-info-*`) in the preview and the Issue view: "Since
  yesterday:" (or "Since you last looked:" when that was over a day ago) and every change in words; the Issue
  view adds Mark as read.
- Activity after the last look (`fresh`, decided in Rust) sits under a "New since yesterday" divider
  (`--accent-text`, `--changed-border` lines); new comments and changes have `--changed-bg`.
- An issue open in the preview or the Issue view for the owner's delay (Settings → Behavior, 0–10 s,
  default 2) counts as read (`useSeenAfter`); leaving sooner doesn't. Mark as read and M clear it at once.
- Mark as unread (the Issue view header, M on a read issue) makes the issue unread
  (`issue_seen.unread`). Hovering a comment or change in the activity shows Mark unread from here: that item
  and everything newer count as new again. An issue marked unread while it is open stays unread until it is
  opened again (`holdUnread`).

## Inbox

The one place that lists unread issues ([ADR 0059](adr/0059-the-inbox-lists-unread-issues.md), `src/inbox/`). Only
changes Settings → Notifications counts in app make an issue unread; the others stay in its activity
([notifications.md](notifications.md#in-app-notifyrulessettle)).

- **Bell**: a 26px icon button in the content panel's top-right corner on every page, above the preview too
  (`InboxButton.tsx`). The rows it covers keep room for it (`--inbox-slot`: the content header, the Issue view's and
  the preview's headers), so nothing moves when the badge comes or goes. The badge counts unread tracked issues
  (accent fill, none at 0, "99+" past 99). ⇧⌘U, the Go menu's Notifications and the palette toggle it; a
  notification's Show Notifications opens it.
- **Dropdown** (`InboxDropdown.tsx`): right-aligned under the bell, 420px wide, at most 70% of the window high,
  rising in like a popover. Header: "Notifications", "N unread", Mark all as read. Rows: status square, key (mono),
  title (one line, 600 while unread), then the note ("Moved to Review, 1 new comment.") and the time in tertiary
  text. Empty: "You're all caught up."
- Opening takes a snapshot: rows read while it is open stay, dimmed, in place; order and positions never change
  while it is open. The next open lists only what is unread then.
- Keys (`inbox` scope, which takes the issue keys' place while open and works above the popover it is, as long as
  no menu or sheet shows over it; `inboxKeys.ts`): J/K and ↓/↑ select, M marks read or
  unread, Space previews, ↩ opens the issue in this tab and closes, ⌘↩ opens it in a new tab, ⇧⌘A marks all read, ⎋ closes. A
  press outside or the bell closes it too; focus moves in and back to the bell.
- **Preview**: Space shows the selected issue's ⌥-hover card (`issue/hoverPeek/PeekCard.tsx`, shared, 380 × 360) to the
  left of the dropdown, top-aligned (`InboxPreview.tsx`); without room on the left it covers the left part of the
  window, never off-screen. Unlike the hover card it scrolls and takes the pointer. It follows J/K; Space or ⎋ closes it
  first, a second ⎋ closes the inbox, ↩ closes both. Previewed for the read delay, the issue counts as read and its
  row dims in place.

## Command palette

`src/palette/` (⌘K, or Search in the sidebar), on @burrow/ui's `Palette`: `CommandPalette.tsx` builds the sections
and decides what a run and the modified keys do, `PaletteRows.tsx` turns each result into a `PaletteRow`
(`rowOf`, the issue row's `IssueContent`) and draws the footer (`PaletteFooter`). It finds issues and lists
through Rust's `search::palette_query` and runs everything the menus offer
([ADR 0043](adr/0043-the-palette-runs-the-menus.md)). Burrow's look and wording win where they differ from
Taskboard's earlier own (36px rows, the `--fill-hover` highlight, `--shadow-popover`, the section captions, key
caps, no ↩ glyph on the highlighted row); `styles/palette.css` only adds the issue rows.

- A `--scrim` over the window; the 640px panel (16px radius) 110px from the top, rising in (Burrow's
  `--palette-*` metrics).
- Input row 56: search icon and the 17px field. It searches once typing pauses for 80 ms; the last results stay
  until the next arrive. "No results" once nothing matches; a bare prefix says what it searches instead.
- **Prefixes**, as in Daybook, narrow it to one kind when typed first: `>` Commands, `#` Issues, `/` Lists. The
  footer shows them as buttons (the active one is lit; clicking it again clears the field), and with nothing
  typed the palette lists them under "Narrow to" (↩ types the prefix). The field's placeholder names what the
  prefix searches.
- **Searches**, with nothing typed, above "Narrow to": *Recent Searches*, the last 10 typed searches that led to an
  issue, a list or a view, newest first (a clock; ↩ types it again, ⌘⌫ forgets it; kept in `ui_state.json` by
  `search_remember`), then *Saved Searches*, the filter lists whose only condition searches for text, as ⌘S saves
  them (`search/saved.rs`; a magnifier instead of their "Search: " prefix, and their Space; ↩ opens the list, ⌥↩
  or an ⌥-click types its text to change it first).
- Issues (8, with `#` 40): a whole key or a bare number first, then full-text hits (every word as a prefix; key
  and summary weigh most). Each row: status square (the row's icon), mono key (70), the summary with the match
  bold, "gone" for an issue no longer in Jira, the status pill at the end; a comment-only match adds "Matched in
  comment: “…”" under it (the row grows to two lines). The issue id is the row's `data-issue-id`.
- Filter lists (6; with `/` every list, also with nothing typed): Spaces and lists whose path holds every typed
  word ("web sprint" finds Website relaunch › Current sprint); Space tile and "Space › List". Then their views
  (`search/places.rs`), when a word is in the view's name: the view's tile and "Space › List › View", opened at
  that view.
- Commands (6 without a prefix, all with `>`): Open KEY in Jira (⌘↩, the highlighted issue, else the one highlighted last, else the first; the label follows ↑↓ through `onHighlight`) and Save “text” as a
  filter list (⌘S; a `text contains` list under the current Space or Everything, opened), then every enabled
  menu item (`menu_commands`), the current view's options (Group, Sort by, Subtasks, labels inline, wrapped
  titles: "This view") and its tabs (Open view, Rename, Icon and Color…, Duplicate, Delete: "Views"), and each
  Settings page (its groups are searched too). Ranked as in Daybook: the label starting with the text, a word of
  it, every word in label or menu, then letters in order. Each row has its menu or detail and its key (the
  rebound one) at the right; a checked option keeps its icon and shows a check at the row's end. `>` with
  nothing typed groups them under their menus.
- Keys: Burrow's ↑↓ (wrapping), ↩, esc or a press on the scrim; ⇥ does nothing, so the focus stays in the field.
  ↩ opens an issue in the full Issue view over its Space's view (its row selected), a list or a command; while
  the results for the typed text still load (or the search failed), ↩ waits for them and opens their first row,
  never a row of the text before, and ⌘↩ does nothing. Taskboard's own keys (`onKeyDown`): ⌘↩ or a ⌘-click
  opens the highlighted issue (else the one highlighted last, else the first) in Jira, ⌘C copies its key, ⌘S saves the search, ⌘R refreshes.
  Footer 38: the prefix buttons, then the keys of the highlighted row. The field's row ends in "N issues · M
  lists · K commands" (Burrow's `aside`), counting the rows shown; a kind without rows is left out.

## Bookmarks

Local only (`src-tauri/src/pins/`, `src/pins/`; the code calls them pins). Issues, comments, Spaces, filter lists
and views can be bookmarked; a filter list's bookmark puts it under Home.

- `PinButton` (the `Bookmark` icon) in the preview and Issue view headers ("Bookmark this issue") and on each
  comment (on hover) opens `PinPopover` (340px): "Keep bookmarked for" chips (Today, 2 days, 1 week, Until
  removed; the owner's default from Settings → Behavior preselected, Until removed unless changed; the chosen one
  `--button-primary-bg`), an optional one-line reason, Cancel and Bookmark; ↩ bookmarks. ⌥-click bookmarks at
  once with the default; a bookmarked target's button is amber and removes the bookmark on click.
- The row toolbar's Bookmark and P toggle the issue's bookmark (with the default duration) without the popover;
  the filter-list context menu has Add to Home / Remove from Home. A Space's or filter list's header has a
  `PinButton` right after the name (always shown, muted until bookmarked); a view tab's context menu has
  Bookmark View / Remove Bookmark (the default duration). The Bookmarks page lists a view as its tile and
  "Space / List › View", opened at that view.
- Removing a bookmark on the Bookmarks page keeps its row in place, grayed with "Removed" and no X, until the page
  is left ([Stable controls](#stable-controls)).
- Today ends at local midnight, 2 days at the end of tomorrow, 1 week seven midnights on. The page refreshes
  when the next bookmark runs out (`usePinExpiry`).
- A bookmarked comment shows the amber strip (`--pin-bg`, `--pin-text`): bookmark icon, the reason, the time left.
- The Bookmarks page (`PinnedView`, no tabs or toolbar): one card with the bookmarked issue (status square, key,
  summary), comment (author, excerpt, issue key) or list (Space / name), Reason and Time left; hover shows ×
  to remove the bookmark. "Recently removed" lists what ended in the last 7 days. The Home row counts the active
  bookmarks the page shows (`pins::TARGET_EXISTS`: not those whose issue, comment, list or view is gone). Time left refreshes every minute while the page is open and the window shows.
- **Own names and order.** Bookmarks keep the owner's order (`pin.position`; a new one goes last, bookmarking
  it again keeps its place): drag a row on the Bookmarks page to move it (`useDragReorder`, the drop line of the
  sidebar and the view tabs; `pin_move`). A row's context menu has Open, Rename Bookmark… (edited in place,
  `InlineText`; `pin_rename`), Use Original Name when it has its own, and Remove Bookmark. The own name shows
  wherever the bookmark does (`pinName`), a bookmarked list's Home row too; the item's own name is the tooltip.

## States

- **First sync** (`FirstSync` in `shell/SyncStatusView.tsx`): a 360px card on the content panel while the sync
  runs and the current Space hasn't finished its first full sync: "Loading your Jira issues", a line, a 6px
  bar ("About X of Y issues"), then each Space done (✓ on `--progress-done`, its count), loading (spinner,
  600 name, "page n") or waiting (dashed ring, muted); "You can already browse finished Spaces." Finished
  Spaces open their views meanwhile.
- **Loading a view** (`BodySkeleton`, at launch only, Taskboard's own for the view's row heights and columns; later the previous view stays until the next is ready):
  eight rows at the List's or Table's row height, or three Board columns of cards, with pulsing text bars (still
  under reduced motion). It fades in after 250 ms, so a quick load shows nothing.
- **Empty level** (`EmptyLevel`, List, Board and Table; Taskboard's own for its two-part title and several actions): the funnel tile and a title that says why in few words
  (`useEmptyReason`): "Nothing in <name> for you" when only Me mode empties it (the same query without Me has
  issues, `list_match_count`; "for <first name>" with the person chip), else "Nothing in <name> → <view>" when
  the view has its own conditions, else "Nothing in <name>". The suffix fades in once known; while the text or
  epic narrows too, Me's part can't be told apart and the title skips it. Below, "Looks like
  everything is done here." when anything narrows the view, else "No issues here yet."; no filter values in
  words. Then "Edit filter" on a filter list or a view with its own conditions (opens the toolbar's Filter), and
  one button per narrowing: "Clear search", "Clear Me Mode", "Show anyone". They wrap and
  stay centered.
- **Gone issue** (`GoneNotice`, preview and Issue view): the title struck through in `--text-muted`, the notice
  on `--notice-neutral-*` ("Deleted in Jira or you lost access. Last synced <day>. This is the cached copy."),
  Remove from cache (`issue_forget`, gone issues only) and Remove bookmark while bookmarked.

## Sync state and token banners

### Sync state

The status bar's last item (`SyncStatus`, `statusBar/syncWords.ts`; 26px, 7px radius, a 7px dot in `--sync-ok`,
`--sync-busy`, `--sync-offline` or `--sync-error-dot`, a refresh icon 13/2 that turns while a sync runs) says
"Synced 2 min ago" (counting on; "Synced at 14:02" later that day, then "yesterday at 09:12" and "on 3 Nov at
09:12"), "Syncing… 3 changes", "Offline · synced at 14:02" (the last sync that worked) on white, or "Sync paused ·
token" / "Sync failed" in red. It never cuts its text. Its tooltip names the reason and the time of the next try,
the last sync and the last full sync with date and seconds, and that a click syncs now (⌘R).

### Token banners

Under the content header (panel 4) a red banner says Jira rejected
the token (sync paused) with Update token, and an amber one warns 14 days before the token expires, with
Replace and × (dismissed for the rest of the day). Nothing blocks: the app keeps working from the cache.

## Issue view

`src/issue/IssueView.tsx`, shown in place of the view (the sidebar stays) by ↩ on a selected row, the preview's
Full view button or E (the selected issue's epic); esc goes back one step (an opened epic or child, then the
view with its place intact).

- Header 50: breadcrumb (Space tile and name / list or view / key and a copy-link button), **Find in this
  issue**, then the preview's issue actions (`issue/IssueActions.tsx`) led by previous and next in the view's order
  (also J/K): Mark as read or unread (I assigns to me or unassigns, without a button; the field grid's status pill
  opens the status menu, also D, Jira's own key), Bookmark (with bookmarks), Copy as Markdown, Open in Jira and Close
  (esc) at the right edge, which goes back one step.
  Previous and next step through the rows the view shows (not those in collapsed groups or subtrees), move the
  view's selection along, and keep the current issue on screen until the next one loads (the neighbors load
  ahead). An issue missing from the cache says so; any other failure shows Rust's reason.
- Find in this issue (`src/issue/find/`, ⌘F, the toolbar's `TextFilter` with a match count): every word of the
  text is a term, matched case-insensitively anywhere in the main column and Activity; matches in one line apart
  only by spaces are one match ("the checkout" for "checkout the"). They're painted with the CSS Custom
  Highlight API (`--find-match-*`, the current one `--find-current-*`) without touching the DOM. ↩ brings the
  current match into view, then steps to the next (⇧↩ back), wrapping; the count reads "2/7". It follows content
  that loads later and the next issue (J/K). WebKit paints highlights only on selectable text, so the columns turn
  selectable while a find is active. esc clears the field, then leaves it, then goes back.
- Main column: type badge · key · comment count (· attachment count, when there are any), and at its right end, while
  those changes are allowed, "+ Link issue" and "+ Add web link" (13px `--text-tertiary` text buttons, `--hover-bg` on
  hover; each grows its form open under its section), the 30/750 title, the field grid (Status, Assignee, Reporter (read only), Epic chip
  that opens the epic here, Release, Priority, Sprint, then the custom fields opted in for the Issue view that the issue
  fills, by name), the pull requests, links ("blocks", "is blocked by"; "Link issue" grows a one-line form under them: the key with
  the issue's own key as placeholder, "relates to", Cancel, Add), the description,
  then each rich text custom field with content (acceptance criteria, steps to reproduce) as its own section
  under its Jira name (`RichFields`; the preview shows them under its description too), Web links other than pull
  requests when there are any (`WebLinks`, also in the preview: a link icon, the title and the host; a row opens its
  address in the browser through `open_url`, only when it is https, otherwise it is plain text; no remote icon loads), and Child issues (epics) or Subtasks, when there are any:
  open first, done behind "Show N done"; "Open as list view" narrows the origin view to the epic (a removable
  chip in the toolbar, never saved). Last, Attachments when there are any (`Attachments`): a 16/700 heading over
  a two-column grid (gap 8) of tiles (h 44, r 9, `--hairline` border): a 28 × 28 badge with the extension in caps
  (`--fill-subtle`; "FILE" without one), the file name (13/500, ellipsis) and "1.2 MB · Marta Klein" (11, muted),
  then a 28 × 28 download button (`Download` icon, `--text-faint`, always in its slot; "Download and show in
  Finder"). A click or Space shows the file in Quick Look ([ADR 0035](adr/0035-attachments-preview-in-quick-look.md)):
  Rust downloads it first, while the badge spins and the meta line reads "Loading…"; a failure shows the error toast.
  The download button saves it to Downloads (a taken name gets " 2") and shows it in Finder
  ([ADR 0035](adr/0035-attachments-preview-in-quick-look.md)); a saved file carries macOS's download mark
  (`issues/download.rs` `quarantine`), so Gatekeeper checks an app or installer before it first opens. The context menu has Quick Look, Download,
  Save As… (the save panel as a sheet; "Saved …"), a separator, Open in Browser and Copy link ("Copied the link to
  …"); the last two only for an address on the connected https site (`open_url`). Names are plain text.
- The breadcrumb's Space and list are buttons that go there. Going to the place already shown (sidebar, tabs,
  breadcrumb) closes the Issue view and the preview (`useNavGo`).
- Pull requests (`issue/PullRequests.tsx`, [ADR 0061](adr/0061-pull-request-status-comes-from-the-gh-cli.md)):
  the web links that are GitHub pull requests or GitLab and Bitbucket merge or pull requests, one 32px row each in
  the field grid's label column ("Pull request", "Pull requests" on the first row), between the field grid and the
  links, with a hairline above and below (the links' top one). A row shows the state icon, the mono number (`#481`, the repository in the
  tooltip), the title (GitHub's, else the link's) and, once `gh` answers, fading in at its end: the checks
  (`CircleCheck`/`CircleX`/`CircleDashed` in `--pr-check-*` and "9/12", the tooltip in words), the review
  (Approved, Changes requested, Awaiting review; nothing when none is asked for) and a state pill (Open, Draft,
  Merged, Closed; 20 high, 10/700 caps, `--pr-{state}-bg/fg`). Without a status it says "No status" with the
  reason as its tooltip; GitLab and Bitbucket rows have none. A click opens the address like a web link. Rust keeps
  each status for 5 minutes (`pull_requests::FRESH_FOR`); opening the issue refreshes older ones, and while a pull
  request is open or a draft it refreshes again every 5 minutes (merged and closed ones don't change). The preview
  shows the same rows under a "Pull requests" heading, after its chips, with a hairline under them.
- Activity (400 wide by default, 300–720 by dragging its left edge or ←/→ on the focused edge, a double-click
  back to 400; Burrow's `Splitter`, saved in `ui_state.json` `activityWidth` for every issue; `--panel-subtle-bg`): All / Comments / Changes
  (⌥1 / ⌥2 / ⌥3, `commands/activityKeys.ts`; the choice is saved in `ui_state.json` `activityFilter` and every issue
  opens with it), comment cards and change lines (status
  changes as activity pills; a change line shows who changed what on its first line and from → to on a second, each line truncating instead of wrapping), newest first; the comment box is absent while changes to Jira, or comments, are off (`useJiraChange`). It is Burrow's `MarkdownEditor`: two lines tall when empty, it grows with the text up to 60% of the window, then scrolls inside; it snaps back after sending. The Markdown shows as typed (bold, italic, code, links) with its marks dimmed; ⌘B, ⌘I and ⌘K bold, italicize and link the selection; its hint reads "Markdown · @ mentions · ⌘↩ to send". `@` and a few letters open the
  matching team members under the caret (the editor's completion list in the menu's look); the focus stays in the
  field, ↑↓ move, ↩ inserts the name, esc hides the list. Opening an issue fetches its
  comments when the cached ones may be behind (`issue_sync_comments`). Change lines come from Jira's changelog
  ([ADR 0031](adr/0031-issue-history-comes-from-the-changelog-on-demand.md)) and the sync's own records: "<Author>
  changed priority Medium → High", "Changed description" for long text without values, other fields by their
  Jira name in lowercase. Selecting a row (List, Table) or opening an issue asks Rust to fetch the history and
  the web links (`refreshIssueExtras`; each at most every 5 minutes), so they are usually there by the time the
  issue opens. An open issue or preview asks again whenever a sync stores the issue (`useExtrasWhenStored`), so
  a refetch from Jira, which drops them, doesn't leave the pull requests and web links missing.
- Rich text is rendered by Rust from ADF ([ADR 0036](adr/0036-rich-text-renders-from-adf-not-renderedfields.md),
  [jira.md](jira.md#rich-text-adf)) and sanitized (`lib/jiraHtml.ts`,
  [ADR 0036](adr/0036-rich-text-renders-from-adf-not-renderedfields.md)): a `<site>/browse/<key>` link to an
  issue Taskboard holds opens it in the Issue view, on top of the one shown, or in a new tab on ⌘-click (`issue_at_link`, `useOpenIssueLink`);
  other links open in the browser, remote
  images and other attachments become chips, and only the renderer's `adf-*` class names and `jira-chip` survive.
  An image attached to the issue shows inline ([ADR 0042](adr/0042-inline-images-load-through-an-app-scheme.md),
  `InlineImage`): at most the content width, keeping its aspect ratio, radius 8 and a `--hairline` border; while
  it loads a `--fill-subtle` box of its size holds its place, and without an image it stays the chip
  "Attachment · name". It is loaded from Rust's `inline-image:` scheme ([ADR 0042](adr/0042-inline-images-load-through-an-app-scheme.md)) only once on screen (Issue view, preview, ⌥ Peek). A click shows it
  in Quick Look (cursor zoom-in); its context menu is the attachment tile's. The preview
  shows the same description and the latest three activity items.
- Rich text styles (`.jira-html` in `issue-view.css`): inline `code` and old `tt` as a mono chip on
  `--fill-subtle` (not inside `pre`), code blocks on `--fill-subtle`, struck text muted, quotes with a
  `--border-strong` bar, tables with `--border` lines and `--fill-subtle` headers, panels on the banner and status
  backgrounds by type, expands in a bordered box with a bold title, mentions in `--accent-text` at 600 (a mention of me also on an
  `--accent-soft-bg` chip), and status
  lozenges as small uppercase chips in the status and label colors.

**Remember my place:** each view keeps its opened and closed groups, scroll position and selected row (List and
Table, `views/list/useRowsPlace.ts`; the Board keeps its current card and scrolls back to it;
the scroll is written a moment after scrolling stops, every second while it goes on, and on leaving,
`views/useRememberedScroll.ts`; `state/slices/places.ts`, saved by Rust in `places.json` a moment after the
last change, every two seconds during steady changes and when the window hides, at most 200
views), also across restarts. The Me chip is saved with the view and the text filter is never saved
([below](#toolbar)); while the Issue view, the preview or the Peek is open over a view, its drafts and text stay.
The open preview is kept only across a restart and a switch between app tabs: going to another place in the
tab (a list, a bookmark, a view tab, back or forward, a palette or link jump) closes it, so neither the place
left nor the place reached shows one; the selected row stays (`usePreviewClosesOnLeave` in `shell/Window.tsx`).

## Text and controls never wrap

Buttons, tabs, chips, pills, column headers and table cells stay on one line (@burrow/ui's `base.css`, plus
`styles/base.css` for the chips); long text
truncates with an ellipsis. When space runs out the flexible element shrinks (the text filter, a title), never
a button. Only descriptions, comment bodies, bookmark reasons and empty-state text may wrap.

## Menus

Every context menu and every pop-up button (Group, "…", "+ View", the pickers in Space settings) is one in-app
menu ([ADR 0034](adr/0034-menus-are-drawn-in-the-page.md)); only the app's menu bar is native.
`openMenu(entries, at, label)` or, for a right-click, `openContextMenu(e, entries, label)` from @burrow/ui
asks for it; @burrow/ui's `MenuHost`, mounted once per window (`components/AppWindow.tsx`),
draws it with @burrow/ui's `menu.css`.

- **Look**: the popover panel (`--radius-lg`, `--border`, `--shadow-popover`, 6px padding), rising in. Rows
  `--menu-row-h` high, `--radius-sm`, `--text`; in a menu with choices a check column first (the current choice
  checked), then an optional 18px leading icon or tile, the label, an optional hint or key (`--text-muted`) and
  › for a submenu. The highlighted row is filled with the accent (`--menu-highlight`, @burrow/ui's default), a
  disabled one `--text-muted`, a destructive one (Delete, Stop tracking) `--danger-text`. A caption
  (`menu__caption`) starts a group, a hairline separates groups.
- **Placement** (@burrow/ui's `place`): a right-click's menu opens at the mouse, a button's under
  the button, a submenu beside its row; each flips to the other side when the window has no room and then
  shifts inside it, 6px from the edges.
- **Closing**: Escape, a press outside, a scroll, the window losing focus or a resize close it, and so does
  choosing a row. Focus goes back to where it was, unless the row moved it on (a rename field, a sheet). A
  second press on a menu's button closes it.
- **Keys**: ↑ ↓ (wrapping), Home and End move through the enabled rows, ↩ or Space runs one, typing a letter
  jumps to the next row starting with it; → opens a submenu (hovering does too), ← closes it. A menu opened
  from a button starts on its checked row, or its first without one. The command keys stay off while a menu has the focus.
- **Roles**: `menu` and `menuitem`; a choice is `menuitemradio` (`menuitemcheckbox` for an on/off one) with
  `aria-checked`; a caption's rows are a `group` named by it; disabled rows are `aria-disabled`.
- **Search**: a menu of many similar choices (the status and assignee menus) opens with a search field on top,
  focused (`openMenu(…, { search })`): typing narrows the rows to those containing the text (ignoring case, captions
  kept with their rows), the first match highlighted; ↑ ↓ move, ↩ runs the highlighted row, Esc closes. "No match
  for …" when nothing fits. The panel keeps the width it opened with.
- **Pop-up buttons** (@burrow/ui's `PopUpButton`) replace `<select>`: the current choice and a chevron
  (the filter's field and operator); its menu lists every choice with the current one checked, and the field
  menu of a long list gets a search field. The condition row sets their widths (`condition-row__field`,
  `condition-row__op`), so a choice never resizes them. Inside a
  popover, Escape and a press outside close the open menu first and leave the popover open (the menu layer joins
  @burrow/ui's overlay registry, which every sheet and popover consults).
- **Choices are inline**: a short set of choices is a captioned group with the current one checked (the view
  tab's Layout group), not a submenu; long ones (Sort by) stay a submenu.

## Tooltips

@burrow/ui's `TooltipHost`, mounted once per window, replaces the native tooltip: it takes any `title` over
as `data-tooltip` (an icon-only control keeps it as its `aria-label`) and shows a `--tooltip-bg` bubble below
the control (above when there's no room) after 450 ms, at once while moving between controls within 600 ms,
and on keyboard focus, as wide as its longest line up to 420px (line breaks in the `title` stay), centered
on the control but kept 8px inside the window. A press, a key, the wheel or leaving hides it. Text cut off with an ellipsis (or
clamped to fewer lines) shows its whole text the same way, before any `title` around it; so every label that
can be cut (titles, names, epic chips, breadcrumbs) uses `text-overflow: ellipsis`, never a bare clip.

A control whose action has a key ends its tooltip with that key as it is bound now, "Only my issues (⇧⌘M)":
`commands/useShortcuts.ts` (over @burrow/ui's `bindingOf` and `withKey`) reads the binding and follows
Settings → Shortcuts, so no tooltip spells a key itself. A command only the app menu runs (Settings, Close Tab,
Refresh) shows the menu's key: `commands/useMenuKeysInTooltips.ts` hands `menu_keys` to @burrow/ui's `setMenuKeys`
in the main window. A control that acts on something else than the key
does (a Space's "+" while another Space is open) leaves the key out.

## Motion

Nothing jumps from one state to another (@burrow/ui's `motion.css` holds the tokens and keyframes, `styles/motion.css`
Taskboard's own transitions). Tokens: `--motion-fast` 120ms (hover, press),
`--motion-base` 150ms (fades, chevrons, toggles, popover exit), `--motion-slow` 200ms (expand/collapse,
popover entry, a toast rising in), `--motion-highlight` 1200ms (an accent wash that fades out: `useFlash`, a found
Settings row), `--motion-pulse` 1400ms (a skeleton breathing), `--motion-spin` 900ms (a spinner's turn; 2.4s under
reduced motion), `--motion-delay` 250ms (the wait before a skeleton shows), `--ease-out`, `--ease-in-out`; no literal
durations elsewhere. Under `prefers-reduced-motion`
movement is instant and fades are short.

- Show and hide fade: popovers rise in and fade out (@burrow/ui's `usePresence` keeps them mounted for the
  exit, inert), chevrons fade in with their group.
- A view switch is instant: the next view's content replaces the last one in the same frame, and the toolbar
  takes the new view's state without glides or transitions (`useGlide`'s `scope`). The menu bar is updated in
  place (`menu::place`), rebuilt only when the level's views change.
- Hover gives a short response: a `--hover-bg` tint, a `--border-strong` border on outlined controls,
  `--row-hover-bg` on rows.
- Expand and collapse animate like the sidebar's Spaces (`components/Disclosure`, Taskboard's own, as it folds only the
  body while the head sits elsewhere): a List or Table group's rows
  keep their height and fade while the group's height opens or closes, so rows appear and vanish at its bottom
  edge and the groups below glide (`useGroupMotion` drives the openness, `groupReveal.ts` cuts the rows).
- Dragging an issue folds a List or Table the same way: every group glides to the same height while the dragged row
  stays where it is, and unfolds after; a Board's columns glide to the board's height and back
  ([writes.md](writes.md#drag-and-drop)).

## Toolbar

`src/shell/toolbar/`, 50 high under the tabs, one popover open at a time (@burrow/ui's `Popover` with `boundary=".content-panel"`:
under its button, Escape and a press outside close it, focus goes back to the button).

- **Group: Status** (30 high, `--border`, 8 radius): a [menu](#menus) of the groupings (Status, Space, Client,
  Assignee, Epic, Release, Priority, Due date, None) with Sort by ▸ (Updated, Created, Priority, Key, Due date,
  Summary, Status, Last view, Last interaction; Ascending, Descending). Saves to the view. Space and Client are offered only on Everything,
  where issues of several Spaces meet (elsewhere only while the view already groups by one).
- **Subtasks** (List and Table only, right after Columns; `SubtasksButton.tsx`): the subtask icon, labeled by
  the mode: icon only while hidden ("Subtasks: Hidden" to assistive tech, "Subtasks" as its tooltip), "Subtasks"
  in Hierarchy and "As items" in List, both in the active style. A [menu](#menus) captioned "Subtasks" offers
  Hide subtasks ("Matching issues only"), Show under parent ("Indented below their parent") and Show as items
  ("Separate rows, grouped on their own"), the current one checked; folded into the "…" menu it reads
  "Subtasks" with the mode as its hint. Saves to the view; the Board always hides
  subtasks and has no button.
- **Columns** ("Card fields" on a board): the *Columns for this view* popover (340 wide): a "Search fields" box
  (name, Jira id or hint; while it filters, the order can't be dragged), Jira fields (Status first: a text pill
  beside the row's own square), then "Custom fields · this project" with the field id as `cf_N`; a row per field
  with a drag handle (⋮⋮) to reorder and a 30 × 18 switch (`components/Toggle.tsx`). A long list scrolls. Each change saves to the view; "Use as Space default" sets
  the columns new views in the Space start with.
- **Filter** (badge: the filter list's own conditions plus the view's): the *Filter* popover (440 wide,
  right-aligned): "Show issues where" and the view's row count (`useViewTotal`, the number `ViewCount` shows: "N issues match" while
  a condition, Me, the person chip, the text or the epic narrows, "N issues" before any); inherited conditions locked on `--fill-subtle` with a lock,
  "from Space" or "this Space"; then two sections under small caps headings ([ADR 0038](adr/0038-filter-changes-are-drafts-until-the-view-is-saved.md)):
  "All views of this list" (the filter list's own conditions, only on a filter list) and "This view" (the
  view's own conditions; Everything, a Space and Bookmarks show only this one). Recently viewed starts with
  "This page": its Last view condition with the field fixed, only "in last (hours)" and "in last" (days) to pick,
  and no ×, its empty × slot keeping the value as wide as below; a change is saved at once
  (`list_set_window`), not drafted. Each holds conditions as
  field / operator / value selects (value pickers from the cache: in a Space only the statuses, types,
  priorities, epics and releases its issues use; dates, days, text) with × and its own
  "+ Add condition". Inside a Space the Project field isn't offered (`projectFixed`). Changes apply to the rows
  at once as drafts and are not saved ([ADR 0038](adr/0038-filter-changes-are-drafts-until-the-view-is-saved.md)):
  the footer says "Changes show until you leave this view.", and while something differs from what's saved "Not
  saved: Save View keeps it." with Save View as a link. The count follows the drafts at once, since they narrow the rows. On Everything and a Space "Save as filter list" turns the view's (drafted)
  conditions into a new list and opens it. A picked field's value opens a
  list with a search box and a checkbox per value (`ValuePicker`); every tick applies at once, and several values
  are stored as `in` / `not in` (shown as "is" / "is not"). Epics are listed as "key · title", so the search
  finds one by key. Issue ID and Parent ID take keys typed as a list ("NW-123, NW-124", `KeysInput`): the text
  applies on Enter or when the field loses focus, as Rust checked it (`filter_parse_keys`, uppercased, duplicates
  dropped); a word that isn't a key shows its error under the row. Issue ID offers only "is" / "is not"; with
  the view's subtasks on Hierarchy it shows the issue with everything under it.
- **Me** chip (`MeChip.tsx`, one pill in two halves; on: `--accent-soft-*` with the `--avatar-1` avatar) and
  **Filter this view** (`TextFilter.tsx` on @burrow/ui's `SearchField`, 190 wide, filters by key or summary as you type; esc clears it). A click on "Me" toggles
  Me mode ([ADR 0051](adr/0051-each-views-me-mode-has-its-own-rules.md)): the issues assigned to me, plus what
  the rules switched on add (a user field such as Reporter holds me, a comment mentions me, a subtask of one of my
  issues). The chevron (**Me Mode Options…**, `toolbar.meOptions`) opens the **Me popover** (`MePopover.tsx`):
  a switch per rule and *Applies to*. In a view's own Me mode the switches are a draft of that view, saved with
  it (`view.me_rules`, [ADR 0051](adr/0051-each-views-me-mode-has-its-own-rules.md)); while Me holds only through
  "All views" they change the app's set (`behaviour.meRules`, which a view starts from). *Applies to*: "Only this view" (the
  saved `view.only_mine`; a click changes it as a draft) or "All views" (`modes.json` `meEverywhere`: on in
  every view, a ring around the avatar, until Me is turned off). Its "Fields…" opens Settings → Behavior → Me
  Mode. The text is never saved.
- **Person** chip (`PersonChip.tsx`, beside Me, the same pill; a people icon and "Person", or the picked person's
  avatar and first name in the active style): a [menu](#menus) "Issues assigned to" with Anyone, me, and whoever
  has one of the issues the view shows before the chip narrows them (`view_people`: its list's and its own
  conditions, Me mode), by name. So it narrows on top of the filter: filter for five assignees and
  pick one, or filter out one and pick among the rest. It is a draft like Me: a pick shows Revert and Save View,
  and Save View keeps it with the view (`view.person`, `view_set_person`). Picking a person turns Me off; turning
  Me on clears the person. Folded into "…" it reads "Assigned to…".
- **Save View** (left of the Filter button, `SaveViewButton.tsx`, on `--accent` with `--text-on-accent`; pops in
  with a short fade and scale, instant under reduced motion) shows while the Me chip or any condition of either
  popover section differs from what the view and its list saved (`useViewDraft`). It saves the list's
  conditions (when changed), the view's and its Me chip, then the button goes. ⌘S and List → Save View run it
  (`view.save`); Revert View (`view.revert`, also the last row of the toolbar's "…" menu while there are drafts)
  drops the drafts. There is no other discard: going to another view tab, list or level drops the drafts, the
  text filter and an epic narrowing (`useDiscardDraftsOnLeave` in `shell/Window.tsx`); opening an issue (the
  Issue view, the preview, the Peek) and coming back, or switching windows, keeps them. The Filter badge counts
  the drafted conditions.
- When the bar is narrow, the text filter shrinks to 96 first; then Columns, Subtasks, Filter, Group and finally
  the Me and Person chips (together) move into a "…" menu (`fit.ts`, `useToolbarFit`), and come back as soon as they fit. Save View
  never moves; while it shows, it and the "…" button (holding Revert View) take their room first.

## Board view

`src/views/board/`, styled in `styles/board.css`. With changes to Jira on, cards drag like List rows: the card
stays in its column dimmed, a copy follows the pointer, every column reaches the board's height and every other
column is a drop zone with the action, in the column's color; the columns keep their width; List and Table rows drag
the same way ([writes.md](writes.md#drag-and-drop)).

- Columns scroll sideways (padding 6 20 20 24, gap 12), one per group of the view's Group by: per status in the
  Board order (also when ungrouped), else one per person, priority, epic, release, sprint, due bucket or Space as the List
  groups them, on the neutral To do tint with a gray pill holding the List's group mark (avatar, flag). An open column is
  300 wide, 12px radius, on its status tint (`--status-*-tint`), with the header pill, the count in
  `--status-*-count` and a collapse button; a collapsed one is a 48 × 300 strip with the header pill turned 90° (`status-pill--vertical`: the
  same 26px and padding, centered; owner, 2026-10-29) and the
  count, also turned 90° so a long number fits, and expands on click. Done starts collapsed; the choice is kept per view.
- Cards (gap 10, padding 12 14, 10px radius, `--card-border`, `--shadow-card`): the summary first (after the status square unless the columns are statuses or status types), 14/400 like
  the List's titles, always wrapped and never truncated, with the inline labels after it;
  then the epic chip and label chips (wrapping); then avatars, release chip, comment count, priority flag and,
  in the bottom-right corner, the mono key. Card fields (the
  Columns button reads "Card fields") choose epic, labels, assignee, release and priority. Hover never moves a card: it takes a `--border-strong` edge and
  `--shadow-hover`, and shows the row toolbar in the bottom-right corner over the key.
- A card opens the full Issue view (the mockup's behavior; List rows open the preview). A Board never shows the
  preview (`CurrentPeek`), whatever opened it.
- Each column virtualizes its cards (`BoardColumnCards`, measured heights), so a Space with thousands of
  issues mounts only the cards on screen; the keyboard's card scrolls into view.

## Table view

`src/views/table/`: the same rows as the list, every row 30 high (a group heading too: its 22px tab sits at
the row's bottom), with a sticky 34px header: Key, Summary (flexible, the status square right before the title, so it follows the indent), then the view's columns,
Status among them like any other. A sortable header (Key, Summary, Status, Priority, Due) sorts on click and
again flips the direction (`aria-sort`, ↑/↓); a 6px handle at each header's right edge resizes the column
(48–800), saved on the view. Grouped tables keep the list's group headers; the table scrolls sideways when the
columns are wider than the window. Groups open and close with the List's animation (`useGroupMotion`). Rows
never grow: inline labels after the summary fill what the title leaves and are cut at the cell's edge (the
title truncates only when the cell is narrower than the title), and the Labels cell keeps its chips on
one line that scrolls sideways inside the cell (an overlay scrollbar, [below](#scrollbars)). Subtasks show as in
the List: the caret, the indent, the glyph and the count chip sit in the Summary cell. In Hierarchy every row
leaves the caret's room before its title (`table-row--tree`), so titles line up whether a row has children or
not, and the Summary header lines up with them; each level indents one caret's room (23) further.
- **Edges**: rows and the header run from the panel's left edge to its right, so hover and selection reach both
  sides; a 24px inset inside each row (spacers) and every cell's 12px keep the text off the edges (the key at
  36). A group heading's tab starts where the keys do; its checkbox sits in the left inset over the rows' boxes, and
  its chevron (16 wide) between that and the tab.

## Tokens

Two palettes in `src/styles/palettes/` (`light.css`, `dark.css`), selected by `data-scheme` on `<html>`
and the accent by `data-accent` (`@burrow/ui`'s `applyRememberedAppearance`, the look last shown, before the first render in each window's `main.tsx`,
then `useAppearance` in `App.tsx` and `SettingsApp.tsx`; the main window passes the shown Space's own accent over
the app's): Settings → Appearance is Automatic (follows macOS, the default), Light or Dark (ADR 0073).
Every palette defines the same tokens; the dark one is designed (macOS dark grays, status fills kept, tints at
low strength), and both pass the same contrast checks.

| Group | Tokens | Light |
|---|---|---|
| Signature hue | `--app-hue` (Apple system blue, catalog `app-identity`); `--sidebar-bg` (the window frame and sidebar) and `--settings-nav-bg` (the Settings page list) mix it into their neutral surface in OKLCH, 6% in Light and 12% in Dark; nothing else takes it, the accent stays the owner's | `#007AFF` (Dark `#0A84FF`) |
| Surfaces | `--window-bg`, `--panel-bg`, `--panel-subtle-bg` (popover footers), `--fill-subtle` (key hints, tracks), `--fill-hover`, `--scrim` | `#EDEDEF`, white, `#FAFAFA`, `#F4F4F5`, `#E4E4E8`, black 38% |
| Text | `--text`, `--text-strong-body`, `--text-secondary`, `--text-tertiary`, `--text-muted`, `--text-faint` (decorative glyphs only), `--danger-text` (destructive menu rows), `--text-on-accent`, `--link`, `--link-hover` | zinc 900 → 400, white, blue 700, blue 900 |
| Lines | `--border` (controls, the tree guide), `--border-strong` (selects, dashed adds), `--hairline` (section edges), `--row-hairline` (between rows), `--card-border` | `#E4E4E7`, `#D4D4D8`, `#EDEDF0`, `#F1F1F3`, `#E9E9EC` |
| Accent | `--accent`, `--accent-text`, `--selection-bg`/`--selection-text`, `--accent-soft-bg`/`-border`/`-text`, `--button-primary-bg`/`-text`, `--spinner-track`, `--focus-ring`, `--focus-ring-color` (keyboard focus, accent 45%) | blue 600, blue 700, `#E3EBFD`, … |
| Changed | `--changed-bg`, `--changed-border` (new activity, changed related issues) | light blues |
| Status | `--status-{todo,progress,review,blocked,done}-{bg,fg,border,square,tint,count}`, `--status-todo-tab-{bg,fg}` | gray, blue, violet, red, green |
| Data | `--flag-*`, `--epic-{1..5}-{bg,fg}`, `--label-{1,2,neutral}-{bg,fg}`, `--avatar-{1..4}`, `--avatar-ring`, `--space-tile-{1..12}`, `--view-{list,board,table}` | |
| Messages | `--banner-{info,warn,error}-*`, `--notice-neutral-*`, `--pin-*`, `--pr-{open,draft,merged,closed}-{bg,fg}`, `--pr-check-{pass,fail,pending}`, `--sync-*`, `--progress-done` | |
| Shadows | `--shadow-{panel,popover,peek,raised,card,knob,group-card,hover,hover-toolbar}` | |
| Hover, list | `--hover-bg`, `--row-hover-bg`, `--list-bg` | `#F4F4F5`, `#FAFAFB`, `#F7F7F8` |
| Controls (contract) | `--control`, `--control-pressed`, `--control-shadow`, `--field`, `--field-line`, `--knob`, `--fill-pressed`, `--text-strong`, `--positive-text`, `--warning-text` | white, `#EBEBEB`, …, black 10%, black, `--sync-ok`, `--banner-warn-dot` |
| Accent hues | `--accent-hue-{orange,gold,red,magenta,purple,indigo,blue,teal,graphite}` and their `-text` shades, `--accent-system` | |

Every name of @burrow/ui's token contract (`PALETTE_TOKENS`) is defined in both palettes, which `colors.test.ts`
checks; Burrow's shared CSS reads only those ([ADR 0077](adr/0077-shared-code-comes-from-burrow.md)).

The mockup's near-duplicates are merged: the palette's own grays map to the zinc scale, the command palette's highlight is Burrow's
`--fill-hover`, the Merged pull request pill uses the Checkout epic's purple, the warning banner text uses the amber
`#92400E`. The accent is fixed blue; there is no accent or scheme choice. Hover fills (not in the mockup) use
`--fill-hover`.

## Type

The system font (`-apple-system`, SF Pro) at a 14px root; SF Mono for issue keys, versions and field ids. No
bundled fonts. Weights 400, 500, 600, 700, 750 (titles) and 800 (tile letters).

| Role | Size / weight | Used for |
|---|---|---|
| Issue title | 30 / 750 | Issue view heading |
| Preview title | 22 / 750 | preview heading, page headings |
| Space title | 19 / 700 | content header |
| Card title, palette field | 17 / 700, 17 / 400 | state cards, the palette's query |
| Section | 16 / 700 | Description, Attachments, Child issues, empty states |
| Body | 14 / 400 (600 when strong) | rows, summaries, sidebar rows |
| Control | 13 / 400 (600 when strong) | toolbar buttons, popover rows, buttons, banners, breadcrumbs |
| Meta | 12 / 400 (600 for headers) | counts, column headers, timestamps |
| Status pill | 12 / 700 caps, 0.03em (11 and 10 in smaller pills) | status pills |
| Key | mono 12 (11 on cards) | issue keys |
| Key in the header | mono 15 / 600 | the issue key in the Issue view's breadcrumbs and the preview's header |
| Chip, badge | 11 / 600–700 | counts badges |

## Metrics

Radii: 6 (tiles, chips, row hover), 7 (pills, small buttons, popover rows), 8 (sidebar rows, toolbar
buttons, group tabs), 9 (search), 7 (sidebar footer, status bar items), 10 (cards, list group cards), 12 (panel, popovers, board
columns), 16 (palette), 3 (status squares), 50% (avatars, dots). Heights: sidebar search and home rows 34, Space
rows 36, filter-list rows 32; view tabs 42, toolbar 50 (controls 30), group tab 30, list row 44, board column
300 wide.

## Scrollbars

None are styled: every scroller keeps macOS's overlay scrollbars, shown only while scrolling. Any
`::-webkit-scrollbar` rule would make WebKit draw a permanent one. Every box that scrolls carries @burrow/ui's
class in its markup: `scroller` (both directions, its own stacking context, so a nested scroller's bar never
stays behind while an outer box scrolls), `scroller--x` (sideways only: the Table's Labels cell) or
`scroller--bare` (no bar: the tab strip). No other selector sets `overflow: auto` or `scroll`; a stylesheet test
runs Burrow's `scrollRuleProblems` on every file. Where a block clips by default (`.popover`, `.hover-peek`), a
`.block.scroller` rule lets the scrolling one win; menus and modals portal to `<body>` for the same reason. A scroller sits below its
titlebar row, so its bar never reaches the window buttons.

## Overlays inside a window

Sheets, popovers, toasts and tooltips are @burrow/ui's (`Modal`, `Popover`, `Toasts`, `TooltipHost`); each window
mounts their hosts through `WindowRoot` (`components/AppWindow.tsx`). It gets no `focusFallback`: with the focus on
nothing, the issue list's keys work already. A failure goes through `state/requests.ts` (`attempt`, `showError`,
`reportUncaught`): an error toast with the message, and only its label and kind in the log and the usage log. Toasts (`--radius`, bottom right above the status bar) dismiss themselves
(success 2.5 s, info 4 s, errors 8 s, with an action 10 s; the time runs only while the window shows and nobody
reads it: pointer over the stack, focus inside or Details open), repeats
count up (`×3`); an error reads "Something went wrong" with Details. Uncaught errors toast with their message. A view whose rows fail to load says so in one ("Could not load this view";
`meta.failure` on a query in `queries/queryClient.ts`). Sheets (`Modal`, `--radius-lg`, 20px padding, over `--scrim`) take Esc
first, Tab cycles inside them, and closing returns the focus to where it was; a sheet closes by its
buttons or Esc, never by a stray click on the scrim (Burrow's default).
Everything that loses the owner's setup asks first in a `ConfirmSheet` (the page calls @burrow/ui's
`confirm({ title, text, action })` and `ConfirmHost` shows it): deleting a filter list
or a view, Stop tracking, Refetch from Jira. The question names what goes and what stays; Cancel and Esc keep it.

## Settings

A window of its own (about 880 × 720, at least 760 × 560) in the family's System Settings layout: @burrow/ui's
Settings kit (`SettingsWindow` and the page blocks, ADR 0017's layout); Burrow's look and wording win where they
differ from Taskboard's earlier own. The surfaces come from the palette's `--settings-*` tokens
(`--settings-nav-bg` and `--settings-group-fill` are set to `--settings-chrome` and `--settings-fill-quiet` in
`styles/settings.css`).

- **Page list** (190px): a drag strip for the window buttons and a search field that stay put, then rows under
  small group headings; the current page filled with the accent, gray while another window is in front. Only the
  list scrolls. ⌘F focuses the search (`settings.search` runs `focusSettingsSearch`).
- **Search** ([ADR 0071](adr/0071-the-settings-search-finds-every-row.md)): typing replaces the page list with one
  list of matching pages and rows, ranked like the palette; a row hit shows two lines, the page as listed and the
  row's title. ↩ or a click opens the page scrolled to the row and washes it once in the accent
  (`--motion-highlight`), again on every pick; Esc clears the search. Each page lists its rows in
  `components/settings/pages.tsx` (`settingsPages`, `rows`: the `anchor` of a `Group` or `Row`, its title as shown,
  `keywords`, `under`); `components/settings/searchIndex.test.tsx` runs @burrow/ui's `settingsIndexProblems` on
  every page and fails when an anchor and its entry drift apart. Rows that show data have no anchor.
- **No headline repeats the one above it**: a group that would repeat its page's title has no heading.
- **Page**: the title in the strip beside the window buttons, then groups 24px apart. A change applies at once
  (fields on blur or ↩); only small forms whose fields belong together (the Jira site, the scope query) save with
  their own Save button. Esc (unless a field, the search or a sheet takes it), ⌘W and the close button hide the
  window; it reopens on the page it showed. While another window is in front, switches, primary buttons and the
  page list's current row turn gray (`data-window-blurred`), as macOS does.
- **Blocks** are @burrow/ui's: `Group` (a 13px semibold heading over its inset group, 12px radius), `Row` (label
  and an optional description on the left, the control on the right, hairlines between rows), `Switch`,
  `SegmentedRow`, `SettingsFilter` (the filter at the top of a long list; Esc clears it first). A row with an open
  pop-up rises above the rows after it, so a picker's list is never covered.
- **Fields** are @burrow/ui's commit fields (`TextField`, `NumberField`, `DraftField`): they save on blur or ↩ through
  `onCommit`, which answers with nothing or the reason it refuses (Rust's message for the field, through
  `refusalOf` in `state/requests.ts`, from @burrow/ui's `createRequestHelpers`; another failure is also a toast). A refused value stays
  in the field with its reason in red under it; Esc brings the saved value back; numbers outside their bounds never
  reach Rust. Taskboard's own: the form parts in `components/settings/form.tsx` (`FormField`, a field that reports
  every keystroke for a Save button; `ControlRow`, a form's buttons and its result line; `FieldError`) and the date
  field of Connection → Token. A destructive action (`.btn--danger`) asks first in a sheet (@burrow/ui's
  `ConfirmSheet`, an `alertdialog` over `--scrim`). Other failures are error toasts.
- A page one level down (a Space) is a detail page, addressed `<page>/<detail>`, with the window's Back control in
  the strip.
- Pages in groups: **Jira** (what Taskboard reads, and how), then **Workspace** (how the owner works with it), then
  **System** (the app itself).
  - **Connection** (Jira; `components/settings/jira/`): *Jira site* (site URL, email, the API token as a password
    field that never shows a saved token, Classic or Scoped token kind, the cloud ID for Scoped; Save and
    Test Connection, with "Connected as …" or the error below), *Token* (the expiry date, Burrow's `DateField`, and how soon it
    runs out), *Token scopes* (`TokenScopesGroup`: every scope a scoped token needs, once each, with Required,
    Needed for changes or Optional and the capabilities that use it), *What Taskboard reads* (`ReadsGroup`: the
    reads, no control), *Changes* (Allow changes to Jira, then a switch per kind of change, dimmed while changes
    are off). Each read and change row ends with the token scope it needs as Jira names it (`read:jira-work`;
    monospaced, selectable), so all scopes live on this one page. The list comes from Rust (`jira_capabilities`),
    named by the requests the gateway sends.
  - **Privacy & Data** (`components/settings/privacy/`): *Jira data* (`StorageGroup`): "Nothing from Jira is written to
    disk", "Jira data in memory" with its size and Refetch from Jira (confirmed in a sheet), and Data with Show Data
    Folder (@burrow/ui's `DataFolderRow`).
  - **Projects**: Refresh after a successful test, "N of M tracked", a filter field (`SettingsFilter`; every word in
    the name or key, ignoring case) and a Track switch per project.
  - **Sync**: *Scope* (the effective JQL in a monospaced field; Validate, Save, Reset to Default), *Issue types*
    (Leave out: a `ValuePicker` of the cached issues' types plus those left out, "None" while empty; every tick
    saves; the left-out types vanish from lists, counts, search and the Filter's type values), *Intervals*
    (minutes in front and in the background, days to keep done issues) and *Synced* (the sync state line with
    Sync Now, one row per tracked project with its key, last full sync and "N issues · M open"; while an emptied
    cache refills, the last rows stay).
  - **Spaces** (Workspace; `SpacesPage`): the tracked Spaces in sidebar order, each a row with its tile, name, key and
    client and Move Up / Move Down buttons; clicking the row opens that Space's own page (Burrow's `useOpenSettings()`), the detail page `spaces/<projectId>` (`SpaceDetail` in
    `jira/SpacesPage.tsx` around `spaces/SpaceSettings`, ClickUp's Space settings; `spaces/<projectId>/<tab>` opens a
    tab, and the older `app:settings:space:<projectId>` still leads there), with the window's Back to the list. The
    sidebar menu's Space Settings… shows the same page in a sheet over the main window (`shell/SpaceSheet.tsx`,
    640 wide, scrolling inside, in the Settings window's look, without Back; Done or esc closes it); both edit
    the same settings. Under the header a segmented control picks one tab (General, Team, Statuses, Custom
    Fields; a link to a section opens its tab), and only that tab's groups show, fading in. *General*: its fields (`SpaceFields` in `components/SpaceEditor.tsx`): Name
    (empty uses the project's), Icon and color (the look editor; a Space always has a color) and Client (empty means internal), then the Space's own accent color (`SpaceAccent`, used while the Space is
    shown); under it *Layouts*: a switch per layout
    its views offer (one stays on), the default layout of new views and their grouping. *Statuses*: only the
    statuses this Space's issues are in, like Settings → Statuses, with "N issues" after the pill and Default (the
    app-wide style) in place of Automatic. *Custom fields* (`spaces/SpaceCustomFields`): the fields opted in
    under Settings → Custom fields in the same grid, with a box only where the app shows the field; unticking hides
    it in this Space (no column choice and no filter field, or not in the Issue view). None opted in: "No fields
    are shown. Pick fields in Settings → Custom fields." with Custom Fields…. Outside a Space a field drops out of
    the list only when every tracked Space hides it.
    *Team* (`spaces/SpaceTeam`): how many people are on the Space's team and how many have activity there, with
    Edit Team… (`app:settings:team`), then the team read-only: avatar and name by name, "(you)" on the connected
    account, as long as the team (its own tab, so the page scrolls).
    Each field saves on its own; a value Rust refuses stays with its reason under it. The header's tile opens `LookPopover`.
    "Track projects under Projects to get Spaces." when none is tracked. The sidebar's "Client label…" item
    opens `SpacePopover` (300px, 12px radius, `--shadow-popover`, at the top left of the content panel) with the
    Client field; Esc, Done or a click outside close it.
  - **Team** (`jira/TeamPage`): one grid of everyone with activity in a tracked Space (rows, by name, with a
    search field) against the tracked Spaces (columns in sidebar order: tile and key, the name as tooltip); a
    checkbox per cell puts the person on that Space's team (`space_set_member`). By default everyone ever assigned
    one of the Space's issues is on its team and nobody else; a box where the person has no activity is quieter
    until ticked, and its tooltip says why a box is on. The header row and the name column stay while the grid
    scrolls; rows keep their order while boxes are ticked. The team is who Assign to… and assignee drops offer, always
    after me: I can be picked in every Space, on its team or not.
  - **Statuses** (`jira/StatusesPage`, `StatusStyleGroups`): every status the tracked projects use, in a section
    per style it shows (Backlog, To do, In progress, In review, Blocked, Done, the style's square in the heading), with a search field; a
    row: the pill and a button (the style's square and "Automatic · X" or the style's name) with a menu of
    Automatic and the six styles, the chosen one checked. A status whose style changes glides into its new
    section (`useListGlide`); the menu closed with the click, so nothing under the cursor moved.
  - **Custom fields** (`jira/CustomFieldsPage`): every custom field of the site (name, Jira type in tertiary
    text, its Jira id in a "Field ID" column in mono, selectable; a search field that matches names and ids) against List (a column and filter choice) and Detail (the Issue view), in the Team grid
    (`SettingsMatrix`). A field without a box is hidden everywhere; rows keep their order while boxes are ticked.
  - **Behavior** (Workspace): *Behavior* (read delay, where a click opens issues, default bookmark duration),
    *Me Mode* (the Me popover's switches, plus "Add Field…" for a user field from `cache.field`,
    `me_user_fields`; a field rule can be removed).
  - **Notifications** (Workspace; `components/settings/notifications/NotificationsPage`, ADR 0068; every change
    saves at once, shown before Rust answers, `useSaveNotifications`): *Which issues* (`WhichIssuesGroup`): two radio
    rows, All issues in my Spaces or Only issues I'm involved in, then the involvement ticks (Assigned to me, Created
    by me, Named in a people field), always there and dimmed while all issues count, so picking a scope moves
    nothing. The people-field row lists the opted-in user fields ("Developer, Reviewer"), or, with none, "Opt in a
    user field under Custom fields to use it." with a link to that page. *Issue types*: one `ValuePicker` (a ticked
    type counts; the excluded ones are stored, so a new type counts) whose field sums up the choice (`typesSummary`:
    "All types", "All except Test, Test Execution", "Only Bug, Story", "3 types left out" past 40 characters).
    Last, a checkbox row Ignore changes made by automations (on by default, ADR 0069): an app account's changes and
    comments stay in the activity but never make an issue unread or notify, unless they are about you.
    *Notify me about* (`EventsGroup`): the changes against In app (unread, in the inbox) and macOS in one
    `SettingsMatrix`, under the headings About you (Mentions me, Assigns me, Unassigns me, Adds me to a people field;
    they always pass the filters) and On these issues (New comment, Moved to Done, Reopened, Other status change,
    Due date or priority changed, Issue created). Rows never move; a tick flips only its box.
  - **Appearance** (System): Mode (@burrow/ui's `AppearanceRow`: Automatic, Light or Dark) and the accent color
    (`AccentRow`, [ADR 0073](adr/0073-the-accent-follows-the-family-system-or-nine-hues.md): System, then orange,
    gold, red, magenta, purple, indigo, blue, teal, graphite from the palette's `--accent-hue-*`; selection, links
    and focus; a Space can choose its own, with Taskboard's `AccentPicker`, whose first swatch follows the app).
  - **Shortcuts** (@burrow/ui's `ShortcutsPage`, `components/settings/ShortcutsPage.tsx`): every page command and its
    key, rebindable, grouped by scope under the scope's label (In the Taskboard window, In issue lists and the Issue
    view, In the notifications inbox, In the Settings window), then In the menu with the app menu's fixed keys
    as key caps (`menu_keys`, the menu plan's `Plan::shortcuts()` that have a key, as Burrow's `MenuShortcut`; items the page lists as its own commands
    are left out); a filter field on top. A key another command holds is taken after the Reassign question, a key of a
    command only the menu has is refused on the row ("⌘R belongs to Refresh in the menu."), Reset shows only off the default; a banner
    above the page names keys two commands share. While a row records, the menu's keys rest (`pause_menu_keys`,
    Burrow's `MenuBar::pause_keys`: no accelerators, macOS's own items left out), so ⌘Q or a ⌘ key of the menu
    reaches the recorder.
  - **Status** (`components/settings/status/`, @burrow/ui's `DiagnosticsGroups`): `diagnostics_get` reports Burrow's `StatusGroup`s of
    rows, each a value and maybe a bus command as a button: *Jira* (site, account, API token and its expiry),
    *Sync* (state, tracked projects, last full sync, cached issues, "Jira data": in memory, with its size), *This Mac* (version, data and log folders
    with Show, the command-line tool's path) and, last because it is long, *Changes Sent to Jira* (the newest 50,
    refused ones in red, with Export…). Only ok, warning and error values carry an icon; info values have none.
    Every value is a button that copies it (`StatusValue`, "Copied Data folder"; a path copies in full,
    `StatusRow::path`): on hover or focus a clipboard icon takes the tone icon's place, or
    appears left of an info value, so it shows whenever a click would copy. It reads again when the window comes
    to the front and after a sync.
  - **About** (System, @burrow/ui's `AboutPage`): the app icon (`icon`, `src-tauri/icons/128x128.png`) and
    the name, then Version, Data (`DataFolderRow`) and Logs
    (`LogFolderRow`).

## Keys

The app is fully keyboard controllable, and every action is also a menu item (owner, 2026-10-29). App-level
actions are Rust commands ([ADR 0012](adr/0012-commands-live-in-rust.md)); what the page does is in the page's
registry, @burrow/ui's page commands (`registerPageCommands`, scopes and the commands in `src/commands/`), and the
menus reach it through the bus family `page:<id>`, which shows the main window and emits `page_command`
(`state/useAppEvents.ts` calls `runPageCommand`, which runs it when its key would; a notification's
`inbox.open` also runs over an open sheet, as it is `aboveOverlays`; any page command run closes an open @burrow/ui menu). Components offer
their actions while on screen with `usePageAction(id, run)` (`commands/pageActions.ts`), and their own menus
to the palette with `usePaletteMenu(id, menu)` (`palette/menus.ts`). Settings → Shortcuts
lists and rebinds the page's keys: a key another command holds is taken only after a Reassign sheet, a key of a
command only the menu has is refused, and Reset shows only while a key differs from its default
([ADR 0072](adr/0072-a-taken-key-is-reassigned-after-asking.md)); the menu shows the key the owner
chose for a page command, and none for one they cleared. There are no
global shortcuts. A command that is also a menu item has the item's wording as its title, so Shortcuts, the palette and
the menu name it alike. A key pressed while an input method composes text (Japanese, Chinese, accents) belongs to the
input method: the window's keys and every field's Return ignore it (`isComposing`). Keys are stored as
`Mod+Ctrl+Alt+Shift+Key` and shown as macOS writes them, modifiers in the order ⌃⌥⇧⌘ (⇧⌘K, ⌥↩, ⌘Space):
@burrow/ui's `parseBinding`, `formatBinding`, `chordOfEvent` and `chordLabel`. `keybindings.json` holds the overrides
through burrow-core's `KeybindingsStore` (`src-tauri/src/store/keybindings.rs`): a hand-edited file in any spelling
(`Cmd+Shift+Up`) loads, and the next change writes it back in the stored form. Whether the window may answer a
key at all (a text or recording field, a focused control, a held key, an open overlay) is its `keyVerdict`.

- **Menus** (`src-tauri/src/menu/`), in the Mac order: Taskboard, File, Edit, Go, List, Issue, View, Window, Help.
  File holds the core actions (New Filter List ⌘N, New View ⌘T; Refresh ⌘R, Full Sync ⇧⌘R; Refetch from Jira…,
  which opens Settings → Privacy & Data → Jira data to confirm; Close Tab or Window ⌘W). Go moves around (Command Palette ⌘K,
  Everything ⇧⌘E, Recently Viewed ⌘Y, Bookmarks ⇧⌘P, Notifications ⇧⌘U, Back ⌘[, Forward ⌘], Previous/Next Space ⌥⌘↑/↓, Previous/Next List ⌥⌘[/] (within the
  Space, or among the levels outside the Spaces, wrapping), Previous/Next View ⌃⇧⇥/⌃⇥, then the level's views by
  name with ⌘1–⌘9, the shown one checked). List acts on the shown issues (Group and Sort… ⌥⌘G, Columns… ⌥⌘C, Edit
  Filter… ⌥⌘F, Only My Issues ⇧⌘M, Me Mode Options…, Filter This View ⌘F, Save View ⌘S, Revert View; last, as
  it is rare: Show as List / Board / Table ⌃⌘1–3, the shown layout checked). The menus follow the place
  (`NavStore::on_move`): `menu::refresh` plans the table for the place and Burrow's `MenuBar` updates the
  items in place, building the bar again only when the level's views change. Issue acts on the selected one
  (Open, Open in New Tab ⇧⌘↩, Open or Close Preview, Open Epic, Open in Jira ⌘↩, Copy Key, Copy Link ⇧⌘C, Copy Taskboard Link, Add or Remove Bookmark, Mark as Read or Unread,
  Assign to Me or Unassign, Change Status…, Assign To…, Change Priority…, Rename… F2, Comment… (C), Link Issue… (L),
  Add Web Link… (⇧L); the letters are the page's keys, not the menu's).
  View is the window's appearance only (Toggle Sidebar ⌘\, Show Bookmarks Bar ⇧⌘B, Enter Full Screen; the debug build's Reload ⌥⌘R),
  never what the page shows. Window holds the tabs ([Window → Tabs](#window)). Help has Open Log Folder and Show Data Folder. Plain-letter keys stay off menu
  items so they never take a typed letter; Copy Key has no ⌘C there because Edit → Copy owns it.
- Bare keys never fire in text fields; there only ⌘ and ⌃ combinations and Escape do (not ⌘↩, ⌘A, ⌘C and Escape of
  the issue keys and Settings, which are `skipInText`).
- Scopes (`commands/index.ts`): `main` is the Taskboard window, off while the command palette is open (it takes
  every key); `issues` (the issue keys) and `inbox` lie in it and never apply at once, so they share J, K, ↩ and
  Escape; `settings` is the Settings window. A command with ⌘, ⌃ or ⌥ in its default key also runs above a sheet
  or popover (`aboveOverlays`); a bare key never changes what is behind one, and Escape is the overlay's own, so
  in an open menu it closes only the menu. The same holds for a menu item's page command. Nothing repeats while
  held.
- Escape closes the topmost overlay only: a menu before the popover or sheet under it, the command palette
  before a sheet under it, the newest of stacked sheets first (@burrow/ui's overlay registry; the palette,
  menus, the condition value picker, the inbox and the Space popover join it).
- ↩ and Space on a focused button, link or checkbox activate it. `Tab` moves focus (sidebar, tabs, toolbar, content).
- A command has one binding; ⌘1–⌘9 open the nth view tab.
- **Issues** (`commands/issueKeys.ts`, registered by the shown List, Table, Board or Issue view; the List and the Table share `views/list/useRowKeys.ts`): J or ↓ and K or ↑
  move (on the Board through a column's cards, ← and → to the neighboring column; in a List or Table ← and → close and
  open the row's group; in Hierarchy ←/→ on a row with children collapse or expand its subtree first, at any
  level, and ← on a nested row selects its parent), Space opens or closes the preview (the Board opens the Issue view), ↩ opens the Issue
  view, E the epic, P adds or removes a bookmark (default duration), M marks read or unread, ⌘C copies the key (only with no text
  field focused and no text selected), ⇧⌘C the URL, ⌘↩ opens it in Jira, esc closes the preview or goes back.
  ⌘A and ⇧J/⇧K pick issues, esc drops the picks before it closes the preview ([Picking issues](#picking-issues)).
- **A click on an issue key copies it** ("Copied NW-1042", `components/issue/CopyKey.tsx`): in List and Table rows,
  on Board cards, in Bookmarks, in the Issue view's header and title line, the preview's header and related, child
  and subtask rows. The click and a double-click stop at the key, so the row or card neither selects nor opens;
  the key shows a pointer, a `--hover-bg` tint and `--accent-text` on hover, and "Click to copy" as its tooltip.
  The ⌥ hover Peek takes no clicks and the palette's rows open on a click, so their keys don't copy.
- `app:settings:<page>` opens Settings at a page or section (Settings → Projects is `app:settings:projects`).

## Palette checks

`src/styles/colors.test.ts` keeps color literals inside `src/styles/palettes/` and every palette on the same
token set; `src/styles/contrast.test.ts` checks text tokens on their surfaces (4.5:1 body, 3:1 meta and large
text) and pill text on pill fills. With a dark palette, `scripts/dev/screenshot-looks.sh <dir>` captures the
window in the current macOS mode; switch the system appearance and run it again.
