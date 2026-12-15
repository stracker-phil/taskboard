import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClientProvider } from "@tanstack/react-query";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type IssueDetail, type Nav } from "../api";
import { createQueryClient } from "../queries/queryClient";
import { resetStore, useStore } from "../state/store";
import { connectionView } from "../test/jira";
import { commentItem } from "../test/issues";
import { metaClick, metaShiftClick } from "../test/modifierClick";
import { nav, tab, tabbedNav } from "../test/nav";
import { view } from "../test/views";
import { CurrentPeek } from "./CurrentPeek";

const mocked = vi.mocked(api, true);

const AT_LIST: Nav = nav({ listId: 11, viewId: 101 });
const PLACE = { scrollTop: 0, toggled: {}, collapsedParents: [], selectedId: "10042", peekOpen: true };

const detail = (): IssueDetail => ({
  id: "10042",
  key: "NW-1042",
  issueType: "Story",
  summary: "Redesign the pricing page",
  style: "progress",
  statusName: "In Progress",
  epic: null,
  releases: [],
  priority: null,
  assignees: [],
  reporter: null,
  sprint: null,
  labels: [],
  due: null,
  createdAt: "2026-10-01T09:00:00Z",
  updatedAt: "2026-10-02T09:00:00Z",
  syncedAt: "2026-10-27T09:00:00.000Z",
  descriptionHtml: null,
  commentCount: 0,
  isEpic: false,
  gone: false,
  custom: [],
  since: null,
  unread: false,
  assignedToMe: false,
  attachments: [],
});

function renderPeek() {
  return render(
    <QueryClientProvider client={createQueryClient()}>
      <CurrentPeek />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  mocked.navCurrent.mockResolvedValue(AT_LIST);
  mocked.issueGet.mockResolvedValue(detail());
  mocked.viewsOf.mockResolvedValue([view()]);
  mocked.connectionGet.mockResolvedValue(connectionView({ siteUrl: "" }));
});

