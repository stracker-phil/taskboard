import { formatBinding, matchesBinding, parseBinding, type KeyLike } from "@burrow/ui";
import { isAncestor, scopeDef, shadowsAncestor, specificity } from "./scopes";

export type Scope = string;

export interface Command {
  id: string;
  title: string;
  scope: Scope;
  defaultBinding?: string;
  /** Enabled-state check; disabled commands neither fire nor show in the palette. */
  when?: () => boolean;
  /** The Rust bus command it runs, which a menu item runs too; the palette lists the two once, with this key. */
  bus?: string;
  run: () => void | Promise<void>;
}

export type Overrides = Record<string, string | null>;

const commands = new Map<string, Command>();
let overrides: Overrides = {};
/** Bumped whenever a binding may have changed, for `useShortcuts`. */
let bindingsVersion = 0;
const bindingListeners = new Set<() => void>();

function bindingsChanged() {
  bindingsVersion += 1;
  for (const listener of bindingListeners) listener();
}

export function subscribeBindings(listener: () => void): () => void {
  bindingListeners.add(listener);
  return () => bindingListeners.delete(listener);
}

export const getBindingsVersion = () => bindingsVersion;

/** Throws on a command whose scope is not registered, which catches scope typos at install time. */
export function registerCommands(list: Command[]) {
  for (const c of list) {
    if (!scopeDef(c.scope)) throw new Error(`Command "${c.id}" has unknown scope "${c.scope}"`);
  }
  for (const c of list) commands.set(c.id, c);
  bindingsChanged();
}

export function clearCommands() {
  commands.clear();
  overrides = {};
  bindingsChanged();
}

export function allCommands(): Command[] {
  return [...commands.values()];
}

export function getCommand(id: string): Command | undefined {
  return commands.get(id);
}

export function setOverrides(next: Overrides) {
  overrides = { ...next };
  bindingsChanged();
}

/** The effective binding: user override, else the default, else none. */
export function bindingFor(id: string, custom: Overrides = overrides): string | null {
  if (Object.hasOwn(custom, id)) return custom[id] === null ? null : storedForm(custom[id]);
  const def = commands.get(id)?.defaultBinding;
  return def ? storedForm(def) : null;
}

/** `shift+mod+k` → `Mod+Shift+K`, the form bindings are stored and compared in; null for an unreadable one. */
function storedForm(binding: string): string | null {
  const chord = parseBinding(binding);
  return chord ? formatBinding(chord) : null;
}

/** The command a key press stands for: bound to exactly this chord, its scope active and enabled; the innermost
 *  scope wins. Whether the window may answer the key at all is `keyVerdict`'s call. */
export function resolveKeydown(e: KeyLike, activeScopes: Scope[]): Command | null {
  const matches = allCommands()
    .filter((c) => activeScopes.includes(c.scope) && matchesBinding(e, bindingFor(c.id)) && (c.when?.() ?? true))
    .sort((a, b) => specificity(b.scope) - specificity(a.scope));
  return matches[0] ?? null;
}

export interface Conflict {
  binding: string;
  a: Command;
  b: Command;
}

/** Two scopes can both have a key at once, unless the inner one shadows the outer. */
function scopesOverlap(a: Scope, b: Scope): boolean {
  if (a === b) return true;
  if (isAncestor(a, b)) return !shadowsAncestor(b, a);
  if (isAncestor(b, a)) return !shadowsAncestor(a, b);
  return false;
}

/** The other commands that hold `binding` where `command` works too: taking it means taking it from them. */
export function holdersOf(command: Command, binding: string, custom: Overrides = overrides): Command[] {
  const key = storedForm(binding);
  return allCommands().filter((other) => other.id !== command.id && bindingFor(other.id, custom) === key && scopesOverlap(other.scope, command.scope));
}

/** `custom` with `command` on `binding` (none for null) and `from` left without a key, as one change. A binding
 *  equal to the command's default drops its override, so Reset shows only while a key differs from the default. */
export function withBinding(custom: Overrides, command: Command, binding: string | null, from: Command[] = []): Overrides {
  const next: Overrides = { ...custom };
  for (const other of from) next[other.id] = null;
  const fallback = command.defaultBinding ? storedForm(command.defaultBinding) : null;
  const key = binding === null ? null : storedForm(binding);
  if (key === fallback) delete next[command.id];
  else next[command.id] = key;
  return next;
}

/** Pairs of commands that share a binding in overlapping scopes; the Shortcuts page warns about them. */
export function conflicts(custom: Overrides = overrides): Conflict[] {
  const list = allCommands();
  const out: Conflict[] = [];
  for (let i = 0; i < list.length; i++) {
    const binding = bindingFor(list[i].id, custom);
    if (!binding) continue;
    for (let j = i + 1; j < list.length; j++) {
      if (bindingFor(list[j].id, custom) === binding && scopesOverlap(list[i].scope, list[j].scope)) {
        out.push({ binding, a: list[i], b: list[j] });
      }
    }
  }
  return out;
}
