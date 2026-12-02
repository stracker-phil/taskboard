import { useStore } from "../state/store";
import type { Command } from "./registry";

/** What the shown view does with the issue keys; the List registers it while it is on screen. */
export interface IssueKeyHandlers {
  move: (step: 1 | -1) => void;
  /** ⇧J / ⇧K: picks the next row too, where rows can be picked. */
  extend?: (step: 1 | -1) => void;
  /** X: picks the selected row, or drops it from the picks. */
  togglePick?: () => void;
  /** ⌘A: picks every row the view shows. */
  pickAll?: () => void;
  /** Esc, before closing the preview: drops the picks. */
  clearPicks?: () => void;
  hasPicks?: () => boolean;
  /** The selected row's group: ← closes it, → opens it; absent where there are no groups, so the arrows stay free. */
  setGroupOpen?: (open: boolean) => void;
  closePeek: () => void;
  copyKey: () => void;
  copyUrl: () => void;
  copyAppLink: () => void;
  copyMarkdown?: () => void;
  openInJira: () => void;
  /** ↩: the selected issue in the full Issue view; absent where the issue is already open. */
  open?: () => void;
  /** ⇧⌘↩: the selected issue's Issue view in a new tab, shown; absent where the issue is already open. */
  openInNewTab?: () => void;
  /** E: the selected issue's epic in the Issue view. */
  openEpic: () => void;
  /** P: bookmarks the selected issue for the default duration, or removes its bookmark. */
  togglePin: () => void;
  /** M: the selected issue is marked read, or unread again when it is read. */
  toggleRead: () => void;
  /** I: the selected issue is assigned to me, or unassigned when it is mine. */
  toggleMine: () => void;
  /** D: the selected issue's status menu. */
  changeStatus: () => void;
  /** A: the selected issue's assignee menu. */
  assignTo: () => void;
  /** ⇧P: the selected issue's priority menu. */
  changePriority: () => void;
  /** F2: edits the selected issue's title where it shows (the Preview or the Issue view). */
  rename: () => void;
  /** C: the Issue view's comment box takes the focus; absent outside the Issue view. */
  comment?: () => void;
  /** L: the Issue view's "Link issue" form opens; absent outside the Issue view. */
  linkIssue?: () => void;
  /** ⇧L: the Issue view's "Add web link" form opens; absent outside the Issue view. */
  addWebLink?: () => void;
  /** Space: opens or closes the selected issue's preview; absent where there is none, so Space scrolls. */
  togglePeek?: () => void;
  hasSelection: () => boolean;
  peekOpen: () => boolean;
}

let handlers: IssueKeyHandlers | null = null;

/** Takes the issue keys while mounted; returns the release. */
export function onIssueKeys(next: IssueKeyHandlers): () => void {
  handlers = next;
  return () => {
    if (handlers === next) handlers = null;
  };
}

const selected = () => handlers?.hasSelection() ?? false;
/** ⌘C copies the key only when no text is selected (and no text field has the focus: `skipInText`). */
const noTextSelected = () => window.getSelection()?.isCollapsed ?? true;

