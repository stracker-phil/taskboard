import { QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { type MenuEntry, registerPageCommands, setUsageRecorder } from "@burrow/ui";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type IssueHit, type ListNode, type MenuCommand, type Nav, type PaletteResults, type SavedSearch, type SidebarTree } from "../api";
import { installCommands, useCommandKeys } from "../commands";
import { createQueryClient } from "../queries/queryClient";
import { NAV_KEY, SIDEBAR_KEY } from "../queries/sidebar";
import { resetStore, useStore } from "../state/store";
import { clipboardWrites } from "../test/clipboard";
import { connectionView } from "../test/jira";
import { metaClick, metaShiftClick } from "../test/modifierClick";
import { nav } from "../test/nav";
import { issueHit, listHit, menuCommand, parts, savedSearch, viewHit } from "../test/palette";
import { sidebarTree, space } from "../test/spaces";
import { CommandPalette } from "./CommandPalette";
import { usePaletteMenu, type PaletteMenu } from "./menus";

const mocked = vi.mocked(api, true);

const SPRINT: ListNode = { id: 21, kind: "list", name: "Current sprint", count: null, ownConditions: 1, description: "", error: null, icon: null, color: null };
const TREE: SidebarTree = sidebarTree([space({ lists: [SPRINT] })]);
const NW_ID = 11;
const NEW_LIST_ID = 31;

interface Setup {
  results?: Partial<PaletteResults>;
  tree?: SidebarTree;
  location?: Nav["location"];
  siteUrl?: string;
  /** What the Rust menus offer. */
  menu?: MenuCommand[];
  /** A part of the page's own menus. */
  pageMenu?: PaletteMenu;
  saved?: SavedSearch[];
  /** Searches remembered earlier, newest first. */
  recent?: string[];
}

function Keys() {
  useCommandKeys();
  return null;
}

function PageMenu({ menu }: { menu: PaletteMenu }) {
  usePaletteMenu("test.menu", menu);
  return null;
}

async function renderPalette({ results = {}, tree = TREE, location = null, siteUrl = "", menu = [], pageMenu, saved = [], recent = [] }: Setup = {}) {
  mocked.savedSearches.mockResolvedValue(saved);
  mocked.recentSearches.mockResolvedValue(recent);
  mocked.searchRemember.mockImplementation(async (text) => [text, ...recent.filter((r) => r !== text)]);
  mocked.searchForget.mockImplementation(async (text) => recent.filter((r) => r !== text));
  mocked.paletteQuery.mockResolvedValue({ issues: [], lists: [], views: [], ...results });
  mocked.sidebarTree.mockResolvedValue(tree);
  mocked.navCurrent.mockResolvedValue(nav(location));
  mocked.connectionGet.mockResolvedValue(connectionView({ siteUrl }));
  mocked.menuCommands.mockResolvedValue(menu);
  mocked.listCreate.mockResolvedValue(NEW_LIST_ID);
  const client = createQueryClient();
  render(
    <QueryClientProvider client={client}>
      <Keys />
      {pageMenu && <PageMenu menu={pageMenu} />}
      <CommandPalette />
    </QueryClientProvider>,
  );
  if (useStore.getState().paletteOpen) {
    await waitFor(() => {
      expect(client.getQueryData(SIDEBAR_KEY)).toBeDefined();
      expect(client.getQueryData(NAV_KEY)).toBeDefined();
      expect(client.getQueryData(["menuCommands"])).toBeDefined();
      expect(client.getQueryData(["savedSearches"])).toBeDefined();
      expect(client.getQueryData(["recentSearches"])).toBeDefined();
    });
  }
  return client;
}

/** Opens the palette after the page has mounted, as ⌘K does, so the page's menus are registered. */
async function openOnPage(setup: Setup) {
  resetStore({ paletteOpen: false });
  await renderPalette(setup);
  act(() => useStore.getState().setPaletteOpen(true));
  await screen.findByRole("dialog", { name: "Command palette" });
}

const input = () => screen.getByRole<HTMLInputElement>("combobox");
const section = (caption: string) => screen.getByRole("group", { name: caption });
const options = (caption?: string) => within(caption ? section(caption) : screen.getByRole("listbox")).getAllByRole("option");
const headings = () => screen.queryAllByRole("group").map((g) => document.getElementById(g.getAttribute("aria-labelledby") ?? "")?.textContent ?? "");
/** The key caps of a row's shortcut, one per key. */
const keycaps = (row: HTMLElement) => within(row).getAllByText(/.+/, { selector: "kbd" }).map((k) => k.textContent);

async function search(text: string) {
  await userEvent.type(input(), text);
}

const FILE_MENU = [menuCommand(), menuCommand({ label: "Full sync", command: "sync:full" })];
const items = (count: number, menu = "Go"): MenuCommand[] => Array.from({ length: count }, (_, i) => menuCommand({ menu, label: `Item ${i + 1}`, command: `bus:${i + 1}` }));

beforeEach(() => {
  vi.clearAllMocks();
  setUsageRecorder((event) => api.usageRecord(event));
  resetStore({ paletteOpen: true });
  installCommands("main");
});

afterEach(() => setUsageRecorder(null));

