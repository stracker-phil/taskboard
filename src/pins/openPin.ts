import type { PinItem } from "../api";
import { useNav } from "../queries/sidebar";
import { type OpenTarget, useOpenIssue, useOpenPlace } from "../shell/openInTab";

/** Opens what a bookmark points at, here or in a new tab: an issue or a comment's issue over the current view, a
 *  view at its level, a list or Space. */
export function useOpenPin() {
  const openIssue = useOpenIssue();
  const openPlace = useOpenPlace();
  const { data: nav } = useNav();
  const showIssue = (id: string, how: OpenTarget) => {
    const at = nav?.location;
    if (at) openIssue(id, { listId: at.listId, viewId: at.viewId }, how);
  };
  return (pin: PinItem, how: OpenTarget = "here") => {
    const target = pin.target;
    if (target.kind === "issue") showIssue(target.id, how);
    else if (target.kind === "comment") showIssue(target.issueId, how);
    else if (target.kind === "view") openPlace(target.listId, target.id, how);
    else openPlace(target.id, null, how);
  };
}

/** The name a bookmark shows: the owner's own, else the item's. */
export function pinName(pin: PinItem): string {
  if (pin.title) return pin.title;
  const target = pin.target;
  switch (target.kind) {
    case "issue":
      return target.summary;
    case "comment":
      return target.excerpt;
    case "list":
    case "view":
      return target.name;
  }
}

/** The level and view a list or view bookmark opens; none for an issue or a comment. */
export function pinPlace(pin: PinItem): { listId: number; viewId: number | null } | null {
  const target = pin.target;
  if (target.kind === "view") return { listId: target.listId, viewId: target.id };
  if (target.kind === "list") return { listId: target.id, viewId: null };
  return null;
}
