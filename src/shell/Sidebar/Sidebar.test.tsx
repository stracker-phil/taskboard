import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClientProvider } from "@tanstack/react-query";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ConfirmHost, MenuHost, Toasts } from "@burrow/ui";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { api, type ListNode, type Nav, type SidebarTree, type SpaceNode } from "../../api";
import { installCommands, useCommandKeys } from "../../commands";
import { runPageAction } from "../../commands/pageActions";
import { createQueryClient } from "../../queries/queryClient";
import { SIDEBAR_KEY } from "../../queries/sidebar";
import { resetStore, useStore } from "../../state/store";
import { clipboardWrites } from "../../test/clipboard";
import { nav as navWith } from "../../test/nav";
import { listTarget, pinItem, pins } from "../../test/pins";
import { lumenSpace, space } from "../../test/spaces";
import { Sidebar } from "./Sidebar";

const mocked = vi.mocked(api, true);

function Keys() {
  useCommandKeys();
  return null;
}

// jsdom may lack PointerEvent; the stub keeps the mouse fields (clientY, buttons) that the drag reads.
window.PointerEvent ??= class extends MouseEvent {
  pointerId = 1;
} as unknown as typeof PointerEvent;

const list = (id: number, name: string, patch: Partial<ListNode> = {}): ListNode => ({
  id,
  kind: "list",
  name,
  count: null,
  ownConditions: 0,
  description: "",
  error: null,
  icon: null,
  color: null,
  ...patch,
});

const SPRINT = list(21, "Current sprint", { count: 7 });
const EPICS = list(22, "Epics", { count: 3 });
const BUGS = list(23, "Open bugs", { count: 3 });
const RELEASE = list(24, "Release 2.4.0", { count: 4 });

function treeWith(patch: { nw?: Partial<SpaceNode>; nws?: ListNode[] } = {}): SidebarTree {
  return {
    everything: list(1, "Everything", { kind: "everything", count: 42 }),
    home: [list(3, "Bookmarks", { kind: "pinned", count: null })],
    pinnedLists: [],
    spaces: [
      space({ icon: "R", color: "3", client: "Northwind", lists: [SPRINT, EPICS], ...patch.nw }),
      space({ listId: 13, projectId: "10003", key: "NWS", name: "Northwind support", projectName: "Northwind support", icon: null, color: null, count: 5, lists: patch.nws ?? [BUGS] }),
      lumenSpace({ count: 9, lists: [RELEASE] }),
    ],
  };
}

const withRecentlyViewed = (): SidebarTree => {
  const tree = treeWith();
  tree.home = [list(4, "Recently viewed", { kind: "viewed", count: 6 }), ...tree.home];
  return tree;
};

const NW_ID = 11;
const NWS_ID = 13;
const LUM_ID = 12;

const navAt = (listId: number | null, expanded: number[] = []): Nav => navWith(listId === null ? null : { listId, viewId: 0 }, { expanded });

async function renderSidebar(tree: SidebarTree = treeWith(), nav: Nav = navAt(null)) {
  mocked.sidebarTree.mockResolvedValue(tree);
  mocked.navCurrent.mockResolvedValue(nav);
  const client = createQueryClient();
  render(
    <QueryClientProvider client={client}>
      <Sidebar />
      <Toasts />
      <ConfirmHost />
      <MenuHost />
    </QueryClientProvider>,
  );
  await screen.findByRole("navigation", { name: "Spaces" });
  return client;
}

// A row's label and count are adjacent spans, so its accessible name is the label followed by the count, no space.
const named = (label: string) => new RegExp(`^${label}\\s*(\\d+)?$`);
const spaceButton = (label: string) => screen.getByRole("button", { name: named(label) });

const menuRows = () => within(screen.getByRole("menu")).getAllByRole("menuitem").map((r) => r.textContent);
const chooseFromMenu = (text: string) => userEvent.click(within(screen.getByRole("menu")).getByRole("menuitem", { name: text }));

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  mocked.pinsList.mockResolvedValue(pins());
  mocked.modesGet.mockResolvedValue({ meEverywhere: false, bookmarksBar: false });
  mocked.listCreate.mockResolvedValue(30);
  mocked.listDuplicate.mockResolvedValue(31);
});

