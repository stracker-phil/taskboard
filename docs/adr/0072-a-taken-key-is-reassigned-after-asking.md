# 0072. A taken key is reassigned after asking; the menu shows the owner's keys

## Status

Accepted (2026-11-12), updated (2026-12-22: one edit per change; the menu follows a rebound key). Inherited from the family catalog (keyboard-first; reference: Launcher ADRs 0032 and 0045).

## Context

Settings → Shortcuts saved any recorded key and then listed the clash below the list ("⌘⇧M is used by both …"),
so a command could silently lose the key it had, and the owner had to find and fix the other one. Reset showed
for every override, even one equal to the default. The menu bar's keys are fixed and listed for reference.

## Decision

- One binding per command where both work: recording a key (or resetting to a default) that another command holds
  asks first in a sheet ("⌘⇧M is used by “Only My Issues”. Reassign it to “…”?"). Reassign moves it in one save,
  leaving the other command without a key; Cancel keeps both (@burrow/ui's `bindingHolders`).
- Each change reaches Rust as one edit (`keybinding_edit`), applied to the stored keys in one write, so two
  windows never overwrite each other's changes.
- A menu item of a page command shows and carries the key the owner chose (`menu/keys.rs`, Burrow's
  `MenuBar::with_keys`); without one it has none, and its old key is free.
- The key of a command only the menu has (Settings, Quit, Refresh…) is refused with a message; those keys can't be
  taken or changed.
- Reset shows only while a command's key differs from its default; recording the default removes the override.
- Rejected (owner, 2026-12-22): menu keys that stay fixed, as decided on 2026-11-12; the old key kept working and
  the menu showed a key the owner had changed.
- Rejected: saving and warning afterwards (the clash outlives the moment it was made); refusing a taken key (the
  owner has to unbind the other command first).

## Consequences

- No new conflicts can be stored; the conflict list remains for files from before.