export const ISSUE_KEY_COMMANDS: Command[] = [
  { id: "issue.next", title: "Next issue", scope: "issues", defaultBinding: "J", when: () => handlers !== null, run: () => handlers?.move(1) },
  { id: "issue.next.arrow", title: "Next issue (arrow)", scope: "issues", defaultBinding: "ArrowDown", when: () => handlers !== null, run: () => handlers?.move(1) },
  { id: "issue.previous", title: "Previous issue", scope: "issues", defaultBinding: "K", when: () => handlers !== null, run: () => handlers?.move(-1) },
  { id: "issue.previous.arrow", title: "Previous issue (arrow)", scope: "issues", defaultBinding: "ArrowUp", when: () => handlers !== null, run: () => handlers?.move(-1) },
  { id: "issue.togglePick", title: "Pick the issue or drop it from the picks", scope: "issues", defaultBinding: "X", when: () => selected() && handlers?.togglePick !== undefined, run: () => handlers?.togglePick?.() },
  { id: "issue.pickNext", title: "Pick the next issue too", scope: "issues", defaultBinding: "Shift+J", when: () => handlers?.extend !== undefined, run: () => handlers?.extend?.(1) },
  { id: "issue.pickNext.arrow", title: "Pick the next issue too (arrow)", scope: "issues", defaultBinding: "Shift+ArrowDown", when: () => handlers?.extend !== undefined, run: () => handlers?.extend?.(1) },
  { id: "issue.pickPrevious", title: "Pick the previous issue too", scope: "issues", defaultBinding: "Shift+K", when: () => handlers?.extend !== undefined, run: () => handlers?.extend?.(-1) },
  { id: "issue.pickPrevious.arrow", title: "Pick the previous issue too (arrow)", scope: "issues", defaultBinding: "Shift+ArrowUp", when: () => handlers?.extend !== undefined, run: () => handlers?.extend?.(-1) },
  // ⌘A stays Edit → Select All in a text field, in a sheet or popover, and where no rows can be picked.
  { id: "issue.pickAll", title: "Pick all issues", scope: "issues", defaultBinding: "Mod+A", skipInText: true, aboveOverlays: false, when: () => handlers?.pickAll !== undefined, run: () => handlers?.pickAll?.() },
  { id: "group.collapse", title: "Collapse the issue's group", scope: "issues", defaultBinding: "ArrowLeft", when: () => selected() && handlers?.setGroupOpen !== undefined, run: () => handlers?.setGroupOpen?.(false) },
  { id: "group.expand", title: "Expand the issue's group", scope: "issues", defaultBinding: "ArrowRight", when: () => selected() && handlers?.setGroupOpen !== undefined, run: () => handlers?.setGroupOpen?.(true) },
  // Escape in a text field (the title being renamed) leaves the field first. Picks go before the preview; picking
  // closes the preview, so the two never wait at once.
  {
    id: "peek.close",
    title: "Close the preview, drop the picked issues or go back",
    scope: "issues",
    defaultBinding: "Escape",
    skipInText: true,
    when: () => (handlers?.peekOpen() ?? false) || (handlers?.hasPicks?.() ?? false),
    run: () => (handlers?.hasPicks?.() ? handlers.clearPicks?.() : handlers?.closePeek()),
  },
  { id: "issue.copyKey", title: "Copy issue key", scope: "issues", defaultBinding: "Mod+C", skipInText: true, when: () => selected() && noTextSelected(), run: () => handlers?.copyKey() },
  { id: "issue.copyUrl", title: "Copy issue URL", scope: "issues", defaultBinding: "Mod+Shift+C", when: selected, run: () => handlers?.copyUrl() },
  { id: "issue.copyAppLink", title: "Copy Taskboard link", scope: "issues", defaultBinding: "Mod+Alt+Shift+C", when: selected, run: () => handlers?.copyAppLink() },
  { id: "issue.copyMarkdown", title: "Copy issue as Markdown", scope: "issues", when: () => selected() && handlers?.copyMarkdown !== undefined, run: () => handlers?.copyMarkdown?.() },
  { id: "issue.open", title: "Open the issue", scope: "issues", defaultBinding: "Enter", when: () => selected() && handlers?.open !== undefined, run: () => handlers?.open?.() },
  { id: "issue.openInNewTab", title: "Open the issue in a new tab", scope: "issues", defaultBinding: "Mod+Shift+Enter", when: () => selected() && handlers?.openInNewTab !== undefined, run: () => handlers?.openInNewTab?.() },
  { id: "issue.openEpic", title: "Open the issue's epic", scope: "issues", defaultBinding: "E", when: selected, run: () => handlers?.openEpic() },
  { id: "issue.togglePin", title: "Bookmark the issue or remove its bookmark", scope: "issues", defaultBinding: "P", when: selected, run: () => handlers?.togglePin() },
  { id: "issue.toggleMine", title: "Assign the issue to me or unassign it", scope: "issues", defaultBinding: "I", when: selected, run: () => handlers?.toggleMine() },
  { id: "issue.changeStatus", title: "Change the issue's status", scope: "issues", defaultBinding: "D", when: selected, run: () => handlers?.changeStatus() },
  { id: "issue.assignTo", title: "Assign the issue to someone", scope: "issues", defaultBinding: "A", when: selected, run: () => handlers?.assignTo() },
  { id: "issue.changePriority", title: "Change the issue's priority", scope: "issues", defaultBinding: "Shift+P", when: selected, run: () => handlers?.changePriority() },
  { id: "issue.comment", title: "Comment on the issue", scope: "issues", defaultBinding: "C", when: () => handlers?.comment !== undefined, run: () => handlers?.comment?.() },
  { id: "issue.linkIssue", title: "Link the issue to another one", scope: "issues", defaultBinding: "L", when: () => handlers?.linkIssue !== undefined, run: () => handlers?.linkIssue?.() },
  { id: "issue.addWebLink", title: "Add a web link to the issue", scope: "issues", defaultBinding: "Shift+L", when: () => handlers?.addWebLink !== undefined, run: () => handlers?.addWebLink?.() },
  { id: "issue.rename", title: "Rename the issue", scope: "issues", defaultBinding: "F2", when: selected, run: () => handlers?.rename() },
  { id: "issue.markSeen", title: "Mark the issue as read or unread", scope: "issues", defaultBinding: "M", when: selected, run: () => handlers?.toggleRead() },
  { id: "issue.togglePeek", title: "Open or close the preview", scope: "issues", defaultBinding: "Space", when: () => selected() && handlers?.togglePeek !== undefined, run: () => handlers?.togglePeek?.() },
  {
    id: "issue.back",
    title: "Back from the Issue view",
    scope: "issues",
    // Escape while `peek.close` has nothing to close; a rebinding of that key moves this one too.
    fallbackFor: "peek.close",
    // Escape in a text field (the find) clears or leaves it first.
    skipInText: true,
    when: () => useStore.getState().issueView !== null,
    run: () => useStore.getState().issueBack(),
  },
  // ⌘↩ in a text field is the field's (it sends a comment).
  { id: "issue.openInJira", title: "Open issue in Jira", scope: "issues", defaultBinding: "Mod+Enter", skipInText: true, when: selected, run: () => handlers?.openInJira() },
];
