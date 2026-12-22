import type { PalettePrefix } from "@burrow/ui";
import type { PaletteScope } from "../api";

/** What a prefix narrows the palette to. */
export type PaletteMode = "commands" | "issues" | "lists";

export type Prefix = PalettePrefix<PaletteMode>;

/** Typed first, each limits the palette to one kind; the footer offers them as buttons. */
export const PREFIXES: Prefix[] = [
  { char: ">", mode: "commands", label: "Commands", placeholder: "Run a menu command or a view option" },
  { char: "#", mode: "issues", label: "Issues", placeholder: "Find an issue by key or text" },
  { char: "/", mode: "lists", label: "Lists", placeholder: "Go to a Space or a filter list" },
];

/** What Rust searches for a prefix; commands never ask it. */
export const SCOPES: Record<Exclude<PaletteMode, "commands">, PaletteScope> = { issues: "issues", lists: "lists" };