describe("Sidebar", () => {
  describe("Search", () => {
    it("opens the command palette", async () => {
      await renderSidebar();

      await userEvent.click(screen.getByRole("button", { name: /^Search/ }));

      expect(useStore.getState().paletteOpen).toBe(true);
    });
  });

  describe("Home rows", () => {
    it("show each row's count", async () => {
      await renderSidebar();
      const home = screen.getByRole("navigation", { name: "Home" });

      expect(within(within(home).getByRole("button", { name: named("Everything") })).getByText("42")).toBeInTheDocument();
    });

    it("have no Unread row", async () => {
      await renderSidebar();

      expect(within(screen.getByRole("navigation", { name: "Home" })).queryByRole("button", { name: /^Unread/ })).not.toBeInTheDocument();
    });

    it("show plain open counts, with no unread marker", async () => {
      await renderSidebar(treeWith(), navAt(SPRINT.id, [NW_ID]));
      await screen.findByRole("button", { name: named("Current sprint") });

      expect(screen.queryByLabelText(/unread/)).not.toBeInTheDocument();
    });

    it("show a zero count as 0", async () => {
      const tree = treeWith();
      tree.everything = list(1, "Everything", { kind: "everything", count: 0 });
      await renderSidebar(tree);

      expect(within(screen.getByRole("navigation", { name: "Home" })).getByRole("button", { name: named("Everything") })).toHaveTextContent("Everything0");
    });

    it("show Bookmarks' bookmark count", async () => {
      const tree = treeWith();
      tree.home = [list(3, "Bookmarks", { kind: "pinned", count: 5 })];
      await renderSidebar(tree);

      expect(within(screen.getByRole("navigation", { name: "Home" })).getByRole("button", { name: named("Bookmarks") })).toHaveTextContent("Bookmarks5");
    });

    it("show no count when it is null", async () => {
      await renderSidebar();

      expect(within(screen.getByRole("navigation", { name: "Home" })).getByRole("button", { name: "Bookmarks" })).toHaveTextContent(/^Bookmarks$/);
    });

    it("open the row's level when clicked", async () => {
      await renderSidebar();

      await userEvent.click(screen.getByRole("button", { name: named("Everything") }));

      expect(mocked.navGo).toHaveBeenCalledWith(1, null);
    });

    it("mark the current one", async () => {
      await renderSidebar(treeWith(), navAt(1));

      expect(await screen.findByRole("button", { name: named("Everything") })).toHaveAttribute("aria-current", "page");
      expect(screen.getByRole("button", { name: "Bookmarks" })).not.toHaveAttribute("aria-current");
    });
  });

  describe("Spaces", () => {
    it("show their tile letter and name, without an open count", async () => {
      await renderSidebar();

      for (const [name, count] of [["Website relaunch", "21"], ["Northwind support", "5"], ["Lumen iOS app", "9"]]) {
        expect(screen.getByRole("button", { name })).not.toHaveTextContent(count);
      }
      expect(screen.getByText("R")).toBeInTheDocument();
      expect(screen.getByText("N")).toBeInTheDocument();
      expect(screen.getByText("L")).toBeInTheDocument();
    });

    it("have no Add Space button in the header", async () => {
      await renderSidebar();

      expect(within(screen.getByRole("navigation", { name: "Spaces" })).queryByRole("button", { name: "Add Space" })).not.toBeInTheDocument();
    });

    it("open when clicked", async () => {
      await renderSidebar();

      await userEvent.click(spaceButton("Northwind support"));

      expect(mocked.navGo).toHaveBeenCalledWith(NWS_ID, null);
    });

    it("mark the current Space with aria-current", async () => {
      await renderSidebar(treeWith(), navAt(LUM_ID));

      expect(await screen.findByRole("button", { name: named("Lumen iOS app") })).toHaveAttribute("aria-current", "page");
      expect(spaceButton("Website relaunch")).not.toHaveAttribute("aria-current");
    });

    it("keep the lists collapsed unless the Space is in the expanded set", async () => {
      await renderSidebar(treeWith(), navAt(null, [LUM_ID]));

      expect(await screen.findByText("Release 2.4.0")).toBeInTheDocument();
      expect(screen.queryByText("Current sprint")).not.toBeInTheDocument();
      expect(screen.queryByText("Open bugs")).not.toBeInTheDocument();
    });

    it("show the lists of the Space holding the current list and mark the Space as holding it", async () => {
      await renderSidebar(treeWith(), navAt(SPRINT.id));

      const currentSprint = await screen.findByRole("button", { name: named("Current sprint") });
      expect(currentSprint).toHaveAttribute("aria-current", "page");
      expect(screen.getByRole("button", { name: named("Epics") })).not.toHaveAttribute("aria-current");
      expect(spaceButton("Website relaunch").parentElement).toHaveAttribute("data-holds-current");
      expect(spaceButton("Website relaunch")).not.toHaveAttribute("aria-current");
      expect(spaceButton("Northwind support").parentElement).not.toHaveAttribute("data-holds-current");
    });

    it("show each filter list's count", async () => {
      await renderSidebar(treeWith(), navAt(null, [NW_ID]));

      expect(within(await screen.findByRole("button", { name: named("Current sprint") })).getByText("7")).toBeInTheDocument();
      expect(within(screen.getByRole("button", { name: named("Epics") })).getByText("3")).toBeInTheDocument();
    });

    it("open a list when clicked", async () => {
      await renderSidebar(treeWith(), navAt(null, [NW_ID]));

      await userEvent.click(await screen.findByRole("button", { name: named("Epics") }));

      expect(mocked.navGo).toHaveBeenCalledWith(EPICS.id, null);
    });

    it("show the reason instead of a count for a list whose filter fails", async () => {
      await renderSidebar(treeWith({ nws: [list(23, "Open bugs", { count: 3, error: "Unknown field 'severity'" })] }), navAt(null, [NWS_ID]));

      expect(await screen.findByRole("img", { name: "Unknown field 'severity'" })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: /^Open bugs/ })).toHaveTextContent(/^Open bugs$/);
    });
  });

  describe("opening in a tab", () => {
    const rowOf: Record<string, () => Promise<HTMLElement>> = {
      "a Space": async () => spaceButton("Northwind support"),
      "a filter list": () => screen.findByRole("button", { name: named("Epics") }),
      "a Home row": async () => screen.getByRole("button", { name: named("Everything") }),
    };
    const listIdOf: Record<string, number> = { "a Space": NWS_ID, "a filter list": EPICS.id, "a Home row": 1 };

    describe.each(Object.keys(rowOf))("on %s", (kind) => {
      beforeEach(async () => {
        await renderSidebar(treeWith(), navAt(null, [NW_ID]));
      });

      it("opens a tab behind the shown one on ⌘-click and leaves the place alone", async () => {
        fireEvent.click(await rowOf[kind](), { metaKey: true });

        expect(mocked.navTabNew).toHaveBeenCalledWith(listIdOf[kind], null, false);
        expect(mocked.navGo).not.toHaveBeenCalled();
      });

      it("opens a tab and shows it on ⇧⌘-click", async () => {
        fireEvent.click(await rowOf[kind](), { metaKey: true, shiftKey: true });

        expect(mocked.navTabNew).toHaveBeenCalledWith(listIdOf[kind], null, true);
        expect(mocked.navGo).not.toHaveBeenCalled();
      });

      it("opens a tab and shows it from the context menu's Open in New Tab", async () => {
        fireEvent.contextMenu(await rowOf[kind]());

        await chooseFromMenu("Open in New Tab");

        expect(mocked.navTabNew).toHaveBeenCalledWith(listIdOf[kind], null, true);
      });
    });

    it("does not rename the current Space on ⌘-click", async () => {
      await renderSidebar(treeWith(), navAt(NW_ID));

      fireEvent.click(await screen.findByRole("button", { name: named("Website relaunch"), current: "page" }), { metaKey: true });

      expect(mocked.navTabNew).toHaveBeenCalledWith(NW_ID, null, false);
      expect(screen.queryByRole("textbox", { name: "Space name" })).not.toBeInTheDocument();
    });

    it("does not rename the current filter list on ⌘-click", async () => {
      await renderSidebar(treeWith(), navAt(EPICS.id, [NW_ID]));

      fireEvent.click(await screen.findByRole("button", { name: named("Epics") }), { metaKey: true });

      expect(mocked.navTabNew).toHaveBeenCalledWith(EPICS.id, null, false);
      expect(screen.queryByRole("textbox", { name: "Filter list name" })).not.toBeInTheDocument();
    });

    it("shows an error toast when the tab cannot be opened", async () => {
      mocked.navTabNew.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      await renderSidebar();

      fireEvent.click(spaceButton("Northwind support"), { metaKey: true });

      expect(await screen.findByText("Could not open a tab: Disk full")).toBeInTheDocument();
    });
  });

  describe("chevron", () => {
    it("expands a collapsed Space, keeping the other expanded Spaces", async () => {
      await renderSidebar(treeWith(), navAt(null, [LUM_ID]));
      await screen.findByText("Release 2.4.0");

      const chevron = screen.getByRole("button", { name: "Expand Website relaunch" });
      expect(chevron).toHaveAttribute("aria-expanded", "false");
      await userEvent.click(chevron);

      expect(mocked.navSetExpanded).toHaveBeenCalledWith([LUM_ID, NW_ID]);
    });

    it("collapses an expanded Space without it", async () => {
      await renderSidebar(treeWith(), navAt(null, [LUM_ID, NW_ID]));

      const chevron = await screen.findByRole("button", { name: "Collapse Website relaunch" });
      expect(chevron).toHaveAttribute("aria-expanded", "true");
      await userEvent.click(chevron);

      expect(mocked.navSetExpanded).toHaveBeenCalledWith([LUM_ID]);
    });

    it("expands only that Space on option-click", async () => {
      await renderSidebar(treeWith(), navAt(null, [LUM_ID]));
      await screen.findByText("Release 2.4.0");

      fireEvent.click(screen.getByRole("button", { name: "Expand Website relaunch" }), { altKey: true });

      expect(mocked.navSetExpanded).toHaveBeenCalledWith([NW_ID]);
    });
  });

  describe("New filter list", () => {
    it("creates the list, opens it and lets it be named in place", async () => {
      const newList = list(30, "New filter list");
      const client = await renderSidebar(treeWith(), navAt(null, [NW_ID]));
      mocked.listCreate.mockImplementation(async () => {
        mocked.sidebarTree.mockResolvedValue(treeWith({ nw: { lists: [SPRINT, EPICS, newList] } }));
        await client.invalidateQueries({ queryKey: SIDEBAR_KEY });
        return 30;
      });

      await userEvent.click(await screen.findByRole("button", { name: "New filter list in Website relaunch" }));

      const field = await screen.findByRole("textbox", { name: "Filter list name" });
      expect(mocked.listCreate).toHaveBeenCalledWith(NW_ID, "New filter list", null);
      expect(mocked.navGo).toHaveBeenCalledWith(30, null);
      await userEvent.clear(field);
      await userEvent.type(field, "Roadmap{Enter}");
      expect(mocked.listRename).toHaveBeenCalledWith(30, "Roadmap");
    });

    it("shows the plain button only for a Space without filter lists", async () => {
      await renderSidebar(treeWith({ nw: { lists: [] } }), navAt(null, [NW_ID, LUM_ID]));

      expect(await screen.findByRole("button", { name: "New filter list" })).toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "New filter list in Website relaunch" })).not.toBeInTheDocument();
      expect(screen.getByRole("button", { name: "New filter list in Lumen iOS app" })).toBeInTheDocument();
      expect(screen.getAllByRole("button", { name: "New filter list" })).toHaveLength(1);
    });

    it("creates the first list of an empty Space from the plain button", async () => {
      await renderSidebar(treeWith({ nw: { lists: [] } }), navAt(null, [NW_ID]));

      await userEvent.click(await screen.findByRole("button", { name: "New filter list" }));

      await waitFor(() => expect(mocked.listCreate).toHaveBeenCalledWith(NW_ID, "New filter list", null));
      expect(mocked.navGo).toHaveBeenCalledWith(30, null);
    });
  });

  describe("page actions", () => {
    const run = (id: string) => {
      let offered = false;
      act(() => {
        offered = runPageAction(id);
      });
      return offered;
    };

    /** Makes the created list appear in the refetched tree, as Rust's answer would. */
    function createsListInto(client: Awaited<ReturnType<typeof renderSidebar>>, patch: Parameters<typeof treeWith>[0]) {
      mocked.listCreate.mockImplementation(async () => {
        mocked.sidebarTree.mockResolvedValue(treeWith(patch));
        await client.invalidateQueries({ queryKey: SIDEBAR_KEY });
        return 30;
      });
    }

    it.each([
      ["go.everything", 1],
      ["go.pinned", 3],
    ])("%s opens its Home level", async (id, listId) => {
      await renderSidebar();

      run(id);

      expect(mocked.navGo).toHaveBeenCalledWith(listId, null);
    });

    it("has no Go to Unread action, and offers no Bookmarks action when the tree has no such Home row", async () => {
      const tree = treeWith();
      tree.home = [];
      await renderSidebar(tree);

      expect(run("go.recent")).toBe(false);
      expect(run("go.pinned")).toBe(false);
      expect(run("go.everything")).toBe(true);
    });

    it("opens Recently viewed from go.viewed, and offers it only when the tree has that Home row", async () => {
      await renderSidebar();
      expect(run("go.viewed")).toBe(false);
      cleanup();

      await renderSidebar(withRecentlyViewed());

      expect(run("go.viewed")).toBe(true);
      expect(mocked.navGo).toHaveBeenCalledWith(4, null);
    });

    it("opens Recently viewed on ⌘Y", async () => {
      installCommands("main");
      await renderSidebar(withRecentlyViewed());
      render(<Keys />);

      await userEvent.keyboard("{Meta>}y{/Meta}");

      expect(mocked.navGo).toHaveBeenCalledWith(4, null);
    });

    it("opens Bookmarks on ⇧⌘P", async () => {
      installCommands("main");
      await renderSidebar();
      render(<Keys />);

      await userEvent.keyboard("{Meta>}{Shift>}p{/Shift}{/Meta}");

      expect(mocked.navGo).toHaveBeenCalledWith(3, null);
    });

    describe("list.new", () => {
      it("creates the list under the current Space, opens it and lets it be named in place", async () => {
        const client = await renderSidebar(treeWith(), navAt(SPRINT.id, [NW_ID]));
        createsListInto(client, { nw: { lists: [SPRINT, EPICS, list(30, "New filter list")] } });

        run("list.new");

        const field = await screen.findByRole("textbox", { name: "Filter list name" });
        expect(mocked.listCreate).toHaveBeenCalledWith(NW_ID, "New filter list", null);
        expect(mocked.navGo).toHaveBeenCalledWith(30, null);
        expect(mocked.navSetExpanded).not.toHaveBeenCalled();
        await userEvent.clear(field);
        await userEvent.type(field, "Roadmap{Enter}");
        expect(mocked.listRename).toHaveBeenCalledWith(30, "Roadmap");
      });

      it("expands the current Space first when it is collapsed", async () => {
        const client = await renderSidebar(treeWith(), navAt(SPRINT.id, [LUM_ID]));
        createsListInto(client, { nw: { lists: [SPRINT, EPICS, list(30, "New filter list")] } });

        run("list.new");

        await screen.findByRole("textbox", { name: "Filter list name" });
        expect(mocked.listCreate).toHaveBeenCalledWith(NW_ID, "New filter list", null);
        expect(mocked.navSetExpanded).toHaveBeenCalledWith([LUM_ID, NW_ID]);
      });

      it("creates the list under Everything outside a Space, and opens it without renaming", async () => {
        await renderSidebar(treeWith(), navAt(1));

        run("list.new");

        await waitFor(() => expect(mocked.navGo).toHaveBeenCalledWith(30, null));
        expect(mocked.listCreate).toHaveBeenCalledWith(1, "New filter list", null);
        expect(mocked.navSetExpanded).not.toHaveBeenCalled();
        expect(screen.queryByRole("textbox", { name: "Filter list name" })).not.toBeInTheDocument();
      });

      it("shows an error toast and opens nothing when the list cannot be created", async () => {
        mocked.listCreate.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
        await renderSidebar(treeWith(), navAt(1));

        run("list.new");

        expect(await screen.findByText("Could not create the filter list: Disk full")).toBeInTheDocument();
        expect(mocked.navGo).not.toHaveBeenCalled();
      });

      it("runs on ⌘N", async () => {
        installCommands("main");
        await renderSidebar(treeWith(), navAt(1));
        render(<Keys />);

        await userEvent.keyboard("{Meta>}n{/Meta}");

        await waitFor(() => expect(mocked.listCreate).toHaveBeenCalledWith(1, "New filter list", null));
      });
    });

    it("withdraws every sidebar action when the sidebar unmounts", async () => {
      await renderSidebar();

      cleanup();

      expect(["go.everything", "go.pinned", "list.new"].map(run)).toEqual([false, false, false]);
    });
  });

  describe("with the bookmarks bar on", () => {
    const homeButtons = () => within(screen.getByRole("navigation", { name: "Home" })).getAllByRole("button");

    beforeEach(() => {
      mocked.modesGet.mockResolvedValue({ meEverywhere: false, bookmarksBar: true });
    });

    it("drops the Bookmarks row and the pinned lists from Home", async () => {
      const tree = treeWith();
      tree.pinnedLists = [list(22, "Epics", { count: 3 })];
      await renderSidebar(tree);

      await waitFor(() => expect(homeButtons().map((r) => r.textContent)).toEqual(["Everything42"]));
    });

    it("keeps the Recently viewed row, since only Bookmarks moves to the bar", async () => {
      await renderSidebar(withRecentlyViewed());

      await waitFor(() => expect(homeButtons().map((r) => r.textContent)).toEqual(["Everything42", "Recently viewed6"]));
    });

    it("keeps the Bookmarks row and the pinned lists while the bar is off", async () => {
      mocked.modesGet.mockResolvedValue({ meEverywhere: false, bookmarksBar: false });
      const tree = treeWith();
      tree.pinnedLists = [list(22, "Epics", { count: 3 })];
      await renderSidebar(tree);

      expect(homeButtons().map((r) => r.textContent)).toEqual(["Everything42", "Bookmarks", "Epics3"]);
    });
  });

  describe("Bookmarks row", () => {
    it("offers to show the bookmarks in the bar from its context menu", async () => {
      await renderSidebar();

      await userEvent.pointer({ keys: "[MouseRight]", target: screen.getByRole("button", { name: "Bookmarks" }) });
      await chooseFromMenu("Show in Bookmarks Bar");

      expect(mocked.modeSet).toHaveBeenCalledWith("bookmarksBar", true);
    });

    it("has no Open in New Tab", async () => {
      await renderSidebar();

      await userEvent.pointer({ keys: "[MouseRight]", target: screen.getByRole("button", { name: "Bookmarks" }) });

      expect(menuRows()).toEqual(["Show in Bookmarks Bar"]);
    });

    it("is the only Home row with that entry: the others offer a new tab only", async () => {
      await renderSidebar();

      await userEvent.pointer({ keys: "[MouseRight]", target: screen.getByRole("button", { name: named("Everything") }) });

      expect(menuRows()).toEqual(["Open in New Tab"]);
    });
  });

  describe("pinned lists", () => {
    it("show as extra Home rows after the built-in ones", async () => {
      const tree = treeWith();
      tree.pinnedLists = [list(22, "Epics", { count: 3 })];
      await renderSidebar(tree);

      const rows = within(screen.getByRole("navigation", { name: "Home" })).getAllByRole("button");
      expect(rows.map((r) => r.textContent)).toEqual(["Everything42", "Bookmarks", "Epics3"]);
    });

    it("open the list's level when clicked", async () => {
      const tree = treeWith();
      tree.pinnedLists = [list(22, "Epics", { count: 3 })];
      await renderSidebar(tree);

      await userEvent.click(within(screen.getByRole("navigation", { name: "Home" })).getByRole("button", { name: named("Epics") }));

      expect(mocked.navGo).toHaveBeenCalledWith(22, null);
    });

    it("are absent when nothing is pinned", async () => {
      await renderSidebar();

      expect(within(screen.getByRole("navigation", { name: "Home" })).getAllByRole("button")).toHaveLength(2);
    });
  });

  describe("context menu of a pinned filter list", () => {
    beforeEach(async () => {
      mocked.pinsList.mockResolvedValue(pins([pinItem({ id: 9, target: listTarget({ id: EPICS.id, name: "Epics" }) })]));
      await renderSidebar(treeWith(), navAt(null, [NW_ID]));
      await waitFor(() => expect(mocked.pinsList).toHaveBeenCalled());
    });

    it("offers Remove from Home instead of Add to Home and ends the pin", async () => {
      await waitFor(() => {
        fireEvent.contextMenu(screen.getByRole("button", { name: named("Epics") }));
        expect(screen.getByRole("menuitem", { name: "Remove from Home" })).toBeInTheDocument();
      });
      expect(screen.queryByRole("menuitem", { name: "Add to Home" })).not.toBeInTheDocument();

      await chooseFromMenu("Remove from Home");

      expect(mocked.pinRemove).toHaveBeenCalledWith(9);
    });
  });

  describe("filter list context menu", () => {
    beforeEach(async () => {
      await renderSidebar(treeWith(), navAt(null, [NW_ID]));
      fireEvent.contextMenu(await screen.findByRole("button", { name: named("Epics") }));
    });

    it("opens a menu named after the list with Rename, Icon and Color, Duplicate, Add to Home and Delete", () => {
      expect(screen.getByRole("menu", { name: "Epics" })).toBeInTheDocument();
      expect(menuRows()).toEqual(["Open in New Tab", "Rename", "Icon and Color…", "Duplicate", "Add to Home", "Copy Taskboard Link", "Delete"]);
    });

    it("copies the Taskboard link to the list and says so", async () => {
      mocked.appLink.mockResolvedValue("taskboard-debug://level/22");

      await chooseFromMenu("Copy Taskboard Link");

      await waitFor(() => expect(clipboardWrites()).toHaveBeenCalledWith("taskboard-debug://level/22"));
      expect(mocked.appLink).toHaveBeenCalledWith({ kind: "level", listId: EPICS.id, viewId: null });
      expect(await screen.findByText("Copied the Taskboard link to Epics")).toBeInTheDocument();
    });

    it("opens the Icon and color popover for the list", async () => {
      await chooseFromMenu("Icon and Color…");

      expect(await screen.findByRole("dialog", { name: "Icon and color" })).toBeInTheDocument();
      expect(mocked.navGo).not.toHaveBeenCalled();
    });

    it("adds the list to Home until removed, without a reason", async () => {
      await chooseFromMenu("Add to Home");

      expect(mocked.pinCreate).toHaveBeenCalledWith("filterList", String(EPICS.id), "untilUnpinned", null);
    });

    it("renames the list in place and sends the new name on enter", async () => {
      await chooseFromMenu("Rename");

      const field = screen.getByRole("textbox", { name: "Filter list name" });
      await userEvent.clear(field);
      await userEvent.type(field, "Backlog{Enter}");

      expect(mocked.listRename).toHaveBeenCalledWith(EPICS.id, "Backlog");
      expect(screen.queryByRole("textbox", { name: "Filter list name" })).not.toBeInTheDocument();
    });

    it("keeps the name when the rename is canceled with escape", async () => {
      await chooseFromMenu("Rename");

      await userEvent.type(screen.getByRole("textbox", { name: "Filter list name" }), "Backlog{Escape}");

      expect(mocked.listRename).not.toHaveBeenCalled();
      expect(screen.getByRole("button", { name: named("Epics") })).toBeInTheDocument();
    });

    it("duplicates the list", async () => {
      await chooseFromMenu("Duplicate");

      expect(mocked.listDuplicate).toHaveBeenCalledWith(EPICS.id);
    });

    it("asks first and deletes the list only when Delete Filter List is clicked", async () => {
      await chooseFromMenu("Delete");

      expect(await screen.findByRole("alertdialog", { name: "Delete the filter list “Epics”?" })).toBeInTheDocument();
      expect(mocked.listDelete).not.toHaveBeenCalled();
      await userEvent.click(screen.getByRole("button", { name: "Delete Filter List" }));

      await waitFor(() => expect(mocked.listDelete).toHaveBeenCalledWith(EPICS.id));
      expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
    });

    it("keeps the list when the deletion is canceled", async () => {
      await chooseFromMenu("Delete");

      await userEvent.click(await screen.findByRole("button", { name: "Cancel" }));

      expect(mocked.listDelete).not.toHaveBeenCalled();
      expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
    });
  });

  describe("filter list look", () => {
    const changeLook = (name: string) => screen.findByRole("button", { name: `Icon and color of ${name}` });
    const withList = (patch: Partial<ListNode>) => treeWith({ nw: { lists: [list(21, "Current sprint", patch), EPICS] } });
    const atEpics = navAt(EPICS.id, [NW_ID]);
    const atSprint = navAt(SPRINT.id, [NW_ID]);


    it("opens the Icon and color dialog from the current list's icon button without opening the list", async () => {
      await renderSidebar(treeWith(), atEpics);

      await userEvent.click(await changeLook("Epics"));

      const dialog = screen.getByRole("dialog", { name: "Icon and color" });
      expect(within(dialog).getByRole("radiogroup", { name: "Icon" })).toBeInTheDocument();
      expect(within(dialog).getByRole("radiogroup", { name: "Color" })).toBeInTheDocument();
      expect(mocked.navGo).not.toHaveBeenCalled();
    });

    it("opens another list from its icon button instead of editing its look", async () => {
      await renderSidebar(treeWith(), atSprint);

      await userEvent.click(await changeLook("Epics"));

      expect(mocked.navGo).toHaveBeenCalledWith(EPICS.id, null);
      expect(screen.queryByRole("dialog", { name: "Icon and color" })).not.toBeInTheDocument();
    });

    it("marks the list's own icon and color as the current ones", async () => {
      await renderSidebar(withList({ icon: "rocket", color: "4" }), atSprint);

      await userEvent.click(await changeLook("Current sprint"));

      expect(screen.getByRole("radio", { name: "rocket", checked: true })).toBeInTheDocument();
      expect(screen.getByRole("radio", { name: "Teal", checked: true })).toBeInTheDocument();
    });

    it("checks No color for a list without a color", async () => {
      await renderSidebar(treeWith(), atEpics);

      await userEvent.click(await changeLook("Epics"));

      expect(screen.getByRole("radio", { name: "No color", checked: true })).toBeInTheDocument();
      expect(within(screen.getByRole("radiogroup", { name: "Icon" })).queryAllByRole("radio", { checked: true })).toHaveLength(0);
    });

    it("lists No color first among the colors", async () => {
      await renderSidebar(treeWith(), atEpics);

      await userEvent.click(await changeLook("Epics"));

      const names = within(screen.getByRole("radiogroup", { name: "Color" })).getAllByRole("radio").map((r) => r.getAttribute("aria-label"));
      expect(names.slice(0, 2)).toEqual(["No color", "Blue"]);
      expect(names).toHaveLength(13);
    });

    it("saves the picked icon, keeping the color, and leaves the dialog open", async () => {
      await renderSidebar(withList({ color: "4" }), atSprint);
      await userEvent.click(await changeLook("Current sprint"));

      await userEvent.click(screen.getByRole("radio", { name: "check circle" }));

      expect(mocked.listSetLook).toHaveBeenCalledWith(21, "check-circle", "4");
      expect(screen.getByRole("dialog", { name: "Icon and color" })).toBeInTheDocument();
    });

    it("saves the picked color, keeping the icon", async () => {
      await renderSidebar(withList({ icon: "rocket" }), atSprint);
      await userEvent.click(await changeLook("Current sprint"));

      await userEvent.click(screen.getByRole("radio", { name: "Red" }));

      expect(mocked.listSetLook).toHaveBeenCalledWith(21, "rocket", "6");
    });

    it("saves no color when No color is picked, keeping the icon", async () => {
      await renderSidebar(withList({ icon: "rocket", color: "6" }), atSprint);
      await userEvent.click(await changeLook("Current sprint"));

      await userEvent.click(screen.getByRole("radio", { name: "No color" }));

      expect(mocked.listSetLook).toHaveBeenCalledWith(21, "rocket", null);
    });

    it("saves no icon on Reset, keeping the color", async () => {
      await renderSidebar(withList({ icon: "rocket", color: "6" }), atSprint);
      await userEvent.click(await changeLook("Current sprint"));

      await userEvent.click(screen.getByRole("button", { name: "Reset" }));

      expect(mocked.listSetLook).toHaveBeenCalledWith(21, null, "6");
    });

    it("saves a typed letter or emoji, keeping the color", async () => {
      await renderSidebar(withList({ color: "2" }), atSprint);
      await userEvent.click(await changeLook("Current sprint"));

      await userEvent.click(screen.getByRole("radio", { name: "Letter or emoji" }));
      await userEvent.type(screen.getByRole("textbox", { name: "Letter or emoji" }), "q{Enter}");

      expect(mocked.listSetLook).toHaveBeenCalledWith(21, "q", "2");
    });

    it("shows an error toast when the look cannot be saved", async () => {
      mocked.listSetLook.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      await renderSidebar(treeWith(), atEpics);
      await userEvent.click(await changeLook("Epics"));

      await userEvent.click(screen.getByRole("radio", { name: "star" }));

      expect(await screen.findByText("Could not change the icon: Disk full")).toBeInTheDocument();
    });
  });

  describe("Space context menu", () => {
    beforeEach(async () => {
      await renderSidebar();
      fireEvent.contextMenu(spaceButton("Website relaunch"));
    });

    it("opens a menu named after the Space with Rename, Icon and Color, Client label, Space Settings and Stop tracking", () => {
      expect(screen.getByRole("menu", { name: "Website relaunch" })).toBeInTheDocument();
      expect(menuRows()).toEqual(["Open in New Tab", "Rename", "Icon and Color…", "Client label…", "Space Settings…", "Copy Taskboard Link", "Stop tracking"]);
    });

    it("copies the Taskboard link to the Space and says so", async () => {
      mocked.appLink.mockResolvedValue("taskboard-debug://level/11");

      await chooseFromMenu("Copy Taskboard Link");

      await waitFor(() => expect(clipboardWrites()).toHaveBeenCalledWith("taskboard-debug://level/11"));
      expect(mocked.appLink).toHaveBeenCalledWith({ kind: "level", listId: NW_ID, viewId: null });
      expect(await screen.findByText("Copied the Taskboard link to Website relaunch")).toBeInTheDocument();
    });

    it("opens the Space's settings sheet", async () => {
      await chooseFromMenu("Space Settings…");

      expect(useStore.getState().spaceSheet).toBe("10001");
      expect(mocked.runCommand).not.toHaveBeenCalled();
    });

    it("renames the Space in place, keeping its icon, color and client", async () => {
      await chooseFromMenu("Rename");

      const field = screen.getByRole("textbox", { name: "Space name" });
      await userEvent.clear(field);
      await userEvent.type(field, "Public site{Enter}");

      expect(mocked.spaceUpdate).toHaveBeenCalledWith("10001", { name: "Public site", icon: "R", color: "3", client: "Northwind" });
    });

    it("does not rename the Space when escape is pressed", async () => {
      await chooseFromMenu("Rename");

      await userEvent.type(screen.getByRole("textbox", { name: "Space name" }), "Public site{Escape}");

      expect(mocked.spaceUpdate).not.toHaveBeenCalled();
    });

    it.each([
      ["Icon and Color…", "Icon and color"],
      ["Client label…", "Client label"],
    ])("opens the %s dialog", async (entry, dialog) => {
      await chooseFromMenu(entry);

      expect(await screen.findByRole("dialog", { name: dialog })).toBeInTheDocument();
    });

    it("asks first and stops tracking the project only when Stop Tracking is clicked", async () => {
      await chooseFromMenu("Stop tracking");

      expect(await screen.findByRole("alertdialog", { name: "Stop tracking “Website relaunch”?" })).toBeInTheDocument();
      expect(mocked.projectTrack).not.toHaveBeenCalled();
      await userEvent.click(screen.getByRole("button", { name: "Stop Tracking" }));

      await waitFor(() => expect(mocked.projectTrack).toHaveBeenCalledWith("10001", false));
    });

    it("keeps tracking the project when the question is canceled", async () => {
      await chooseFromMenu("Stop tracking");

      await userEvent.click(await screen.findByRole("button", { name: "Cancel" }));

      expect(mocked.projectTrack).not.toHaveBeenCalled();
    });
  });

  describe("clicking a selected row", () => {
    const iconOf = (name: string) => screen.getByRole("button", { name: `Icon and color of ${name}` });

    describe("filter list", () => {
      it("starts the inline rename on the current list and saves the new name", async () => {
        await renderSidebar(treeWith(), navAt(EPICS.id, [NW_ID]));

        await userEvent.click(await screen.findByRole("button", { name: named("Epics") }));
        const field = screen.getByRole("textbox", { name: "Filter list name" });
        await userEvent.clear(field);
        await userEvent.type(field, "Backlog{Enter}");

        expect(mocked.listRename).toHaveBeenCalledWith(EPICS.id, "Backlog");
        expect(mocked.navGo).not.toHaveBeenCalled();
      });

      it("stays marked with aria-current while it is renamed", async () => {
        await renderSidebar(treeWith(), navAt(EPICS.id, [NW_ID]));

        await userEvent.click(await screen.findByRole("button", { name: named("Epics") }));

        expect(screen.getByRole("textbox", { name: "Filter list name" }).closest("[aria-current]")).toHaveAttribute("aria-current", "page");
      });

      it("opens another list without renaming it", async () => {
        await renderSidebar(treeWith(), navAt(SPRINT.id, [NW_ID]));

        await userEvent.click(await screen.findByRole("button", { name: named("Epics") }));

        expect(mocked.navGo).toHaveBeenCalledWith(EPICS.id, null);
        expect(screen.queryByRole("textbox", { name: "Filter list name" })).not.toBeInTheDocument();
      });

      it("titles the current list's name 'Click to rename' while no Issue view is open", async () => {
        await renderSidebar(treeWith(), navAt(EPICS.id, [NW_ID]));

        expect(await screen.findByRole("button", { name: named("Epics") })).toHaveAttribute("title", "Click to rename");
      });

      describe("with the Issue view open", () => {
        const openIssueAt = (listId: number, related: string[] = []) =>
          act(() => {
            useStore.getState().openIssue("10001", { listId, viewId: 0 });
            related.forEach((id) => useStore.getState().openRelated(id));
          });

        it("closes the Issue view and does not rename the current list", async () => {
          await renderSidebar(treeWith(), navAt(EPICS.id, [NW_ID]));
          openIssueAt(EPICS.id);

          await userEvent.click(await screen.findByRole("button", { name: named("Epics") }));

          expect(useStore.getState().issueView).toBeNull();
          expect(screen.queryByRole("textbox", { name: "Filter list name" })).not.toBeInTheDocument();
        });

        it("closes the Issue view even with several issues on its stack", async () => {
          await renderSidebar(treeWith(), navAt(EPICS.id, [NW_ID]));
          openIssueAt(EPICS.id, ["10002", "10003"]);

          await userEvent.click(await screen.findByRole("button", { name: named("Epics") }));

          expect(useStore.getState().issueView).toBeNull();
        });

        it("retitles the current list's name 'Back to the view' and back to 'Click to rename' once closed", async () => {
          await renderSidebar(treeWith(), navAt(EPICS.id, [NW_ID]));
          openIssueAt(EPICS.id);

          const name = await screen.findByRole("button", { name: named("Epics") });
          expect(name).toHaveAttribute("title", "Back to the view");
          await userEvent.click(name);

          expect(name).toHaveAttribute("title", "Click to rename");
        });

        it("still opens another list", async () => {
          await renderSidebar(treeWith(), navAt(SPRINT.id, [NW_ID]));
          openIssueAt(SPRINT.id);

          await userEvent.click(await screen.findByRole("button", { name: named("Epics") }));

          expect(mocked.navGo).toHaveBeenCalledWith(EPICS.id, null);
          expect(screen.queryByRole("textbox", { name: "Filter list name" })).not.toBeInTheDocument();
        });
      });
    });

    describe("Space", () => {
      it("titles the current Space's name 'Click to rename' while no Issue view is open", async () => {
        await renderSidebar(treeWith(), navAt(NW_ID));

        expect(await screen.findByRole("button", { name: named("Website relaunch"), current: "page" })).toHaveAttribute("title", "Click to rename");
      });

      describe("with the Issue view open", () => {
        const openIssueAt = (listId: number, related: string[] = []) =>
          act(() => {
            useStore.getState().openIssue("10001", { listId, viewId: 0 });
            related.forEach((id) => useStore.getState().openRelated(id));
          });

        it("closes the Issue view and does not rename the current Space", async () => {
          await renderSidebar(treeWith(), navAt(NW_ID));
          openIssueAt(NW_ID);

          await userEvent.click(await screen.findByRole("button", { name: named("Website relaunch"), current: "page" }));

          expect(useStore.getState().issueView).toBeNull();
          expect(screen.queryByRole("textbox", { name: "Space name" })).not.toBeInTheDocument();
        });

        it("closes the Issue view even with several issues on its stack", async () => {
          await renderSidebar(treeWith(), navAt(NW_ID));
          openIssueAt(NW_ID, ["10002", "10003"]);

          await userEvent.click(await screen.findByRole("button", { name: named("Website relaunch"), current: "page" }));

          expect(useStore.getState().issueView).toBeNull();
        });

        it("retitles the current Space's name 'Back to the view' and back to 'Click to rename' once closed", async () => {
          await renderSidebar(treeWith(), navAt(NW_ID));
          openIssueAt(NW_ID);

          const name = await screen.findByRole("button", { name: named("Website relaunch"), current: "page" });
          expect(name).toHaveAttribute("title", "Back to the view");
          await userEvent.click(name);

          expect(name).toHaveAttribute("title", "Click to rename");
        });

        it("still opens another Space", async () => {
          await renderSidebar(treeWith(), navAt(NW_ID));
          openIssueAt(NW_ID);

          await userEvent.click(spaceButton("Northwind support"));

          expect(mocked.navGo).toHaveBeenCalledWith(NWS_ID, null);
          expect(screen.queryByRole("textbox", { name: "Space name" })).not.toBeInTheDocument();
        });
      });

      it("starts the inline rename on the current Space and saves the new name", async () => {
        await renderSidebar(treeWith(), navAt(NW_ID));
        const name = await screen.findByRole("button", { name: named("Website relaunch"), current: "page" });

        await userEvent.click(name);
        const field = screen.getByRole("textbox", { name: "Space name" });
        await userEvent.clear(field);
        await userEvent.type(field, "Public site{Enter}");

        expect(mocked.spaceUpdate).toHaveBeenCalledWith("10001", { name: "Public site", icon: "R", color: "3", client: "Northwind" });
        expect(mocked.navGo).not.toHaveBeenCalled();
      });

      it("stays marked with aria-current while it is renamed", async () => {
        await renderSidebar(treeWith(), navAt(NW_ID));

        await userEvent.click(await screen.findByRole("button", { name: named("Website relaunch"), current: "page" }));

        expect(screen.getByRole("textbox", { name: "Space name" }).closest("[aria-current]")).toHaveAttribute("aria-current", "page");
      });

      it("opens another Space by its name without renaming it", async () => {
        await renderSidebar(treeWith(), navAt(NW_ID));

        await userEvent.click(spaceButton("Northwind support"));

        expect(mocked.navGo).toHaveBeenCalledWith(NWS_ID, null);
        expect(screen.queryByRole("textbox", { name: "Space name" })).not.toBeInTheDocument();
      });

      it("opens the Icon and color popover from the current Space's tile", async () => {
        await renderSidebar(treeWith(), navAt(NW_ID));

        await userEvent.click(await screen.findByRole("button", { name: "Icon and color of Website relaunch" }));

        expect(screen.getByRole("dialog", { name: "Icon and color" })).toBeInTheDocument();
        expect(mocked.navGo).not.toHaveBeenCalled();
      });

      it("opens another Space from its tile instead of editing its look", async () => {
        await renderSidebar(treeWith(), navAt(NW_ID));

        await userEvent.click(iconOf("Northwind support"));

        expect(mocked.navGo).toHaveBeenCalledWith(NWS_ID, null);
        expect(screen.queryByRole("dialog", { name: "Icon and color" })).not.toBeInTheDocument();
      });

      it("saves the picked color for the current Space, keeping its name and client", async () => {
        await renderSidebar(treeWith(), navAt(NW_ID));
        await userEvent.click(await screen.findByRole("button", { name: "Icon and color of Website relaunch" }));

        await userEvent.click(screen.getByRole("radio", { name: "Red" }));

        expect(mocked.spaceUpdate).toHaveBeenCalledWith("10001", { name: null, icon: "R", color: "6", client: "Northwind" });
      });
    });
  });

  describe("layout", () => {
    it("scrolls the Home and Spaces navigations in one box", async () => {
      await renderSidebar();
      const sidebar = screen.getByRole("complementary", { name: "Sidebar" });

      const scrollers = sidebar.querySelectorAll<HTMLElement>(".scroller");
      expect(scrollers).toHaveLength(1);
      expect(scrollers[0]).toContainElement(screen.getByRole("navigation", { name: "Home" }));
      expect(scrollers[0]).toContainElement(screen.getByRole("navigation", { name: "Spaces" }));
    });

    it("keeps the Search and Settings buttons outside the scrolling box", async () => {
      await renderSidebar();
      const scroller = screen.getByRole("complementary", { name: "Sidebar" }).querySelector<HTMLElement>(".scroller");

      expect(scroller).not.toContainElement(screen.getByRole("button", { name: /^Search/ }));
      expect(scroller).not.toContainElement(screen.getByRole("button", { name: "Settings" }));
    });
  });

  describe("footer", () => {
    it("opens Settings from the Settings button", async () => {
      await renderSidebar();

      await userEvent.click(screen.getByRole("button", { name: "Settings" }));

      expect(mocked.runCommand).toHaveBeenCalledWith("app:settings");
    });

    it("leaves the sync state to the status bar", async () => {
      await renderSidebar();
      await screen.findByRole("button", { name: "Settings" });

      expect(screen.queryByRole("button", { name: "Not synced yet" })).not.toBeInTheDocument();
    });
  });

  describe("drag to reorder", () => {
    let rects: { mockRestore: () => void };

    // Items are 40px tall, stacked from the top by their drag index.
    beforeEach(() => {
      rects = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
        const index = this.getAttribute("data-drag-index");
        const top = index === null ? 0 : Number(index) * 40;
        const height = index === null ? 0 : 40;
        return { top, bottom: top + height, height, left: 0, right: 0, width: 0, x: 0, y: top, toJSON: () => ({}) };
      });
    });

    afterEach(() => rects.mockRestore());

    function drag(target: HTMLElement, from: number, to: number) {
      fireEvent.pointerDown(target, { button: 0, clientY: from });
      fireEvent.pointerMove(target, { buttons: 1, clientY: to });
      fireEvent.pointerUp(target);
    }

    it("moves a Space to the index it is dropped at", async () => {
      await renderSidebar();

      drag(spaceButton("Website relaunch"), 10, 70);

      expect(mocked.spaceMove).toHaveBeenCalledWith("10001", 1);
    });

    it("moves a filter list to the index it is dropped at", async () => {
      await renderSidebar(treeWith(), navAt(null, [NW_ID]));

      drag(await screen.findByRole("button", { name: named("Current sprint") }), 10, 100);

      expect(mocked.listMove).toHaveBeenCalledWith(SPRINT.id, 1);
    });

    it("swallows the click that ends a drag", async () => {
      await renderSidebar();
      const button = spaceButton("Website relaunch");

      drag(button, 10, 70);
      fireEvent.click(button);

      expect(mocked.navGo).not.toHaveBeenCalled();
    });

    it("treats a press that barely moves as a click", async () => {
      await renderSidebar();
      const button = spaceButton("Website relaunch");

      drag(button, 10, 12);
      fireEvent.click(button);

      expect(mocked.spaceMove).not.toHaveBeenCalled();
      expect(mocked.navGo).toHaveBeenCalledWith(NW_ID, null);
    });

    it("moves nothing when dropped where it already is", async () => {
      await renderSidebar();

      drag(spaceButton("Website relaunch"), 10, 30);

      expect(mocked.spaceMove).not.toHaveBeenCalled();
    });

    it("ignores a press with a secondary button", async () => {
      await renderSidebar();
      const button = spaceButton("Website relaunch");

      fireEvent.pointerDown(button, { button: 2, clientY: 10 });
      fireEvent.pointerMove(button, { buttons: 1, clientY: 70 });
      fireEvent.pointerUp(button);

      expect(mocked.spaceMove).not.toHaveBeenCalled();
    });
  });
});
