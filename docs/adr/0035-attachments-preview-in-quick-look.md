# 0035. Attachments preview in Quick Look and download to the owner's folders on request

## Status

Accepted (2026-10-29). Owner's request; overrides the spec's "no attachments preview".
2026-12-03: folded in 0075 (Download and Save As…, 2026-11-16).

## Context

The Issue view lists an issue's attachments. Opening one in the browser leaves the app, needs the owner's Jira
session there and turns a glance at a screenshot into a tab to close. The webview loads nothing remote
([ADR 0036](0036-rich-text-renders-from-adf-not-renderedfields.md)), and drawing PDFs, images and other formats in
the page would mean a viewer per format. Quick Look gives a zip or a Word document only a summary, though, and its
copy is cleared at launch and quit; a file downloaded by hand from Jira's web page lands in Downloads too.

## Decision

- **Quick Look shows the file** (a click on the tile). `quicklook.rs` opens the system's `QLPreviewPanel`
  in-process, on the main thread, with a data source that returns the one file URL.
- **Rust downloads it from the site, through the gateway**: `GET attachment/content/{id}?redirect=false`, one more
  allowlisted read ([ADR 0025](0025-all-jira-traffic-goes-through-one-allowlisted-gateway.md)); the site serves
  the bytes itself, so the no-redirect client and the host list stay. Any format, capped at 50 MB
  (`MAX_ATTACHMENT_BYTES`, by `Content-Length` and while reading).
- **A cache folder that lives only while the app runs**: `<app cache>/attachments/<attachment id>/<safe name>`
  (`issues::preview`); the id must be digits, the name loses separators, control characters, `..` and leading
  dots. A file there with the size Jira lists is reused. The folder is removed at start and quit.
- **Download** (the tile's button and menu) copies the cache copy into Downloads under its safe name, or the first
  free "name 2.ext" (`issues::download::save_new`, claiming the name and writing in one step), and reveals it in
  Finder. **Save As…** (menu) opens the save panel as a sheet, starting in Downloads (`save_to`; cancel saves
  nothing). Taskboard neither records nor deletes these files: they are the owner's, like any download.
- **Dependencies:** `objc2`, `objc2-foundation`, `objc2-app-kit`, `objc2-quick-look-ui` (macOS only);
  `tauri-plugin-dialog` for the save panel, called from Rust only. "Open in Browser" stays in the tile's menu.
- Rejected: a viewer in the page (one renderer per format, remote content); `qlmanage -p` (a separate process and
  window); downloading every preview to Downloads (leaves files behind); showing the cache copy in Finder (a
  hidden folder whose file disappears at quit); only Save As… (a panel for the common case).

## Consequences

- Attachment bytes reach the Mac in the cache folder while the app runs, and in the owner's folders only on the
  owner's click, one file at a time.
- The Quick Look bridge is unsafe FFI and can't be unit-tested; it stays a thin file with no logic.
- A file over 50 MB neither previews nor downloads; the browser still opens it.