describe("CommandPalette", () => {
  describe("opening", () => {
    it("shows nothing while closed", async () => {
      resetStore({ paletteOpen: false });
      await renderPalette();

      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });

    it("shows the command palette with a focused search field when open", async () => {
      await renderPalette();

      expect(screen.getByRole("dialog", { name: "Command palette" })).toBeInTheDocument();
      expect(input()).toHaveFocus();
    });

    it("opens on ⌘K", async () => {
      resetStore({ paletteOpen: false });
      await renderPalette();
      await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith("keybindings_changed", expect.any(Function)));

      await userEvent.keyboard("{Meta>}k{/Meta}");

      expect(await screen.findByRole("dialog", { name: "Command palette" })).toBeInTheDocument();
    });

    it("opens with the given text typed in and shows its results at once", async () => {
      resetStore({ paletteOpen: false });
      await renderPalette({ results: { issues: [issueHit()], lists: [] } });

      act(() => useStore.getState().setPaletteOpen(true, "contact"));

      expect(await screen.findByRole("option", { name: /NW-43/ })).toBeInTheDocument();
      expect(input()).toHaveValue("contact");
    });

    it("opens by hand with an empty field", async () => {
      resetStore({ paletteOpen: false });
      await renderPalette();

      act(() => useStore.getState().setPaletteOpen(true));

      expect(await screen.findByRole("combobox")).toHaveValue("");
    });

    it("closes on Escape", async () => {
      await renderPalette();

      await userEvent.keyboard("{Escape}");

      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
      expect(useStore.getState().paletteOpen).toBe(false);
    });

  });

  describe("without text", () => {
    it("offers the three prefixes to narrow to, and no results", async () => {
      await renderPalette({ results: { issues: [issueHit()], lists: [listHit()] }, menu: FILE_MENU });

      expect(headings()).toEqual(["Narrow to"]);
      expect(options("Narrow to").map((o) => o.textContent)).toEqual([
        expect.stringContaining("Commands"),
        expect.stringContaining("Issues"),
        expect.stringContaining("Lists"),
      ]);
      expect(mocked.paletteQuery).not.toHaveBeenCalled();
    });

    it.each([
      ["Commands", ">", "Run a menu command or a view option"],
      ["Issues", "#", "Find an issue by key or text"],
      ["Lists", "/", "Go to a Space or a filter list"],
    ])("puts the %s prefix into the field when its row is clicked, and stays open", async (label, char, placeholder) => {
      await renderPalette();

      await userEvent.click(within(section("Narrow to")).getByRole("option", { name: new RegExp(label) }));

      expect(input()).toHaveValue(char);
      expect(input()).toHaveFocus();
      expect(input()).toHaveAttribute("placeholder", placeholder);
      expect(screen.getByRole("dialog")).toBeInTheDocument();
    });

    it("puts the selected prefix into the field on ↩", async () => {
      await renderPalette();

      await userEvent.keyboard("{ArrowDown}{Enter}");

      expect(input()).toHaveValue("#");
    });

    it("searches all kinds under the default placeholder", async () => {
      await renderPalette();

      expect(input()).toHaveAttribute("placeholder", "Search issues, lists and commands");
      expect(input()).toHaveAccessibleName("Search issues, lists and commands");
    });
  });

  describe("footer prefix buttons", () => {
    it("has one button per prefix, none pressed at first", async () => {
      await renderPalette();

      expect(screen.getByRole("button", { name: /Commands/, pressed: false })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: /Issues/, pressed: false })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: /Lists/, pressed: false })).toBeInTheDocument();
    });

    it("narrows to the clicked prefix and marks it pressed", async () => {
      await renderPalette();

      await userEvent.click(screen.getByRole("button", { name: /Issues/ }));

      expect(input()).toHaveValue("#");
      expect(screen.getByRole("button", { name: /Issues/ })).toHaveAttribute("aria-pressed", "true");
    });

    it("clears the field when the active prefix is clicked again", async () => {
      await renderPalette();
      await userEvent.click(screen.getByRole("button", { name: /Lists/ }));

      await userEvent.click(screen.getByRole("button", { name: /Lists/ }));

      expect(input()).toHaveValue("");
      expect(screen.getByRole("button", { name: /Lists/ })).toHaveAttribute("aria-pressed", "false");
    });

    it("swaps the prefix when another button is clicked", async () => {
      await renderPalette();
      await search("#form");

      await userEvent.click(screen.getByRole("button", { name: /Commands/ }));

      expect(input()).toHaveValue(">");
    });
  });

  describe("searching", () => {
    it("asks Rust for the typed text in every kind", async () => {
      await renderPalette();

      await search("contact");

      await waitFor(() => expect(mocked.paletteQuery).toHaveBeenLastCalledWith("contact", "all"));
    });

    it("asks once for text typed in a burst, not for each prefix", async () => {
      await renderPalette();

      await userEvent.type(input(), "abc", { delay: null });

      await waitFor(() => expect(mocked.paletteQuery).toHaveBeenCalledWith("abc", "all"));
      expect(mocked.paletteQuery.mock.calls.map(([text]) => text)).toEqual(["abc"]);
    });

    it("keeps the previous results listed while the next ones load", async () => {
      await renderPalette({ results: { issues: [issueHit()], lists: [] } });
      await search("contact");
      await screen.findByRole("option", { name: /NW-43/ });
      mocked.paletteQuery.mockReturnValue(new Promise(() => {}));

      await userEvent.type(input(), "s");
      await waitFor(() => expect(mocked.paletteQuery).toHaveBeenLastCalledWith("contacts", "all"));

      expect(screen.getByRole("option", { name: /NW-43/ })).toBeInTheDocument();
    });

    it("lists an issue with its key, summary, status and the matched words in bold", async () => {
      await renderPalette({ results: { issues: [issueHit({ summary: parts("Fix the ", ["contact"], " form") })], lists: [] } });

      await search("contact");

      const option = await screen.findByRole("option", { name: /NW-43/ });
      expect(within(option).getByText("contact").tagName).toBe("STRONG");
      expect(option.textContent).toContain("Fix the contact form");
      expect(within(option).getByText("In Progress")).toBeInTheDocument();
      expect(within(option).queryByText("gone")).not.toBeInTheDocument();
    });

    it("names an issue row by its key and plain summary", async () => {
      await renderPalette({ results: { issues: [issueHit({ summary: parts("Fix the ", ["contact"], " form") })], lists: [] } });

      await search("contact");

      expect(await screen.findByRole("option", { name: "NW-43 Fix the contact form" })).toBeInTheDocument();
    });

    it("lists a filter list under its Space's name", async () => {
      await renderPalette({ results: { issues: [], lists: [listHit()] } });

      await search("sprint");

      const row = await screen.findByRole("option", { name: /Current sprint/ });
      expect(within(row).getByText("Website relaunch › Current sprint")).toBeInTheDocument();
      expect(within(row).getByText("filter list")).toBeInTheDocument();
    });

    it("lists a Space by its name", async () => {
      await renderPalette({ results: { issues: [], lists: [listHit({ id: NW_ID, name: "Website relaunch", isSpace: true })] } });

      await search("website");

      const row = await screen.findByRole("option", { name: /Website relaunch/ });
      expect(within(row).getByText("Website relaunch")).toBeInTheDocument();
      expect(within(row).getByText("Space")).toBeInTheDocument();
    });

    it("lists a list outside any Space by its name alone", async () => {
      await renderPalette({ results: { issues: [], lists: [listHit({ id: 2, name: "Unread", projectId: null })] } });

      await search("recent");

      expect(within(await screen.findByRole("option", { name: /Unread/ })).getByText("Unread")).toBeInTheDocument();
    });

    it("lists a view after the lists, as Space › list › view", async () => {
      await renderPalette({ results: { lists: [listHit()], views: [viewHit()] } });

      await search("board");

      await screen.findByRole("option", { name: /Sprint board/ });
      const rows = options("Filter lists");
      expect(rows.map((o) => o.textContent)).toEqual([expect.stringContaining("Current sprint"), expect.stringContaining("Sprint board")]);
      expect(within(rows[1]).getByText("Website relaunch › Current sprint › Sprint board")).toBeInTheDocument();
      expect(within(rows[1]).getByText("view")).toBeInTheDocument();
    });

    it("lists a view of a Space as Space › view", async () => {
      const hit = viewHit({ list: listHit({ id: NW_ID, name: "Website relaunch", isSpace: true }), name: "All issues", layout: "list" });
      await renderPalette({ results: { views: [hit] } });

      await search("all");

      const row = await screen.findByRole("option", { name: /Website relaunch › All issues/ });
      expect(within(row).getByText("Website relaunch › All issues")).toBeInTheDocument();
    });

    it("offers to save the text as a filter list", async () => {
      await renderPalette();

      await search("contact");

      expect(screen.getByRole("option", { name: /Save “contact” as a filter list/ })).toBeInTheDocument();
    });

    it("lists the commands that match the text with their menu and key, and keeps the save entry", async () => {
      await renderPalette({ menu: [menuCommand({ accelerator: "CmdOrCtrl+Shift+R" }), ...FILE_MENU.slice(1)] });

      await search("refresh");

      const refresh = screen.getByRole("option", { name: /Refresh now/ });
      expect(within(refresh).getByText("File")).toBeInTheDocument();
      expect(keycaps(refresh)).toEqual(["⇧", "⌘", "R"]);
      expect(screen.getByRole("option", { name: /Save “refresh”/ })).toBeInTheDocument();
      expect(screen.queryByRole("option", { name: /Full sync/ })).not.toBeInTheDocument();
    });

    it("shows at most six matching commands", async () => {
      await renderPalette({ menu: items(8) });

      await search("item");

      expect(options("Commands").filter((o) => /^Item/.test(o.textContent ?? ""))).toHaveLength(6);
    });

    it("ranks a command starting with the text before one that only has it in a word", async () => {
      await renderPalette({ menu: [menuCommand({ label: "Show sidebar", command: "a" }), menuCommand({ label: "Sidebar tools", command: "b" })] });

      await search("side");

      const names = options("Commands").map((o) => o.textContent ?? "");
      expect(names.findIndex((n) => n.startsWith("Sidebar tools"))).toBeLessThan(names.findIndex((n) => n.startsWith("Show sidebar")));
    });

    it("finds a command by an abbreviation of its letters", async () => {
      await renderPalette({ menu: [menuCommand({ label: "Toggle Sidebar", command: "a" })] });

      await search("tsb");

      expect(screen.getByRole("option", { name: /Toggle Sidebar/ })).toBeInTheDocument();
    });

    it("offers to open the first issue in Jira when a site is connected", async () => {
      await renderPalette({ results: { issues: [issueHit()], lists: [] }, siteUrl: "https://example.atlassian.net/" });

      await search("contact");

      const open = await screen.findByRole("option", { name: /Open NW-43 in Jira/ });
      expect(keycaps(open)).toEqual(["⌘", "↩"]);
    });

    it("names the highlighted issue in the Jira action, and keeps it when a command row is highlighted next", async () => {
      const issues = [issueHit({ id: "10001", key: "NW-1" }), issueHit({ id: "10002", key: "NW-2" })];
      await renderPalette({ results: { issues, lists: [] }, siteUrl: "https://example.atlassian.net/" });
      await search("contact");
      await screen.findByRole("option", { name: /Open NW-1 in Jira/ });

      await userEvent.keyboard("{ArrowDown}");

      expect(await screen.findByRole("option", { name: /Open NW-2 in Jira/ })).toBeInTheDocument();
      expect(screen.queryByRole("option", { name: /Open NW-1 in Jira/ })).not.toBeInTheDocument();

      await userEvent.keyboard("{ArrowDown}");

      expect(screen.getByRole("option", { name: /Open NW-2 in Jira/ })).toHaveAttribute("aria-selected", "true");
      expect(screen.queryByRole("option", { name: /Open NW-1 in Jira/ })).not.toBeInTheDocument();
    });

    describe("counts line", () => {
      it("counts the issues, lists and commands shown", async () => {
        await renderPalette({ results: { issues: [issueHit()], lists: [listHit()] }, menu: FILE_MENU });

        await search("refresh");

        expect(await screen.findByText("1 issue · 1 list · 2 commands")).toBeInTheDocument();
      });

      it("counts a view as a list", async () => {
        await renderPalette({ results: { issues: [issueHit()], lists: [listHit()], views: [viewHit()] } });

        await search("sprint");

        expect(await screen.findByText("1 issue · 2 lists · 1 command")).toBeInTheDocument();
      });

      it("leaves out a kind that has no rows", async () => {
        await renderPalette({ results: { issues: [issueHit()], lists: [listHit()] } });

        await search("#contact");

        expect(await screen.findByText("1 issue · 1 command")).toBeInTheDocument();
      });

      it("counts only commands under the > prefix", async () => {
        await renderPalette({ results: { issues: [issueHit()], lists: [listHit()] }, menu: FILE_MENU });

        await search(">refresh");

        expect(await screen.findByText("1 command")).toBeInTheDocument();
      });

      it("shows no counts when there are no rows", async () => {
        await renderPalette({ menu: FILE_MENU });

        await search(">qqqq");

        await screen.findByText("No results");
        expect(screen.queryByText(/\d+ commands?/)).not.toBeInTheDocument();
      });
    });

    it("offers no Jira action without a connected site", async () => {
      await renderPalette({ results: { issues: [issueHit()], lists: [] } });

      await search("contact");

      await screen.findByRole("option", { name: /NW-43/ });
      expect(screen.queryByRole("option", { name: /in Jira/ })).not.toBeInTheDocument();
    });
  });

  describe("commands only (>)", () => {
    const MENUS = [...FILE_MENU, menuCommand({ menu: "Go", label: "Go to inbox", command: "go:inbox" })];

    it("groups the menu commands under their menus, in order, and never asks Rust for results", async () => {
      await renderPalette({ menu: MENUS });

      await search(">");

      expect(headings().slice(0, 2)).toEqual(["File", "Go"]);
      expect(options("File").map((o) => o.textContent)).toEqual([expect.stringContaining("Refresh now"), expect.stringContaining("Full sync")]);
      expect(options("Go")).toHaveLength(1);
      expect(mocked.paletteQuery).not.toHaveBeenCalled();
    });

    it("lists the Settings pages under their own heading", async () => {
      await renderPalette({ menu: MENUS });

      await search(">");

      expect(within(section("Settings")).getByRole("option", { name: /Settings: Connection/ })).toBeInTheDocument();
    });

    it("shows one ranked list of all matches under “Commands” once there is a query", async () => {
      await renderPalette({ menu: [...items(8), menuCommand({ menu: "View", label: "Show sidebar", command: "x" }), menuCommand({ menu: "View", label: "Sidebar tools", command: "y" })] });

      await search(">item");
      expect(headings()).toEqual(["Commands"]);
      expect(options("Commands").filter((o) => /^Item/.test(o.textContent ?? ""))).toHaveLength(8);

      await userEvent.clear(input());
      await search(">side");
      const names = options("Commands").map((o) => o.textContent ?? "");
      expect(names[0]).toMatch(/^Sidebar tools/);
      expect(names[1]).toMatch(/^Show sidebar/);
    });

    it("offers no filter-list save and no issues", async () => {
      await renderPalette({ menu: MENUS, results: { issues: [issueHit()], lists: [listHit()] } });

      await search(">refresh");

      expect(screen.getByRole("option", { name: /Refresh now/ })).toBeInTheDocument();
      expect(screen.queryByRole("option", { name: /Save “/ })).not.toBeInTheDocument();
      expect(screen.queryByRole("option", { name: /NW-43/ })).not.toBeInTheDocument();
    });

    it("runs a Rust menu item through the command bus with its id", async () => {
      await renderPalette({ menu: MENUS });
      await search(">inbox");

      await userEvent.click(screen.getByRole("option", { name: /Go to inbox/ }));

      expect(mocked.runCommand).toHaveBeenCalledWith("go:inbox");
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });

    it("marks a menu item that is checked", async () => {
      await renderPalette({ menu: [menuCommand({ menu: "View", label: "Show sidebar", command: "view:sidebar", checked: true }), menuCommand({ menu: "View", label: "Show toolbar", command: "view:toolbar" })] });

      await search(">show");

      expect(screen.getByRole("option", { name: /Show sidebar/ })).toHaveAttribute("aria-checked", "true");
      expect(screen.getByRole("option", { name: /Show toolbar/ })).not.toHaveAttribute("aria-checked", "true");
    });

    it("runs a Settings page through the command bus", async () => {
      await renderPalette();
      await search(">settings: connection");

      await userEvent.click(screen.getByRole("option", { name: /Settings: Connection/ }));

      expect(mocked.runCommand).toHaveBeenCalledWith("app:settings:connection");
    });

    it("finds a Settings page by the title of one of its rows", async () => {
      await renderPalette();

      await search(">api token");

      expect(screen.getByRole("option", { name: /Settings: Connection/ })).toBeInTheDocument();
    });

    it("says so when no command matches", async () => {
      await renderPalette({ menu: MENUS });

      await search(">qqqq");

      expect(await screen.findByText("No results")).toBeInTheDocument();
      expect(mocked.paletteQuery).not.toHaveBeenCalled();
    });
  });

  describe("page commands in the menus", () => {
    const NEXT = menuCommand({ menu: "Go", label: "Next view", command: "page:test.next" });

    it("runs the registered page command and closes", async () => {
      const run = vi.fn();
      registerPageCommands([{ id: "test.next", title: "Next view", scope: "main", run }]);
      await renderPalette({ menu: [NEXT] });
      await search(">next");

      await userEvent.click(screen.getByRole("option", { name: /Next view/ }));

      expect(run).toHaveBeenCalled();
      expect(mocked.runCommand).not.toHaveBeenCalled();
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });

    it("records a page command chosen in the palette as run from the palette", async () => {
      await renderPalette({ menu: [menuCommand({ menu: "Go", label: "Reopen search", command: "page:palette.open" })] });
      await search(">reopen");

      await userEvent.click(screen.getByRole("option", { name: /Reopen search/ }));

      expect(mocked.usageRecord).toHaveBeenCalledWith({ event: "command", id: "palette.open", via: "palette" });
      expect(mocked.usageRecord).not.toHaveBeenCalledWith({ event: "command", id: "palette.open", via: "key" });
    });

    it("shows the command's key",async () => {
      registerPageCommands([{ id: "test.next", title: "Next view", scope: "main", defaultBinding: "Mod+]", run: vi.fn() }]);
      await renderPalette({ menu: [NEXT] });

      await search(">next");

      expect(keycaps(screen.getByRole("option", { name: /Next view/ }))).toEqual(["⌘", "]"]);
    });

    it("leaves the item out when its command is disabled", async () => {
      registerPageCommands([{ id: "test.next", title: "Next view", scope: "main", when: () => false, run: vi.fn() }]);
      await renderPalette({ menu: [NEXT] });

      await search(">next");

      expect(await screen.findByText("No results")).toBeInTheDocument();
    });

    it("leaves the item out when no such command exists", async () => {
      await renderPalette({ menu: [menuCommand({ label: "Next view", command: "page:test.missing" })] });

      await search(">next view");

      expect(await screen.findByText("No results")).toBeInTheDocument();
    });
  });

  describe("the page's own menus", () => {
    const run = vi.fn();
    const menu = (entries: MenuEntry[]): PaletteMenu => ({ section: "This view", title: "Group", entries: () => entries });

    it("lists a page menu's items under its section, submenus flattened into a path",async () => {
      await openOnPage({ pageMenu: menu([{ text: "Status", run }, { text: "Sort by", items: [{ text: "Updated", run }] }]) });

      await search(">");

      expect(options("This view").map((o) => o.textContent)).toEqual([expect.stringContaining("Group: Status"), expect.stringContaining("Group: Sort by › Updated")]);
    });

    it("runs a page menu item and closes", async () => {
      await openOnPage({ pageMenu: menu([{ text: "Status", run }]) });
      await search(">group status");

      await userEvent.click(screen.getByRole("option", { name: /Group: Status/ }));

      expect(run).toHaveBeenCalled();
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });

    it("marks the option that is on", async () => {
      await openOnPage({ pageMenu: menu([{ text: "Status", checked: true, run }, { text: "Epic", checked: false, run }]) });

      await search(">group");

      expect(screen.getByRole("option", { name: /Group: Status/ })).toHaveAttribute("aria-checked", "true");
      expect(screen.getByRole("option", { name: /Group: Epic/ })).not.toHaveAttribute("aria-checked", "true");
    });

    it("leaves out greyed rows", async () => {
      await openOnPage({ pageMenu: menu([{ text: "Status", disabled: true, run }, { text: "Epic", run }]) });

      await search(">group");

      expect(screen.queryByRole("option", { name: /Group: Status/ })).not.toBeInTheDocument();
      expect(screen.getByRole("option", { name: /Group: Epic/ })).toBeInTheDocument();
    });

    it("shows a menu item without a prefix as well, with its section", async () => {
      await openOnPage({ pageMenu: menu([{ text: "Status", run }]) });

      await search("status");

      expect(within(screen.getByRole("option", { name: /Group: Status/ })).getByText("This view")).toBeInTheDocument();
    });
  });

  describe("issues only (#)", () => {
    it("asks Rust for issues and shows no lists or other commands", async () => {
      await renderPalette({ results: { issues: [issueHit()], lists: [listHit()] }, menu: FILE_MENU });

      await search("#contact");

      await screen.findByRole("option", { name: /NW-43/ });
      expect(mocked.paletteQuery).toHaveBeenLastCalledWith("contact", "issues");
      expect(screen.queryByRole("group", { name: "Filter lists" })).not.toBeInTheDocument();
      expect(screen.queryByRole("option", { name: /Refresh now/ })).not.toBeInTheDocument();
      expect(screen.getByRole("option", { name: /Save “contact” as a filter list/ })).toBeInTheDocument();
    });

    it("still offers to open the issue in Jira", async () => {
      await renderPalette({ results: { issues: [issueHit()], lists: [] }, siteUrl: "https://example.atlassian.net/" });

      await search("#contact");

      expect(await screen.findByRole("option", { name: /Open NW-43 in Jira/ })).toBeInTheDocument();
    });

    it("says what a bare # searches instead of “No results”", async () => {
      await renderPalette();

      await search("#");
      await new Promise((resolve) => setTimeout(resolve, 150));

      expect(screen.getByText("Find an issue by key or text")).toBeInTheDocument();
      expect(screen.queryByText("No results")).not.toBeInTheDocument();
      expect(mocked.paletteQuery).not.toHaveBeenCalled();
    });

    it("offers only the save entry when the text finds no issue", async () => {
      await renderPalette();

      await search("#qqqq");

      await waitFor(() => expect(mocked.paletteQuery).toHaveBeenLastCalledWith("qqqq", "issues"));
      expect(screen.queryByRole("group", { name: "Issues" })).not.toBeInTheDocument();
      expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual([expect.stringContaining("Save “qqqq” as a filter list")]);
    });
  });

  describe("lists only (/)", () => {
    it("asks Rust for every list when nothing follows the slash", async () => {
      await renderPalette({ results: { issues: [], lists: [listHit()] } });

      await search("/");

      expect(await screen.findByRole("option", { name: /Current sprint/ })).toBeInTheDocument();
      expect(mocked.paletteQuery).toHaveBeenLastCalledWith("", "lists");
    });

    it("shows the lists under “Lists” and nothing else for the typed text", async () => {
      await renderPalette({ results: { issues: [issueHit()], lists: [listHit()] }, menu: FILE_MENU });

      await search("/sprint");

      await screen.findByRole("option", { name: /Current sprint/ });
      expect(mocked.paletteQuery).toHaveBeenLastCalledWith("sprint", "lists");
      expect(headings()).toEqual(["Lists"]);
    });

    it("shows the views after the lists under “Lists” once text follows the slash", async () => {
      await renderPalette({ results: { lists: [listHit()], views: [viewHit()] } });

      await search("/sprint");

      await screen.findByRole("option", { name: /Sprint board/ });
      expect(headings()).toEqual(["Lists"]);
      expect(options("Lists")).toHaveLength(2);
    });

    it("shows no views for a bare slash", async () => {
      await renderPalette({ results: { lists: [listHit()], views: [viewHit()] } });

      await search("/");

      await screen.findByRole("option", { name: /Current sprint/ });
      expect(screen.queryByRole("option", { name: /Sprint board/ })).not.toBeInTheDocument();
    });

    it("shows no views when only issues are searched", async () => {
      await renderPalette({ results: { issues: [issueHit()], views: [viewHit()] } });

      await search("#contact");

      await screen.findByRole("option", { name: /NW-43/ });
      expect(screen.queryByRole("option", { name: /Sprint board/ })).not.toBeInTheDocument();
    });

    it("says what a bare / searches instead of “No results” when it finds no list", async () => {
      await renderPalette();

      await search("/");

      expect(await screen.findByText("Go to a Space or a filter list")).toBeInTheDocument();
      expect(screen.queryByText("No results")).not.toBeInTheDocument();
    });

    it("says so when the text finds no list", async () => {
      await renderPalette();

      await search("/qqqq");

      expect(await screen.findByText("No results")).toBeInTheDocument();
    });
  });

  describe("choosing an entry", () => {
    it("opens an issue in the full Issue view over its Space's view, with the issue selected and no peek", async () => {
      await renderPalette({ results: { issues: [issueHit()], lists: [] } });
      await search("contact");
      await screen.findByRole("option", { name: /NW-43/ });

      await userEvent.keyboard("{Enter}");

      await waitFor(() => expect(useStore.getState().issueView).toEqual({ origin: { listId: NW_ID, viewId: 0 }, stack: ["10043"] }));
      expect(useStore.getState().places["11:0"]).toMatchObject({ selectedId: "10043", peekOpen: false });
      expect(mocked.navOpenIssue).toHaveBeenCalledWith(NW_ID, null, "10043");
      expect(mocked.navGo).not.toHaveBeenCalled();
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });

    it("does not open the issue view when Rust fails to open the issue", async () => {
      await renderPalette({ results: { issues: [issueHit()], lists: [] } });
      mocked.navOpenIssue.mockRejectedValueOnce({ kind: "io", message: "Disk full", code: null });
      await search("contact");
      await screen.findByRole("option", { name: /NW-43/ });

      await userEvent.keyboard("{Enter}");

      await waitFor(() => expect(mocked.navOpenIssue).toHaveBeenCalledWith(NW_ID, null, "10043"));
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
      expect(useStore.getState().issueView).toBeNull();
    });

    it("closes without navigating when the issue's project has no Space", async () => {
      await renderPalette({ results: { issues: [issueHit({ projectId: "99999" })], lists: [] } });
      await search("contact");
      await screen.findByRole("option", { name: /NW-43/ });

      await userEvent.keyboard("{Enter}");

      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
      expect(mocked.navOpenIssue).not.toHaveBeenCalled();
      expect(mocked.navGo).not.toHaveBeenCalled();
      expect(useStore.getState().issueView).toBeNull();
    });

    it("opens a filter list", async () => {
      await renderPalette({ results: { issues: [], lists: [listHit()] } });
      await search("sprint");
      await userEvent.click(await screen.findByRole("option", { name: /Current sprint/ }));

      expect(mocked.navGo).toHaveBeenCalledWith(21, null);
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });

    it("opens a view of a list, passing the list and the view", async () => {
      await renderPalette({ results: { views: [viewHit()] } });
      await search("board");
      await userEvent.click(await screen.findByRole("option", { name: /Sprint board/ }));

      expect(mocked.navGo).toHaveBeenCalledWith(21, 201);
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });

    it.each([
      ["a filter list", { lists: [listHit()] }, "sprint", /Current sprint/, 21, null],
      ["a view", { views: [viewHit()] }, "board", /Sprint board/, 21, 201],
    ])("opens %s in a tab behind the shown one on ⌘-click", async (_kind, results, text, name, listId, viewId) => {
      await renderPalette({ results });
      await search(text);
      const row = await screen.findByRole("option", { name });

      await metaClick(row);

      expect(mocked.navTabNew).toHaveBeenCalledWith(listId, viewId, false);
      expect(mocked.navGo).not.toHaveBeenCalled();
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });

    it("opens a view in a shown tab on ⇧⌘-click", async () => {
      await renderPalette({ results: { views: [viewHit()] } });
      await search("board");

      await metaShiftClick(await screen.findByRole("option", { name: /Sprint board/ }));

      expect(mocked.navTabNew).toHaveBeenCalledWith(21, 201, true);
      expect(mocked.navGo).not.toHaveBeenCalled();
    });

    it("runs the chosen command and closes", async () => {
      await renderPalette({ menu: FILE_MENU });
      await search("refresh");

      await userEvent.click(screen.getByRole("option", { name: /Refresh now/ }));

      expect(mocked.runCommand).toHaveBeenCalledWith("sync:refresh");
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });

    it("records the chosen command as run from the palette", async () => {
      await renderPalette({ menu: FILE_MENU });
      await search("refresh");

      await userEvent.click(screen.getByRole("option", { name: /Refresh now/ }));

      expect(mocked.usageRecord).toHaveBeenCalledWith({ event: "command", id: "sync:refresh", via: "palette" });
    });

    it("runs the selected command on Enter", async () => {
      await renderPalette({ menu: FILE_MENU });
      await search(">");

      await userEvent.keyboard("{ArrowDown}{Enter}");

      expect(mocked.runCommand).toHaveBeenCalledWith("sync:full");
    });

    it("opens an issue in Jira and closes on ⌘-click", async () => {
      await renderPalette({ results: { issues: [issueHit()], lists: [] }, siteUrl: "https://example.atlassian.net/" });
      await search("contact");
      const row = await screen.findByRole("option", { name: "NW-43 Fix the contact form" });
      const user = userEvent.setup();

      await user.keyboard("{Meta>}");
      await user.click(row);
      await user.keyboard("{/Meta}");

      expect(mocked.openUrl).toHaveBeenCalledWith("https://example.atlassian.net/browse/NW-43");
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
      expect(useStore.getState().issueView).toBeNull();
    });

    it("refreshes on ⌘R", async () => {
      await renderPalette();

      await userEvent.keyboard("{Meta>}r{/Meta}");

      expect(mocked.runCommand).toHaveBeenCalledWith("sync:refresh");
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });
  });

  describe("↩ while the results of the typed text load", () => {
    const FIRST = issueHit({ id: "10001", key: "NW-1" });
    const SECOND = issueHit({ id: "10002", key: "NW-2" });
    const answer = (...issues: IssueHit[]): PaletteResults => ({ issues, lists: [], views: [] });
    const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 150)));

    /** "alpha" answers at once; every other text waits until the test settles it. */
    function holdBackLaterAnswers() {
      const waiting = new Map<string, { resolve: (r: PaletteResults) => void; reject: (e: unknown) => void }>();
      mocked.paletteQuery.mockImplementation((text) =>
        text === "alpha" ? Promise.resolve(answer(FIRST)) : new Promise((resolve, reject) => waiting.set(text, { resolve, reject })),
      );
      return {
        asked: (text: string) => waitFor(() => expect(waiting.has(text)).toBe(true)),
        resolve: (text: string, r: PaletteResults) => act(async () => waiting.get(text)!.resolve(r)),
        reject: (text: string) => act(async () => waiting.get(text)!.reject({ kind: "io", message: "Disk full", code: null })),
      };
    }

    async function typeOnFromAlpha(setup: Setup = {}) {
      await renderPalette(setup);
      const held = holdBackLaterAnswers();
      await search("alpha");
      await screen.findAllByRole("option", { name: /NW-1(?!\d)/ });
      if (setup.siteUrl) await screen.findByRole("option", { name: /Open NW-1 in Jira/ });
      await search("s");
      return held;
    }

    it("opens the first issue of the new results, not of the previous text's, once they are in", async () => {
      const held = await typeOnFromAlpha();

      await userEvent.keyboard("{Enter}");
      await held.asked("alphas");
      await held.resolve("alphas", answer(SECOND));

      await waitFor(() => expect(useStore.getState().issueView).toEqual({ origin: { listId: NW_ID, viewId: 0 }, stack: ["10002"] }));
    });

    it("runs nothing when the search for the text fails", async () => {
      const held = await typeOnFromAlpha();
      await userEvent.keyboard("{Enter}");
      await held.asked("alphas");

      await held.reject("alphas");
      await settle();

      expect(useStore.getState().issueView).toBeNull();
      expect(mocked.navGo).not.toHaveBeenCalled();
      expect(screen.getByRole("dialog", { name: "Command palette" })).toBeInTheDocument();
    });

    it("runs nothing on ↩ pressed after the search for the text failed", async () => {
      const held = await typeOnFromAlpha();
      await held.asked("alphas");
      await held.reject("alphas");
      await settle();

      await userEvent.keyboard("{Enter}");
      await settle();

      expect(useStore.getState().issueView).toBeNull();
      expect(mocked.navGo).not.toHaveBeenCalled();
      expect(screen.getByRole("dialog", { name: "Command palette" })).toBeInTheDocument();
    });

    it("does not open the previous text's first issue in Jira on ⌘↩", async () => {
      const held = await typeOnFromAlpha({ siteUrl: "https://example.atlassian.net/" });

      await userEvent.keyboard("{Meta>}{Enter}{/Meta}");
      await held.asked("alphas");
      await held.resolve("alphas", answer(SECOND));
      await settle();

      expect(mocked.openUrl).not.toHaveBeenCalled();
      expect(screen.getByRole("dialog", { name: "Command palette" })).toBeInTheDocument();
    });
  });

  describe("issue shortcuts", () => {
    const withIssue = async () => {
      await renderPalette({ results: { issues: [issueHit()], lists: [] }, siteUrl: "https://example.atlassian.net/" });
      await search("contact");
      await screen.findByRole("option", { name: /Open NW-43 in Jira/ });
    };
    const withTwoIssues = async () => {
      const issues = [issueHit({ id: "10001", key: "NW-1" }), issueHit({ id: "10002", key: "NW-2" })];
      await renderPalette({ results: { issues, lists: [] }, siteUrl: "https://example.atlassian.net/" });
      await search("contact");
      await screen.findByRole("option", { name: /Open NW-1 in Jira/ });
    };

    it("opens the highlighted issue in Jira on ⌘↩, not the first one", async () => {
      await withTwoIssues();

      await userEvent.keyboard("{ArrowDown}{Meta>}{Enter}{/Meta}");

      expect(mocked.openUrl).toHaveBeenCalledWith("https://example.atlassian.net/browse/NW-2");
    });

    it("copies the highlighted issue's key on ⌘C", async () => {
      await withTwoIssues();

      await userEvent.keyboard("{ArrowDown}{Meta>}c{/Meta}");

      expect(clipboardWrites()).toHaveBeenCalledWith("NW-2");
    });

    it("acts on the issue highlighted last when a row that is no issue is highlighted", async () => {
      await withTwoIssues();
      await userEvent.keyboard("{ArrowDown}{ArrowDown}");
      expect(screen.getByRole("option", { name: /Open NW-2 in Jira/ })).toHaveAttribute("aria-selected", "true");

      await userEvent.keyboard("{Meta>}{Enter}{/Meta}");

      expect(mocked.openUrl).toHaveBeenCalledWith("https://example.atlassian.net/browse/NW-2");
    });

    it("copies the issue highlighted last on ⌘C when a row that is no issue is highlighted", async () => {
      await withTwoIssues();
      await userEvent.keyboard("{ArrowDown}{ArrowDown}");

      await userEvent.keyboard("{Meta>}c{/Meta}");

      expect(clipboardWrites()).toHaveBeenCalledWith("NW-2");
    });

    it("opens the active issue in Jira on ⌘↩", async () => {
      await withIssue();

      await userEvent.keyboard("{Meta>}{Enter}{/Meta}");

      expect(mocked.openUrl).toHaveBeenCalledWith("https://example.atlassian.net/browse/NW-43");
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });

    it("keeps the palette open on ⌘↩ without a connected site", async () => {
      await renderPalette({ results: { issues: [issueHit()], lists: [] } });
      await search("contact");
      await screen.findByRole("option", { name: /NW-43/ });

      await userEvent.keyboard("{Meta>}{Enter}{/Meta}");

      expect(mocked.openUrl).not.toHaveBeenCalled();
      expect(screen.getByRole("dialog")).toBeInTheDocument();
    });

    it("copies the active issue's key on ⌘C", async () => {
      await withIssue();

      await userEvent.keyboard("{Meta>}c{/Meta}");

      expect(clipboardWrites()).toHaveBeenCalledWith("NW-43");
    });

    it("leaves ⌘C to the field while some of its text is selected", async () => {
      await withIssue();
      input().setSelectionRange(0, 3);

      await userEvent.keyboard("{Meta>}c{/Meta}");

      expect(clipboardWrites()).not.toHaveBeenCalled();
    });
  });

  describe("saving the search", () => {
    it.each<[string, Nav["location"], number]>([
      ["the current Space", { listId: NW_ID, viewId: 1 }, NW_ID],
      ["the Space of the current list", { listId: SPRINT.id, viewId: 1 }, NW_ID],
      ["Everything when no Space is open", null, TREE.everything.id],
    ])("creates a filter list under %s and opens it on ⌘S", async (_, location, parent) => {
      await renderPalette({ location });
      await search("contact");

      await userEvent.keyboard("{Meta>}s{/Meta}");

      await waitFor(() => expect(mocked.navGo).toHaveBeenCalledWith(NEW_LIST_ID, null));
      expect(mocked.listCreate).toHaveBeenCalledWith(parent, "Search: contact", { conditions: [{ field: "text", op: "contains", value: "contact" }] });
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });

    it("saves from the action entry as well", async () => {
      await renderPalette();
      await search("contact");

      await userEvent.click(screen.getByRole("option", { name: /Save “contact”/ }));

      await waitFor(() => expect(mocked.navGo).toHaveBeenCalledWith(NEW_LIST_ID, null));
    });

    it("does nothing on ⌘S without text", async () => {
      await renderPalette();

      await userEvent.keyboard("{Meta>}s{/Meta}");

      expect(mocked.listCreate).not.toHaveBeenCalled();
      expect(screen.getByRole("dialog")).toBeInTheDocument();
    });

    it("shows the error and opens nothing when the list cannot be created", async () => {
      await renderPalette();
      mocked.listCreate.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      await search("contact");

      await userEvent.keyboard("{Meta>}s{/Meta}");

      await waitFor(() => expect(mocked.listCreate).toHaveBeenCalled());
      expect(mocked.navGo).not.toHaveBeenCalled();
    });
  });

  describe("recent and saved searches", () => {
    const SAVED = savedSearch();
    const RECENT = ["refund", "invoice"];

    describe("listing", () => {
      it("shows Recent Searches, then Saved Searches, then Narrow to", async () => {
        await renderPalette({ saved: [SAVED], recent: RECENT });

        expect(headings()).toEqual(["Recent Searches", "Saved Searches", "Narrow to"]);
        expect(options("Recent Searches").map((o) => o.textContent)).toEqual(["refund", "invoice"]);
      });

      it.each<[string, Setup, string[]]>([
        ["both are empty", {}, ["Narrow to"]],
        ["there are no recent searches", { saved: [SAVED] }, ["Saved Searches", "Narrow to"]],
        ["there are no saved searches", { recent: RECENT }, ["Recent Searches", "Narrow to"]],
      ])("hides the empty sections when %s", async (_, setup, expected) => {
        await renderPalette(setup);

        expect(headings()).toEqual(expected);
      });

      it("names a saved search without its “Search: ” prefix, with its Space", async () => {
        await renderPalette({ saved: [SAVED] });

        const row = within(section("Saved Searches")).getByRole("option");
        expect(within(row).getByText("contact")).toBeInTheDocument();
        expect(within(row).getByText("Website relaunch")).toBeInTheDocument();
        expect(row.textContent).not.toContain("Search:");
      });

      it("shows a saved search's name as it is when it has no prefix", async () => {
        await renderPalette({ saved: [savedSearch({ name: "Late invoices", text: "invoice" })] });

        expect(within(screen.getByRole("option", { name: /Late invoices/ })).getByText("Late invoices")).toBeInTheDocument();
      });

      it("calls a saved search “saved search” when it belongs to no Space", async () => {
        await renderPalette({ saved: [savedSearch({ space: null })] });

        expect(within(screen.getByRole("option", { name: /contact/ })).getByText("saved search")).toBeInTheDocument();
      });

      it.each(["contact", ">", "#", "/"])("is replaced by the results once “%s” is typed", async (typed) => {
        await renderPalette({ saved: [SAVED], recent: RECENT });

        await search(typed);

        expect(screen.queryByRole("group", { name: "Recent Searches" })).not.toBeInTheDocument();
        expect(screen.queryByRole("group", { name: "Saved Searches" })).not.toBeInTheDocument();
      });
    });

    describe("choosing", () => {
      it("types a recent search into the field and keeps the palette open", async () => {
        await renderPalette({ recent: RECENT });

        await userEvent.click(screen.getByRole("option", { name: "invoice" }));

        expect(input()).toHaveValue("invoice");
        expect(input()).toHaveFocus();
        expect(screen.getByRole("dialog")).toBeInTheDocument();
        expect(mocked.navGo).not.toHaveBeenCalled();
      });

      it("types the selected recent search into the field on ↩", async () => {
        await renderPalette({ recent: RECENT });

        await userEvent.keyboard("{Enter}");

        expect(input()).toHaveValue("refund");
      });

      it("opens the list of a saved search and closes", async () => {
        await renderPalette({ saved: [SAVED] });

        await userEvent.click(screen.getByRole("option", { name: /contact/ }));

        expect(mocked.navGo).toHaveBeenCalledWith(SAVED.listId, null);
        expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
      });

      it("opens the list of the selected saved search on ↩", async () => {
        await renderPalette({ saved: [SAVED] });

        await userEvent.keyboard("{Enter}");

        expect(mocked.navGo).toHaveBeenCalledWith(SAVED.listId, null);
      });

      it("types a saved search's text into the field on ⌥↩ instead of opening it", async () => {
        await renderPalette({ saved: [savedSearch({ name: "Search: refunds", text: "refund status:open" })] });

        await userEvent.keyboard("{Alt>}{Enter}{/Alt}");

        expect(input()).toHaveValue("refund status:open");
        expect(screen.getByRole("dialog")).toBeInTheDocument();
        expect(mocked.navGo).not.toHaveBeenCalled();
      });
    });

    describe("choosing with ⌥-click", () => {
      it("types a saved search's text into the field instead of opening it", async () => {
        await renderPalette({ saved: [savedSearch({ name: "Search: refunds", text: "refund status:open" })] });
        const user = userEvent.setup();

        await user.keyboard("{Alt>}");
        await user.click(screen.getByRole("option", { name: /refunds/ }));
        await user.keyboard("{/Alt}");

        expect(input()).toHaveValue("refund status:open");
        expect(screen.getByRole("dialog")).toBeInTheDocument();
        expect(mocked.navGo).not.toHaveBeenCalled();
      });
    });

    describe("forgetting a recent search with ⌘⌫", () => {
      it("asks Rust to forget the selected one, and its row goes", async () => {
        await renderPalette({ recent: RECENT });

        await userEvent.keyboard("{Meta>}{Backspace}{/Meta}");

        await waitFor(() => expect(screen.queryByRole("option", { name: "refund" })).not.toBeInTheDocument());
        expect(mocked.searchForget).toHaveBeenCalledWith("refund");
        expect(screen.getByRole("option", { name: "invoice" })).toBeInTheDocument();
      });

      it("drops the whole section with the last recent search", async () => {
        await renderPalette({ recent: ["refund"], saved: [SAVED] });

        await userEvent.keyboard("{Meta>}{Backspace}{/Meta}");

        await waitFor(() => expect(headings()).toEqual(["Saved Searches", "Narrow to"]));
      });

      it("forgets the one that is selected, not the first", async () => {
        await renderPalette({ recent: RECENT });

        await userEvent.keyboard("{ArrowDown}{Meta>}{Backspace}{/Meta}");

        await waitFor(() => expect(screen.queryByRole("option", { name: "invoice" })).not.toBeInTheDocument());
        expect(mocked.searchForget).toHaveBeenCalledWith("invoice");
      });

      it("does nothing while the field has text", async () => {
        await renderPalette({ recent: RECENT });
        await userEvent.click(screen.getByRole("option", { name: "refund" }));

        await userEvent.keyboard("{Meta>}{Backspace}{/Meta}");

        expect(mocked.searchForget).not.toHaveBeenCalled();
        expect(screen.getByRole("dialog")).toBeInTheDocument();
      });

      it.each<[string, Setup, string]>([
        ["a saved search", { saved: [SAVED] }, "contact"],
        ["a prefix", {}, "Commands"],
      ])("does nothing on %s", async (_, setup, name) => {
        await renderPalette(setup);

        await userEvent.keyboard("{Meta>}{Backspace}{/Meta}");

        expect(mocked.searchForget).not.toHaveBeenCalled();
        expect(screen.getByRole("option", { name: new RegExp(name) })).toBeInTheDocument();
      });
    });

    describe("remembering", () => {
      it.each<[string, Partial<PaletteResults>, RegExp]>([
        ["an issue", { issues: [issueHit()] }, /NW-43/],
        ["a filter list", { lists: [listHit()] }, /Current sprint/],
        ["a view", { views: [viewHit()] }, /Sprint board/],
      ])("remembers the typed query when %s is opened", async (_, results, name) => {
        await renderPalette({ results });
        await search("sprint");

        await userEvent.click(await screen.findByRole("option", { name }));

        await waitFor(() => expect(mocked.searchRemember).toHaveBeenCalledWith("sprint"));
      });

      it("remembers the query without its prefix", async () => {
        await renderPalette({ results: { issues: [issueHit()] } });
        await search("#contact");

        await userEvent.click(await screen.findByRole("option", { name: /NW-43/ }));

        await waitFor(() => expect(mocked.searchRemember).toHaveBeenCalledWith("contact"));
      });

      it("does not remember a query that ends in a command", async () => {
        await renderPalette({ menu: FILE_MENU });
        await search("refresh");

        await userEvent.click(screen.getByRole("option", { name: /Refresh now/ }));

        await waitFor(() => expect(mocked.runCommand).toHaveBeenCalledWith("sync:refresh"));
        expect(mocked.searchRemember).not.toHaveBeenCalled();
      });

      it("does not remember a command typed after “>”", async () => {
        await renderPalette({ menu: [menuCommand({ menu: "Go", label: "Go to inbox", command: "go:inbox" })] });
        await search(">inbox");

        await userEvent.click(screen.getByRole("option", { name: /Go to inbox/ }));

        await waitFor(() => expect(mocked.runCommand).toHaveBeenCalledWith("go:inbox"));
        expect(mocked.searchRemember).not.toHaveBeenCalled();
      });

      it("does not remember a bare prefix when a list is opened from it", async () => {
        await renderPalette({ results: { lists: [listHit()] } });
        await search("/");

        await userEvent.click(await screen.findByRole("option", { name: /Current sprint/ }));

        await waitFor(() => expect(mocked.navGo).toHaveBeenCalledWith(21, null));
        expect(mocked.searchRemember).not.toHaveBeenCalled();
      });

      it("does not remember anything when a saved search is opened", async () => {
        await renderPalette({ saved: [SAVED] });

        await userEvent.click(screen.getByRole("option", { name: /contact/ }));

        await waitFor(() => expect(mocked.navGo).toHaveBeenCalledWith(SAVED.listId, null));
        expect(mocked.searchRemember).not.toHaveBeenCalled();
      });
    });

    describe("footer hints", () => {
      it("offers the plain open and close keys on a prefix row", async () => {
        await renderPalette();

        expect(screen.getByText("↩ open")).toBeInTheDocument();
        expect(screen.getByText("esc close")).toBeInTheDocument();
      });

      it("offers opening in Jira and copying the key while an issue is listed", async () => {
        await renderPalette({ results: { issues: [issueHit()], lists: [] } });
        await search("contact");
        await screen.findByRole("option", { name: /NW-43/ });

        expect(screen.getByText("⌘↩ open in Jira")).toBeInTheDocument();
        expect(screen.getByText("⌘C copy key")).toBeInTheDocument();
      });

      it("offers ⌥↩ to edit the search while a saved search is selected", async () => {
        await renderPalette({ saved: [SAVED] });

        expect(screen.getByText("⌥↩ edit the search")).toBeInTheDocument();
        expect(screen.getByText("↩ open")).toBeInTheDocument();
        expect(screen.queryByText("⌘⌫ remove")).not.toBeInTheDocument();
      });

      it("offers ⌘⌫ to remove while a recent search is selected", async () => {
        await renderPalette({ recent: RECENT });

        expect(screen.getByText("⌘⌫ remove")).toBeInTheDocument();
        expect(screen.getByText("↩ search")).toBeInTheDocument();
        expect(screen.queryByText("⌥↩ edit the search")).not.toBeInTheDocument();
      });

      it("follows the selection from a recent row to a saved row and on to a prefix", async () => {
        await renderPalette({ recent: ["refund"], saved: [SAVED] });
        expect(screen.getByText("⌘⌫ remove")).toBeInTheDocument();

        await userEvent.keyboard("{ArrowDown}");
        expect(screen.getByText("⌥↩ edit the search")).toBeInTheDocument();
        expect(screen.queryByText("⌘⌫ remove")).not.toBeInTheDocument();

        await userEvent.keyboard("{ArrowDown}");
        expect(screen.getByText("↩ open")).toBeInTheDocument();
        expect(screen.queryByText("⌥↩ edit the search")).not.toBeInTheDocument();
      });
    });
  });
});
