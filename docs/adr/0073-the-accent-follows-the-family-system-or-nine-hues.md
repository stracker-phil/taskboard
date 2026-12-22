# 0073. Appearance is Automatic, Light or Dark, one palette each, with an accent: System or nine hues

## Status

Accepted (2026-11-12). Inherited from the family catalog (appearance, option "one palette each, plus an accent";
reference: Launcher ADR 0042; and `app-identity` for the signature hue).
2026-12-03: folded in 0009 and 0028 (appearance modes and palettes).

## Context

Taskboard's mockup has one look, a light sidebar and content, and the spec asks for a dark mode. Daybook offers
three looks per macOS mode, built from separate sidebar and content palettes; four palettes and per-mode looks
would be machinery without a second look to choose. Taskboard gained an accent choice from nine hues of its own,
blue by default; the sibling apps offer System (the macOS accent color) and the same nine family hues, and fill
the current Settings page with the accent.

## Decision

- **Two palettes**, `src/styles/palettes/light.css` and `dark.css`, each defining every token for the whole
  window (sidebar, content, Settings). The dark one is designed for dark (macOS dark grays, readable status
  fills, low-strength tints), not inverted. Tests keep the token sets equal and check contrast in both.
- **`settings.appearance`** is `system` (the default), `light` or `dark`, changed by `appearance_set`; Settings →
  Appearance shows it as Automatic / Light / Dark. `@burrow/ui`'s `applyRememberedAppearance` sets `data-scheme` and
  `data-accent` on `<html>` before the first render, from the look last shown (`localStorage`; the app's accent, never
  a Space's), then `useAppearance` follows the setting and, on Automatic, macOS.
- **`settings.accent`** is `system` (the default) or one of the family's hues: orange, gold, red, magenta, purple,
  indigo, blue, teal, graphite (`look::Accent`), changed by `accent_set`, set as `data-accent`. System is the macOS
  accent color (`AccentColor`); each palette defines every hue and the shade it uses as text.
- A Space can choose its own accent from the same set, shown while that Space is (Taskboard's addition).
- Stored values of the earlier hues read as their nearest one: pink as magenta, yellow as gold, green as teal; an
  unknown value reads as System.
- The current Settings page is filled with the accent; gray while another window is in front.
- **Signature hue** (2026-12-15, catalog `app-identity`): Taskboard's hue is blue (`--app-hue`, Apple system
  blue). The window frame with the sidebar (`--sidebar-bg`) and the Settings page list (`--settings-nav-bg`) are
  mixed toward it in OKLCH, 6% in Light and 12% in Dark, so Taskboard reads as itself beside its siblings. Nothing
  else takes the hue; the accent stays the owner's choice.
- Rejected: a scheme per macOS mode from three looks and four palettes (Daybook's; one look in the mockup, no
  second to choose); no accent choice, the mockup's blue only (the owner uses the accent); Taskboard's own hues
  (the apps would differ for no reason); following the macOS accent only.

## Consequences

- A look different from the mockup would need a new palette and an Appearance option.
- Both windows repaint from `settings_changed`; the release and debug builds share the behavior.
- Owners who had blue keep blue; a new install follows macOS.
- `contrast.test.ts` checks the nine hues; System's text shade is clamped in lightness in each palette, since its
  value is known only at runtime.
