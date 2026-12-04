import { QueryClientProvider } from "@tanstack/react-query";
import { act, renderHook, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { shownToasts } from "@burrow/ui";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { createQueryClient } from "../queries/queryClient";
import { resetStore, useStore } from "../state/store";
import { tab, tabbedNav } from "../test/nav";
import { useNav } from "../queries/sidebar";
import { openTarget, useOpenIssueInTab, useOpenIssueLink, useOpenPlace } from "./openInTab";

const mocked = vi.mocked(api, true);

const ORIGIN = { listId: 11, viewId: 101 };
const OTHER = { listId: 12, viewId: 102 };
const wrapper = ({ children }: { children: ReactNode }) => <QueryClientProvider client={createQueryClient()}>{children}</QueryClientProvider>;

async function openIssue(show: boolean) {
  const { result } = renderHook(() => useOpenIssueInTab(), { wrapper });
  await act(async () => result.current("10042", ORIGIN, show));
}

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  mocked.navTabNew.mockResolvedValue(tabbedNav([tab(1, ORIGIN), tab(5, ORIGIN), tab(2, ORIGIN)], 1));
});

describe("useOpenIssueInTab", () => {
  it("opens a tab at the origin behind the shown one and parks the issue with the tab right after the shown one", async () => {
    await openIssue(false);

    expect(mocked.navTabNew).toHaveBeenCalledWith(11, 101, false);
    expect(useStore.getState().parkedIssueViews).toEqual({ 5: { origin: ORIGIN, stack: ["10042"] } });
    expect(mocked.navTabActivate).not.toHaveBeenCalled();
  });

  it("also shows the new tab when asked to", async () => {
    await openIssue(true);

    expect(mocked.navTabActivate).toHaveBeenCalledWith(5);
  });

  it("parks nothing and shows an error toast when the tab cannot be opened", async () => {
    mocked.navTabNew.mockRejectedValue({ kind: "io", message: "Disk full", code: null });

    await openIssue(true);

    expect(useStore.getState().parkedIssueViews).toEqual({});
    expect(mocked.navTabActivate).not.toHaveBeenCalled();
    expect(shownToasts().map((t) => t.message)).toContain("Could not open a tab: Disk full");
  });
});

describe("openTarget", () => {
  it.each([
    ["a plain click", false, false, "here"],
    ["a shift-click", false, true, "here"],
    ["a ⌘-click", true, false, "tab"],
    ["a ⇧⌘-click", true, true, "shownTab"],
  ] as const)("opens %s as %s", (_name, metaKey, shiftKey, expected) => {
    expect(openTarget({ metaKey, shiftKey })).toBe(expected);
  });
});

describe("useOpenPlace", () => {
  const openPlace = (target: "here" | "tab" | "shownTab") => {
    const { result } = renderHook(() => useOpenPlace(), { wrapper });
    return act(async () => result.current(11, 101, target));
  };

  it("goes to the place when the link opens here", async () => {
    await openPlace("here");

    expect(mocked.navGo).toHaveBeenCalledWith(11, 101);
    expect(mocked.navTabNew).not.toHaveBeenCalled();
  });

  it.each([
    ["tab", false],
    ["shownTab", true],
  ] as const)("opens a new tab at the place for %s, shown: %s", async (target, shown) => {
    await openPlace(target);

    expect(mocked.navTabNew).toHaveBeenCalledWith(11, 101, shown);
    expect(mocked.navGo).not.toHaveBeenCalled();
  });
});

describe("useOpenIssueLink", () => {
  async function renderLink() {
    const view = renderHook(() => ({ link: useOpenIssueLink(), nav: useNav().data }), { wrapper });
    await waitFor(() => expect(view.result.current.nav?.location).toEqual(ORIGIN));
    return (id: string, target: "here" | "tab" | "shownTab") => act(async () => view.result.current.link(id, target));
  }

  beforeEach(() => {
    mocked.navCurrent.mockResolvedValue(tabbedNav([tab(1, ORIGIN)], 1));
  });

  describe("here", () => {
    it("opens the issue on top of the shown Issue view so that back returns to it", async () => {
      resetStore({ issueView: { origin: OTHER, stack: ["10001"] } });
      const link = await renderLink();

      await link("10042", "here");

      expect(useStore.getState().issueView).toEqual({ origin: OTHER, stack: ["10001", "10042"] });
    });

    it("opens the issue over the current place when no Issue view is shown", async () => {
      const link = await renderLink();

      await link("10042", "here");

      expect(useStore.getState().issueView).toEqual({ origin: ORIGIN, stack: ["10042"] });
      expect(mocked.navTabNew).not.toHaveBeenCalled();
    });
  });

  describe("in a tab", () => {
    it("opens a tab at the origin of the shown Issue view and leaves that view as it was", async () => {
      resetStore({ issueView: { origin: OTHER, stack: ["10001"] } });
      const link = await renderLink();

      await link("10042", "tab");

      expect(mocked.navTabNew).toHaveBeenCalledWith(12, 102, false);
      expect(useStore.getState().issueView).toEqual({ origin: OTHER, stack: ["10001"] });
      expect(useStore.getState().parkedIssueViews).toEqual({ 5: { origin: OTHER, stack: ["10042"] } });
      expect(mocked.navTabActivate).not.toHaveBeenCalled();
    });

    it("opens a tab at the current place when no Issue view is shown", async () => {
      const link = await renderLink();

      await link("10042", "tab");

      expect(mocked.navTabNew).toHaveBeenCalledWith(11, 101, false);
      expect(useStore.getState().parkedIssueViews).toEqual({ 5: { origin: ORIGIN, stack: ["10042"] } });
      expect(useStore.getState().issueView).toBeNull();
    });

    it("shows the new tab for a ⇧⌘-click", async () => {
      const link = await renderLink();

      await link("10042", "shownTab");

      expect(mocked.navTabActivate).toHaveBeenCalledWith(5);
    });
  });
});