describe("CurrentPeek", () => {
  it("renders nothing without a location", async () => {
    mocked.navCurrent.mockResolvedValue(nav(null));
    resetStore({ places: { "11:101": PLACE } });

    const { container } = renderPeek();

    await waitFor(() => expect(mocked.navCurrent).toHaveBeenCalled());
    expect(container).toBeEmptyDOMElement();
  });

  it.each([
    ["has its peek closed", { ...PLACE, peekOpen: false }],
    ["has no selected issue", { ...PLACE, selectedId: null }],
  ])("renders nothing when the view's place %s", async (_, place) => {
    resetStore({ places: { "11:101": place } });

    const { container } = renderPeek();

    await waitFor(() => expect(mocked.navCurrent).toHaveBeenCalled());
    expect(container).toBeEmptyDOMElement();
  });

  it("renders nothing when only another view has its peek open", async () => {
    resetStore({ places: { "11:102": PLACE } });

    const { container } = renderPeek();

    await waitFor(() => expect(mocked.navCurrent).toHaveBeenCalled());
    expect(container).toBeEmptyDOMElement();
  });

  it("renders nothing in a Board view even when its place has a peek open", async () => {
    mocked.viewsOf.mockResolvedValue([view({ layout: "board" })]);
    resetStore({ places: { "11:101": PLACE } });

    const { container } = renderPeek();

    await waitFor(() => expect(mocked.viewsOf).toHaveBeenCalledWith(11));
    await waitFor(() => expect(container).toBeEmptyDOMElement());
    expect(mocked.issueGet).not.toHaveBeenCalled();
  });

  it.each(["list", "table"] as const)("shows the peek in a %s view", async (layout) => {
    mocked.viewsOf.mockResolvedValue([view({ layout })]);
    resetStore({ places: { "11:101": PLACE } });

    renderPeek();

    expect(await screen.findByRole("heading", { name: "Redesign the pricing page" })).toBeInTheDocument();
  });

  it("shows the selected issue of the current view when its peek is open", async () => {
    resetStore({ places: { "11:101": PLACE } });

    renderPeek();

    expect(await screen.findByRole("heading", { name: "Redesign the pricing page" })).toBeInTheDocument();
    expect(mocked.issueGet).toHaveBeenCalledWith("10042");
  });

  it("opens the Issue view on the selected issue with the view as origin from Full view", async () => {
    resetStore({ places: { "11:101": PLACE } });
    renderPeek();

    await userEvent.click(await screen.findByRole("button", { name: "Full view" }));

    expect(useStore.getState().issueView).toEqual({ origin: { listId: 11, viewId: 101 }, stack: ["10042"] });
  });

  describe("opening the full view in a new tab", () => {
    const HERE = { listId: 11, viewId: 101 };

    beforeEach(() => {
      resetStore({ places: { "11:101": PLACE } });
      mocked.issueActivity.mockResolvedValue([commentItem()]);
      mocked.navTabNew.mockResolvedValue(tabbedNav([tab(1, HERE), tab(5, HERE)], 1));
    });

    it.each(["Full view", "All activity"])("opens the issue in a tab behind the shown one on ⌘-click of %s and keeps the preview", async (name) => {
      renderPeek();

      await metaClick(await screen.findByRole("button", { name }));

      await waitFor(() => expect(useStore.getState().parkedIssueViews).toEqual({ 5: { origin: HERE, stack: ["10042"] } }));
      expect(mocked.navTabNew).toHaveBeenCalledWith(11, 101, false);
      expect(mocked.navTabActivate).not.toHaveBeenCalled();
      expect(useStore.getState().issueView).toBeNull();
      expect(screen.getByRole("heading", { name: "Redesign the pricing page" })).toBeInTheDocument();
    });

    it("shows the new tab on ⇧⌘-click of Full view", async () => {
      renderPeek();

      await metaShiftClick(await screen.findByRole("button", { name: "Full view" }));

      await waitFor(() => expect(mocked.navTabActivate).toHaveBeenCalledWith(5));
    });
  });

  it("closes the peek in the view's place when its close button is clicked", async () => {
    resetStore({ places: { "11:101": PLACE } });
    renderPeek();

    await userEvent.click(await screen.findByRole("button", { name: "Close" }));

    expect(useStore.getState().places["11:101"]).toMatchObject({ selectedId: "10042", peekOpen: false });
    expect(screen.queryByRole("complementary", { name: "Issue preview" })).not.toBeInTheDocument();
  });

  describe("reporting the shown preview to the backend", () => {
    it("reports the id of the issue the preview shows", async () => {
      resetStore({ places: { "11:101": PLACE } });

      renderPeek();

      await waitFor(() => expect(mocked.navSetPreview).toHaveBeenLastCalledWith("10042"));
    });

    it("reports null once the preview is closed", async () => {
      resetStore({ places: { "11:101": PLACE } });
      renderPeek();
      await waitFor(() => expect(mocked.navSetPreview).toHaveBeenLastCalledWith("10042"));

      await userEvent.click(await screen.findByRole("button", { name: "Close" }));

      await waitFor(() => expect(mocked.navSetPreview).toHaveBeenLastCalledWith(null));
    });

    it("reports null in a Board view even when its place has a peek open", async () => {
      mocked.viewsOf.mockResolvedValue([view({ layout: "board" })]);
      resetStore({ places: { "11:101": PLACE } });

      renderPeek();

      await waitFor(() => expect(mocked.viewsOf).toHaveBeenCalledWith(11));
      await waitFor(() => expect(mocked.navSetPreview).toHaveBeenLastCalledWith(null));
    });
  });

  describe("while the preview slides out", () => {
    const preview = () => screen.queryByRole("complementary", { name: "Issue preview" });

    beforeEach(() => {
      document.documentElement.style.setProperty("--motion-base", "150ms");
      vi.useFakeTimers({ shouldAdvanceTime: true });
    });

    afterEach(() => {
      vi.useRealTimers();
      document.documentElement.style.removeProperty("--motion-base");
    });

    const closePeek = () => act(() => useStore.getState().updatePlace(11, 101, { peekOpen: false }));

    it("keeps the same issue shown, marked as leaving and inert, until the motion time has passed", async () => {
      resetStore({ places: { "11:101": PLACE } });
      renderPeek();
      await screen.findByRole("heading", { name: "Redesign the pricing page" });

      closePeek();

      const presence = preview()?.parentElement;
      expect(presence).toHaveClass("peek-presence", "peek-presence--leaving");
      expect(presence).toHaveAttribute("inert");
      expect(screen.getByRole("heading", { name: "Redesign the pricing page" })).toBeInTheDocument();

      await act(() => vi.advanceTimersByTimeAsync(200));

      expect(preview()).not.toBeInTheDocument();
    });

    it("is open and not inert while the peek is shown", async () => {
      resetStore({ places: { "11:101": PLACE } });
      renderPeek();

      const presence = (await screen.findByRole("complementary", { name: "Issue preview" })).parentElement;

      expect(presence).toHaveClass("peek-presence--open");
      expect(presence).not.toHaveAttribute("inert");
    });
  });
});
