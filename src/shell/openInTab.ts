import { useQueryClient } from "@tanstack/react-query";
import { useCallback } from "react";
import { api, type Nav } from "../api";
import { NAV_KEY, useNav, useNavGo, useTabs } from "../queries/sidebar";
import { attempt } from "../state/requests";
import type { IssueOrigin } from "../state/slices/issueView";
import { useStore } from "../state/store";

/** Where a link opens: here, in a new tab behind the shown one, or in a new tab that is shown. */
export type OpenTarget = "here" | "tab" | "shownTab";

type Modifiers = { metaKey: boolean; shiftKey: boolean };

/** The one rule for every in-app link (ADR 0050): ⌘-click opens it in a new tab behind the shown one, ⇧⌘-click
 *  opens it and shows it, a plain click opens it here. */
export function openTarget(e: Modifiers): OpenTarget {
  if (!e.metaKey) return "here";
  return e.shiftKey ? "shownTab" : "tab";
}

/** Opens a level (and view, else its last one) where `target` says. */
export function useOpenPlace() {
  const go = useNavGo();
  const { open } = useTabs();
  return useCallback(
    (listId: number, viewId: number | null, target: OpenTarget) => {
      if (target === "here") void go(listId, viewId);
      else void open(listId, viewId, target === "shownTab");
    },
    [go, open],
  );
}

/** Opens the place in a new tab when the click asks for one (`openTarget`); answers whether it did, so the control
 *  skips its own action. */
export function useOpenInTab() {
  const openPlace = useOpenPlace();
  return useCallback(
    (e: Modifiers, listId: number, viewId: number | null = null) => {
      const target = openTarget(e);
      if (target === "here") return false;
      openPlace(listId, viewId, target);
      return true;
    },
    [openPlace],
  );
}

/** Opens the issue's Issue view in a new tab at the view it was opened from, behind the shown tab or, with
 *  `show`, shown. */
export function useOpenIssueInTab() {
  const client = useQueryClient();
  const { activate } = useTabs();
  return useCallback(
    async (id: string, origin: IssueOrigin, show: boolean) => {
      const nav = await attempt(api.navTabNew(origin.listId, origin.viewId, false), "Could not open a tab");
      if (nav === null) return;
      // A new tab comes right after the shown one.
      const tab = nav.tabs[nav.tabs.findIndex((t) => t.id === nav.activeTab) + 1];
      if (!tab) return;
      useStore.getState().parkIssueView(tab.id, { origin, stack: [id] });
      client.setQueryData<Nav>(NAV_KEY, nav);
      if (show) await activate(tab.id);
    },
    [client, activate],
  );
}

/** Opens an issue's Issue view over the view `origin`, here or in a new tab at that view. */
export function useOpenIssue() {
  const openInTab = useOpenIssueInTab();
  return useCallback(
    (id: string, origin: IssueOrigin, target: OpenTarget = "here") => {
      if (target === "here") useStore.getState().openIssue(id, origin);
      else void openInTab(id, origin, target === "shownTab");
    },
    [openInTab],
  );
}

/** Opens a linked issue here on top of the Issue view shown (back returns to it), else over the current view; a new
 *  tab opens at the view the shown issue came from. */
export function useOpenIssueLink() {
  const { data: nav } = useNav();
  const openIssue = useOpenIssue();
  const location = nav?.location;
  return useCallback(
    (id: string, target: OpenTarget = "here") => {
      const { issueView, openRelated } = useStore.getState();
      if (issueView && target === "here") return openRelated(id);
      const origin = issueView?.origin ?? (location ? { listId: location.listId, viewId: location.viewId } : null);
      if (origin) openIssue(id, origin, target);
    },
    [location, openIssue],
  );
}
