import { bindingHolders, bindingOf, formatBinding, listPageCommands, parseBinding, type PageCommand } from "@burrow/ui";

/** A page command of Taskboard: every one names the window part it works in. */
export type Command = PageCommand & { scope: string };

export type Overrides = Record<string, string | null>;

export interface Conflict {
  binding: string;
  a: PageCommand;
  b: PageCommand;
}

/** `shift+mod+k` → `Mod+Shift+K`, the form bindings are stored and compared in; null for an unreadable one. */
function storedForm(binding: string): string | null {
  const chord = parseBinding(binding);
  return chord ? formatBinding(chord) : null;
}

/** `custom` with `command` on `binding` (none for null) and `from` left without a key, as one change. A binding
 *  equal to the command's default drops its override, so Reset shows only while a key differs from the default. */
export function withBinding(custom: Overrides, command: PageCommand, binding: string | null, from: PageCommand[] = []): Overrides {
  const next: Overrides = { ...custom };
  for (const other of from) next[other.id] = null;
  const fallback = command.defaultBinding ? storedForm(command.defaultBinding) : null;
  const key = binding === null ? null : storedForm(binding);
  if (key === fallback) delete next[command.id];
  else next[command.id] = key;
  return next;
}

/** Pairs of commands that share a binding in overlapping scopes (in `custom`, else the saved keys); the Shortcuts
 *  page warns about them. */
export function conflicts(custom?: Overrides): Conflict[] {
  const list = listPageCommands();
  return list.flatMap((a, i) => {
    const binding = bindingOf(a.id, custom);
    if (!binding) return [];
    return bindingHolders(a.id, binding, custom)
      .filter((b) => list.indexOf(b) > i)
      .map((b) => ({ binding, a, b }));
  });
}
