import { bindingHolders, bindingOf, listPageCommands, type PageCommand } from "@burrow/ui";

/** A page command of Taskboard: every one names the window part it works in. */
export type Command = PageCommand & { scope: string };

export type Overrides = Record<string, string | null>;

export interface Conflict {
  binding: string;
  a: PageCommand;
  b: PageCommand;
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
