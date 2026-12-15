# 0050. Tabs in the main window, owned by Rust's NavStore

## Status

Accepted (2026-11-02), updated 2026-12-04: ⌘-click opens every in-app link in a new tab, not only sidebar rows,
view tabs and bookmarks. Owner's request. The tab strip is a top bar beside the bookmarks bar
([ADR 0047](0047-the-bookmarks-bar-is-an-opt-in-top-bar.md)), shown only while two or more tabs are open.

## Context

The owner wants several places open at once ("open view in new tab", "open issue in new tab"), as in a browser,
without a second window. The window's place is Rust's (`NavStore`, `nav.json`); menus, the command line, links and
Unread's read-here follow it.

## Decision

- **Rust owns the tabs.** `nav.json` keeps the open tabs (`tabs`, `active_tab`) beside the place; the place stays the
  active tab's, so everything that follows the place follows the active tab without a change. A file from before
  tabs is one tab. Closed tabs' places are kept (the last 10) for Reopen Closed Tab.
- **One tab looks like no tabs.** The strip shows from the second tab, in a slot that grows from 0 so the panel
  glides, in the bookmarks bar's look.
- **Per tab:** the place, the Issue view and its stack (parked by the page when the tab is left, brought back when
  it is shown, before the frame paints), and the drafts and text filter of the view it shows (kept for every open
  tab's view). A view's scroll, selection and preview stay per view: two tabs on one view share them.
- **Keys follow the Mac.** ⌘⇧T New Tab (⌘T stays New View), ⌘⇧[ / ⌘⇧] Previous / Next Tab (⌃⇥ stays the
  view tabs'), ⌘⌥T Reopen Closed Tab, all in the Go menu. ⌘W closes the active tab while there are more than one,
  else hides the window ([ADR 0016](0016-closing-the-window-keeps-the-app-running.md)).
- **Opening:** "Open in New Tab" in the menus of Spaces, filter lists, Home rows, view tabs and list or view
  bookmarks.
- **One rule for every in-app link:** a ⌘-click opens it in a new tab behind the shown one, ⇧⌘-click opens the tab
  and shows it, a plain click opens it in place; a ⌘-click never also runs the plain action. One function answers
  it (`shell/openInTab.ts` `openTarget`), and the openers take its answer (`useOpenPlace`, `useOpenInTab`,
  `useOpenIssue`, `useOpenIssueLink`). An issue's tab opens at the view it would have opened over, its Issue view
  shown. The links it covers:
  - sidebar: Space rows, filter lists, Home rows;
  - view tabs; the bookmarks bar and the Bookmarks page (lists, views, issues and comments);
  - the header's Space crumb, the Issue view's Space and view crumbs;
  - in the Issue view: linked issues, child issues and subtasks, the epic, "Open as list view" (the epic's
    narrowing is the view's, so it shows in both tabs);
  - issue keys and issue links inside Jira's text: descriptions, comments and rich fields, in the Issue view, the
    preview and the ⌥-hover card;
  - the preview's Full view and All activity;
  - an inbox row (⌘↩ stays: a new tab, shown);
  - the palette's lists, views and saved searches (an issue's ⌘-click and ⌘↩ stay Open in Jira).
  ⌘-click on rows and cards keeps picking issues; a ⌘ double-click opens the issue in a tab (behind; ⇧⌘ shows
  it). Middle-click is not a link click: on a tab it closes it, elsewhere it does nothing.

## Consequences

- The command line's `open` and `go` and links move the active tab; `-n`/`--new-tab` (links: `?newTab=1`) opens a
  new tab there instead.
- Each tab also keeps the issue its preview shows, as the page reports it (`nav_set_preview`, cleared when the
  tab moves), so `taskboard current` names what every tab shows; the Issue view's issue wins.
- Switching tabs counts as moving: Unread's read-here starts over, as it does on any move.
