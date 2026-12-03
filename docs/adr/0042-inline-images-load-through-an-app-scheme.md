# 0042. Inline images come from issue attachments through an app scheme

## Status

Accepted (2026-10-30). Owner's bug report ("Rich text content does not display inline images"), then a
performance cleanup.
2026-12-03: folded in 0039 (matching to attachments, first answered as `data:` URLs).

## Context

A screenshot pasted into a description or a comment showed as a text chip. In ADF the image is a `media` node
(in `mediaSingle`, `mediaGroup`, or inline as `mediaInline`) whose `id` is a Media Services file id, a host the
app never calls. The file itself is one of the issue's attachments, which Rust already downloads for Quick Look
from the Jira site ([ADR 0035](0035-attachments-preview-in-quick-look.md)). The webview loads nothing remote.

## Decision

- **The file name is the link.** A media node's name (`attrs.alt`, else `name`, else `__fileName`) is matched
  against the same issue's attachments (`adf::Media`, `adf/media.rs`): of several with that name, the newest
  created at or before the comment wins, else the newest. Only a PNG, JPEG, GIF or WebP (never SVG) with a numeric
  id matches. Unmatched media, other files and `external` media stay chips.
- **Rust writes a placeholder, never an address**: `<img data-attachment-id alt width height>`, sized from the
  media node. The sanitizer keeps only that `img`; any other becomes a chip.
- **An asynchronous URI scheme serves the file.** The app registers `inline-image:` (`issues::commands::inline_image`);
  `InlineImage` sets `src` to `inline-image://localhost/<issue id>/<attachment id>` (`api.inlineImageUrl`), both
  digits. The handler (`issues::attachment_image`) answers only for an attachment of that issue, a raster type, at
  most 10 MB (`MAX_INLINE_IMAGE_BYTES`), bytes that match the declared type; it reads Quick Look's cached file
  asynchronously or downloads it through the gateway (one download per file, a temporary file renamed into
  place). The answer carries the type and `no-store`; anything else is a 404 or 500 and the page shows the chip.
- **The page shows** a neutral box of the image's size while loading, the image (at most the content width) when
  it arrives, the chip when there is none; a click opens Quick Look. An image is asked for only once on screen
  (IntersectionObserver).
- **The CSP** is `img-src 'self' data: inline-image:`. The scheme exists only in the app's own webview, so the
  debug build uses the same name.
- Rejected: base64 `data:` URLs over IPC with a memory of the last answers (the first version; a 10 MB image became
  a 13 MB string copied per answer and kept in the page's cache); Media Services (another host and token flow);
  the attachment address in the webview (remote content, the owner's cookie); `convertFileSrc` with the asset
  protocol (opens the cache folder to any path the page names, skips the checks); matching by Media Services id
  (Jira's attachment JSON doesn't carry it).

## Consequences

- Images show where they were written, offline once fetched in a run; one renamed after attaching, or attached to
  another issue, stays a chip.
- An image costs its bytes once in Rust per load and once in the webview; the IPC carries none.
- The cache folder also fills from reading rich text, still cleared when the app starts and quits.
