import { History, Search, Zap } from "lucide-react";
import type { PaletteRow } from "@burrow/ui";
import type { IssueHit, ListHit, SavedSearch, SidebarTree, TextPart, ViewHit } from "../api";
import { ViewTile } from "../shell/viewLayouts";
import { SpaceTile } from "../components/SpaceTile";
import { StatusPill } from "../components/issue/StatusPill";
import { StatusSquare } from "../components/issue/StatusSquare";
import type { PaletteCommand } from "./commands";
import { PREFIXES, type Prefix } from "./prefixes";
import { NEW_LIST_PREFIX } from "./saveSearch";

/** What a palette row stands for; the row itself is drawn by @burrow/ui's `Palette`. */
export type Item =
  | { kind: "issue"; hit: IssueHit }
  | { kind: "list"; hit: ListHit }
  | { kind: "view"; hit: ViewHit }
  | { kind: "command"; command: PaletteCommand }
  | { kind: "prefix"; prefix: Prefix }
  | { kind: "saved"; saved: SavedSearch }
  | { kind: "recent"; text: string };

function Marked({ parts }: { parts: TextPart[] }) {
  return (
    <>
      {parts.map((part, i) => (part.strong ? <strong key={i}>{part.text}</strong> : <span key={i}>{part.text}</span>))}
    </>
  );
}

const plain = (parts: TextPart[]) => parts.map((part) => part.text).join("");

/** The issue row in place of a title: its second line shows the comment a comment-only match was found in. */
export function IssueContent({ hit }: { hit: IssueHit }) {
  return (
    <span className="palette__issue">
      <span className="palette__issue-line">
        <span className="palette__key">{hit.key}</span>
        <span className="palette__summary">
          <Marked parts={hit.summary} />
        </span>
        {hit.gone && <span className="palette__gone">gone</span>}
      </span>
      {hit.comment && (
        <span className="palette__comment">
          Matched in comment: “<Marked parts={hit.comment} />”
        </span>
      )}
    </span>
  );
}

const spaceOf = (tree: SidebarTree | undefined, projectId: string | null) => tree?.spaces.find((s) => s.projectId === projectId);

/** "Space › List" for a list of a Space, the bare name for a Space itself. */
function listPath(hit: ListHit, tree: SidebarTree | undefined) {
  const space = spaceOf(tree, hit.projectId);
  return space && !hit.isSpace ? `${space.name} › ${hit.name}` : hit.name;
}

/** The palette's row for an item. Commands show their section only where the rows are not grouped by it. */
export function rowOf(item: Item, tree: SidebarTree | undefined, showSection: boolean): PaletteRow {
  switch (item.kind) {
    case "issue": {
      const { hit } = item;
      return {
        id: `issue:${hit.id}`,
        title: `${hit.key} ${plain(hit.summary)}`,
        icon: <StatusSquare style={hit.style} />,
        content: <IssueContent hit={hit} />,
        meta: <StatusPill style={hit.style} name={hit.statusName} variant="activity" />,
        attributes: { "data-issue-id": hit.id },
      };
    }
    case "list": {
      const space = spaceOf(tree, item.hit.projectId);
      return {
        id: `list:${item.hit.id}`,
        title: listPath(item.hit, tree),
        icon: space && <SpaceTile space={space} size={20} />,
        detail: item.hit.isSpace ? "Space" : "filter list",
      };
    }
    case "view": {
      const { hit } = item;
      return {
        id: `view:${hit.viewId}`,
        title: `${listPath(hit.list, tree)} › ${hit.name}`,
        icon: <ViewTile layout={hit.layout} icon={hit.icon} color={hit.color} />,
        detail: "view",
      };
    }
    case "command": {
      const { command } = item;
      return {
        id: `command:${command.id}`,
        title: command.label,
        icon: <Zap size={16} strokeWidth={1.8} />,
        detail: command.detail ?? (showSection ? command.section : undefined),
        keys: command.shortcut,
        checked: command.checked || undefined,
      };
    }
    case "prefix":
      return {
        id: `prefix:${item.prefix.char}`,
        title: item.prefix.label,
        icon: <kbd className="keycap">{item.prefix.char}</kbd>,
        detail: item.prefix.placeholder,
      };
    case "saved": {
      const { saved } = item;
      return {
        id: `saved:${saved.listId}`,
        title: saved.name.startsWith(NEW_LIST_PREFIX) ? saved.name.slice(NEW_LIST_PREFIX.length) : saved.name,
        icon: <Search size={15} />,
        detail: saved.space ?? "saved search",
      };
    }
    case "recent":
      return { id: `recent:${item.text}`, title: item.text, icon: <History size={15} /> };
  }
}

interface FooterProps {
  prefix: Prefix | null;
  onPick: (text: string) => void;
  active: Item | undefined;
  /** The issue ⌘↩ and ⌘C act on. */
  issue: IssueHit | undefined;
}

/** One button per prefix (the active one clears it again), then the keys of the highlighted row. */
export function PaletteFooter({ prefix, onPick, active, issue }: FooterProps) {
  return (
    <>
      {PREFIXES.map((p) => {
        const on = prefix?.char === p.char;
        return (
          <button key={p.char} type="button" tabIndex={-1} className="palette__prefix" aria-pressed={on} onClick={() => onPick(on ? "" : p.char)}>
            <kbd className="keycap">{p.char}</kbd>
            {p.label}
          </button>
        );
      })}
      <span className="palette__spacer" />
      {issue ? (
        <>
          <span>⌘↩ open in Jira</span>
          <span>⌘C copy key</span>
        </>
      ) : active?.kind === "saved" ? (
        <>
          <span>↩ open</span>
          <span>⌥↩ edit the search</span>
        </>
      ) : active?.kind === "recent" ? (
        <>
          <span>↩ search</span>
          <span>⌘⌫ remove</span>
        </>
      ) : (
        <span>↩ open</span>
      )}
      <span>esc close</span>
    </>
  );
}
