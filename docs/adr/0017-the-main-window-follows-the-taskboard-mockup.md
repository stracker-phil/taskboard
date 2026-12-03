# 0017. The main window follows the Taskboard mockup; the rest of the look is the family's native one

## Status

Accepted (2026-10-28).
2026-12-03: folded in 0010 (the native macOS look inherited from Daybook).

## Context

The owner designed Taskboard's main window as a mockup in the style of ClickUp: a light gray sidebar, a white
content panel inset into the window, 14px body text, filled status pills and colored tiles. The spec says to
build it pixel-close and not to redesign it. The family's look (Daybook ADR 0011, TimeTracker ADR 0024: 13px
System Settings type, inset groups, overlay scrollbars, a calm Settings window) came out of TimeTracker's cards,
filled web buttons and repeated toolbars, and still fits everything the mockup doesn't draw.

## Decision

- **The main window is built to the mockup**: tokens, type scale and metrics are in `docs/ux.md`. Colors come
  only from palette files ([ADR 0007](0007-color-palettes.md)), one per appearance
  ([ADR 0073](0073-the-accent-follows-the-family-system-or-nine-hues.md)). Backgrounds are solid; no window
  vibrancy.
- **Type:** the system font (SF Pro through `-apple-system`), tabular figures; mono (SF Mono) only for machine
  text such as paths, URLs, ids and commands. No bundled fonts.
- **Window chrome:** the overlay title bar (`titleBarStyle: Overlay`) with the native traffic lights inside the
  sidebar; empty chrome drags the window.
- **Scrollbars:** none styled; every scroller keeps macOS's overlay scrollbars, shown only while scrolling.
- **Controls:** AppKit metrics and looks where the mockup is silent; the accent marks interactive things only
  (keys, links, focus, selection); a sheet's default button is the only accent-filled button.
- **Settings** is a window of its own in the System Settings layout: a searchable page list, pages of inset
  groups, every change applies at once; it draws its colors from the same palette.
- Rejected: Daybook's look for the main window too (13px type, inset groups, three schemes; not the owner's
  design); a web look with outlined cards and filled buttons (left by TimeTracker for a reason).

## Consequences

- `docs/ux.md` holds the token and control spec; the contrast and token-set tests run per palette
  (`src/styles/colors.test.ts`, `contrast.test.ts`).
- No `::-webkit-scrollbar` rule anywhere: one would make WebKit draw a permanent scrollbar.
- Feature UIs reuse the shared controls before adding new ones.
