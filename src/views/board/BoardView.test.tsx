import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClientProvider } from "@tanstack/react-query";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { shownToasts } from "@burrow/ui";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { api, type BoardData, type View } from "../../api";
import { installCommands, useCommandKeys } from "../../commands";
import { getCommand } from "../../commands/registry";
import { MenuHost } from "../../components/menu";
import { createQueryClient } from "../../queries/queryClient";
import { narrowingKey } from "../../state/slices/narrowing";
import { resetStore, useStore } from "../../state/store";
import { boardColumn, boardData } from "../../test/board";
import { ALEX, row, SAM } from "../../test/issues";
import { tab, tabbedNav } from "../../test/nav";
import { issueTarget, pinItem, pins } from "../../test/pins";
import { behaviour, settings } from "../../test/settings";
import { sidebarTree, space } from "../../test/spaces";
import { view } from "../../test/views";
import { BoardView } from "./BoardView";

const mocked = vi.mocked(api, true);

const BOARD = view({ layout: "board" });
const PRICING = row({ id: "1", key: "NW-1042", summary: "Redesign the pricing page" });
const NOTES = row({ id: "2", key: "NW-1001", summary: "Publish the launch notes", style: "done", statusName: "Done" });
const TODO = boardColumn({ key: "1", name: "To Do", style: "todo", mark: { kind: "status", style: "todo" } });
const PROGRESS = boardColumn({ key: "3", name: "In Progress", style: "progress", ids: ["1"] });
const DONE = boardColumn({ key: "5", name: "Done", style: "done", mark: { kind: "status", style: "done" }, ids: ["2"] });

const CARD_HEIGHT = 110;
let spies: { mockRestore: () => void }[] = [];

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  mocked.sidebarTree.mockResolvedValue(sidebarTree([]));
  mocked.viewSetColumnCollapsed.mockResolvedValue(BOARD);
  mocked.pinsList.mockResolvedValue(pins());
  mocked.copyText.mockResolvedValue(undefined);
  mocked.placeGet.mockResolvedValue(null);
  spies = [
    vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(1000),
    vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800),
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(function (this: HTMLElement) {
      return this.classList.contains("board-column__cards") ? 1000 : CARD_HEIGHT;
    }),
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(800),
  ];
});

afterEach(() => {
  spies.forEach((s) => s.mockRestore());
});

async function renderBoard(data: BoardData, current: View = BOARD) {
  mocked.viewBoard.mockResolvedValue(data);
  const rendered = render(
    <QueryClientProvider client={createQueryClient()}>
      <BoardView view={current} />
      <MenuHost />
    </QueryClientProvider>,
  );
  await screen.findByRole("list", { name: "Board" });
  return rendered;
}

describe("BoardView", () => {
  it("renders nothing until the board has loaded", () => {
    mocked.viewBoard.mockReturnValue(new Promise(() => {}));
    render(
      <QueryClientProvider client={createQueryClient()}>
        <BoardView view={BOARD} />
      </QueryClientProvider>,
    );

    expect(screen.queryByRole("list", { name: "Board" })).not.toBeInTheDocument();
  });

  it("shows what the level is missing instead of columns for an empty board", async () => {
    mocked.sidebarTree.mockResolvedValue(sidebarTree([space()]));
    mocked.viewBoard.mockResolvedValue(boardData([]));
    render(
      <QueryClientProvider client={createQueryClient()}>
        <BoardView view={BOARD} />
      </QueryClientProvider>,
    );

    expect(await screen.findByRole("heading", { name: "Nothing in Website relaunch" })).toBeInTheDocument();
    expect(screen.queryByRole("list", { name: "Board" })).not.toBeInTheDocument();
    expect(screen.queryByRole("article")).not.toBeInTheDocument();
  });

  describe("columns", () => {
    it("lists the columns in the order Rust gives, each with its status pill and card count", async () => {
      await renderBoard(boardData([DONE, TODO, PROGRESS], [PRICING, NOTES]));

      const columns = screen.getAllByRole("listitem");
      expect(columns.map((c) => c.getAttribute("aria-label"))).toEqual(["Done", "To Do", "In Progress"]);
      const progress = screen.getByRole("listitem", { name: "In Progress" });
      expect(within(progress).getByText("In Progress")).toBeInTheDocument();
      expect(within(progress).getByText("1")).toBeInTheDocument();
      expect(within(screen.getByRole("listitem", { name: "To Do" })).getByText("0")).toBeInTheDocument();
    });

    it("shows each card in the column of its status", async () => {
      await renderBoard(boardData([PROGRESS, DONE], [PRICING, NOTES]));

      expect(within(screen.getByRole("listitem", { name: "In Progress" })).getByText("Redesign the pricing page")).toBeInTheDocument();
      expect(within(screen.getByRole("listitem", { name: "Done" })).getByText("Publish the launch notes")).toBeInTheDocument();
    });

    it("skips an id whose row is missing", async () => {
      await renderBoard(boardData([boardColumn({ ids: ["1", "404"] })], [PRICING]));

      expect(screen.getAllByRole("article")).toHaveLength(1);
    });

    it("shows a collapsed column as an Expand control with its name and count, without its cards", async () => {
      await renderBoard(boardData([PROGRESS, { ...DONE, collapsed: true }], [PRICING, NOTES]));

      const strip = screen.getByRole("button", { name: "Expand Done (1)" });
      expect(screen.getByRole("listitem", { name: "Done" })).toContainElement(strip);
      expect(strip).toHaveTextContent("Done");
      expect(strip).toHaveTextContent("1");
      expect(screen.queryByText("Publish the launch notes")).not.toBeInTheDocument();
    });

    it("shows the number of issues of a collapsed column inside its strip", async () => {
      const many = [PRICING, NOTES, row({ id: "3", key: "NW-1003", summary: "Archive the old banners" })];
      await renderBoard(boardData([{ ...PROGRESS, ids: ["1", "2", "3"], collapsed: true }], many));

      const strip = screen.getByRole("button", { name: "Expand In Progress (3)" });
      expect(within(strip).getByText("3")).toBeInTheDocument();
    });

    it("writes a collapsed column's name in the vertical status pill of its strip", async () => {
      await renderBoard(boardData([PROGRESS, { ...DONE, collapsed: true }], [PRICING, NOTES]));

      const pill = within(screen.getByRole("button", { name: "Expand Done (1)" })).getByText("Done");
      expect(pill).toHaveClass("status-pill", "status-pill--done", "status-pill--vertical");
    });

    it("asks to expand a collapsed column when its strip is clicked", async () => {
      await renderBoard(boardData([{ ...DONE, collapsed: true }], [NOTES]));

      await userEvent.click(screen.getByRole("button", { name: "Expand Done (1)" }));

      expect(mocked.viewSetColumnCollapsed).toHaveBeenCalledWith(BOARD.id, "5", false);
    });

    it("asks to collapse an expanded column through its Collapse column button", async () => {
      await renderBoard(boardData([TODO, PROGRESS], [PRICING]));

      await userEvent.click(within(screen.getByRole("listitem", { name: "In Progress" })).getByRole("button", { name: "Collapse column" }));

      expect(mocked.viewSetColumnCollapsed).toHaveBeenCalledWith(BOARD.id, "3", true);
    });
  });

  describe("columns by status type", () => {
    const BACKLOG = boardColumn({ key: "backlog", name: "Backlog", style: "backlog", mark: { kind: "status", style: "backlog" } });
    const IN_PROGRESS = boardColumn({ key: "progress", name: "In progress", style: "progress", ids: ["1"] });

    it("renders each column with the pill and the board class of its status type", async () => {
      await renderBoard(boardData([BACKLOG, IN_PROGRESS], [PRICING]));

      const backlog = screen.getByRole("listitem", { name: "Backlog" });
      expect(backlog).toHaveClass("board--backlog");
      expect(within(backlog).getByText("Backlog", { selector: ".status-pill" })).toHaveClass("status-pill--backlog");
      const progress = screen.getByRole("listitem", { name: "In progress" });
      expect(progress).toHaveClass("board--progress");
      expect(within(progress).getByText("Redesign the pricing page")).toBeInTheDocument();
    });

    it("gives a collapsed column's strip the board class of its status type", async () => {
      await renderBoard(boardData([{ ...BACKLOG, collapsed: true }]));

      expect(screen.getByRole("button", { name: "Expand Backlog (0)" })).toHaveClass("board--backlog");
    });
  });

  describe("columns of another grouping", () => {
    const ALEX_COLUMN = boardColumn({ key: "demo-account-1", name: "Alex Morgan", mark: { kind: "person", person: ALEX }, ids: ["1"] });
    const SAM_COLUMN = boardColumn({ key: "demo-account-2", name: "Sam Lee", mark: { kind: "person", person: SAM }, ids: ["2"] });
    const NOBODY = boardColumn({ key: "none", name: "Unassigned", mark: null, ids: [] });

    it("renders one column per person with their name and avatar, and a neutral pill instead of a status pill", async () => {
      await renderBoard(boardData([ALEX_COLUMN, SAM_COLUMN, NOBODY], [PRICING, NOTES]));

      expect(screen.getAllByRole("listitem").map((c) => c.getAttribute("aria-label"))).toEqual(["Alex Morgan", "Sam Lee", "Unassigned"]);
      const alex = screen.getByRole("listitem", { name: "Alex Morgan" });
      expect(within(alex).getByRole("img", { name: "Alex Morgan" })).toBeInTheDocument();
      expect(within(alex).getByText("Alex Morgan", { selector: ".status-pill" })).toHaveClass("status-pill--todo");
      expect(within(alex).getByText("Redesign the pricing page")).toBeInTheDocument();
    });

    it("shows a column without a mark as its name alone", async () => {
      await renderBoard(boardData([NOBODY]));

      const column = screen.getByRole("listitem", { name: "Unassigned" });
      expect(within(column).getByText("Unassigned")).toHaveClass("status-pill");
      expect(within(column).queryByRole("img")).not.toBeInTheDocument();
    });

    it("writes a collapsed column's name vertically in the neutral pill", async () => {
      await renderBoard(boardData([{ ...ALEX_COLUMN, collapsed: true }], [PRICING]));

      const pill = within(screen.getByRole("button", { name: "Expand Alex Morgan (1)" })).getByText("Alex Morgan", { selector: ".status-pill" });
      expect(pill).toHaveClass("status-pill--vertical");
    });

    it("collapses a column by its group key", async () => {
      await renderBoard(boardData([ALEX_COLUMN, SAM_COLUMN], [PRICING, NOTES]));

      await userEvent.click(within(screen.getByRole("listitem", { name: "Sam Lee" })).getByRole("button", { name: "Collapse column" }));

      expect(mocked.viewSetColumnCollapsed).toHaveBeenCalledWith(BOARD.id, "demo-account-2", true);
    });

    it("expands a collapsed column by its group key", async () => {
      await renderBoard(boardData([{ ...ALEX_COLUMN, collapsed: true }], [PRICING]));

      await userEvent.click(screen.getByRole("button", { name: "Expand Alex Morgan (1)" }));

      expect(mocked.viewSetColumnCollapsed).toHaveBeenCalledWith(BOARD.id, "demo-account-1", false);
    });
  });

  describe("the status square on a card", () => {
    const HIGH = boardColumn({ key: "high", name: "High", mark: null, ids: ["1", "2"] });
    const squareOf = (name: RegExp) => screen.getByRole("article", { name }).querySelector(".status-square");

    it.each(["priority", "assignee"] as const)("shows the square of the row's status style before the summary when grouped by %s", async (groupBy) => {
      await renderBoard(boardData([HIGH], [PRICING, NOTES]), view({ layout: "board", groupBy }));

      const square = squareOf(/NW-1001/)!;
      expect(square).toHaveClass("status-square--done");
      const summary = within(screen.getByRole("article", { name: /NW-1001/ })).getByText("Publish the launch notes");
      expect(square.compareDocumentPosition(summary) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
      expect(squareOf(/NW-1042/)).toHaveClass("status-square--progress");
    });

    describe("as a button", () => {
      const REVIEW = { id: "31", statusId: "3", statusName: "In Review", style: "review", opensJira: false } as const;
      const groupBy = "priority";

      beforeEach(() => {
        mocked.issueTransitions.mockResolvedValue([REVIEW]);
      });

      it("opens the status menu rather than the Issue view when clicked", async () => {
        mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: true }) }));
        await renderBoard(boardData([HIGH], [PRICING, NOTES]), view({ layout: "board", groupBy }));

        await userEvent.click(await screen.findByRole("button", { name: "Change the status of NW-1042 (In Progress)" }));

        const menu = await screen.findByRole("menu", { name: "Status of NW-1042" });
        expect(within(menu).getByRole("menuitem", { name: /In Review/ })).toBeInTheDocument();
        expect(useStore.getState().issueView).toBeNull();
      });

      it("is a plain square, not a button, while changes to Jira are off", async () => {
        mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: false }) }));
        await renderBoard(boardData([HIGH], [PRICING, NOTES]), view({ layout: "board", groupBy }));
        await waitFor(() => expect(mocked.getSettings).toHaveBeenCalled());

        expect(squareOf(/NW-1042/)).toHaveAttribute("title", "In Progress");
        expect(screen.queryByRole("button", { name: /Change the status of/ })).not.toBeInTheDocument();
      });
    });

    it.each(["status", "statusType", "none"] as const)("shows no square when grouped by %s", async (groupBy) => {
      await renderBoard(boardData([PROGRESS, DONE], [PRICING, NOTES]), view({ layout: "board", groupBy }));

      expect(screen.getAllByRole("article")).toHaveLength(2);
      expect(squareOf(/NW-1042/)).toBeNull();
      expect(squareOf(/NW-1001/)).toBeNull();
    });
  });

  describe("cards", () => {
    const FULL = row({
      id: "1",
      key: "NW-1042",
      summary: "Redesign the pricing page",
      epic: { id: "10001", name: "Checkout", color: 1 },
      assignees: [ALEX, SAM],
      release: "2.4.0",
      priority: { name: "High", level: 2 },
      commentCount: 3,
    });
    const ALL_FIELDS = ["epic", "assignee", "release", "priority"];

    it("always shows the key and the summary", async () => {
      await renderBoard(boardData([PROGRESS], [PRICING]));

      const card = screen.getByRole("article", { name: "NW-1042 Redesign the pricing page" });
      expect(within(card).getByText("NW-1042")).toBeInTheDocument();
      expect(within(card).getByText("Redesign the pricing page")).toBeInTheDocument();
    });

    it("shows epic, assignees, release and priority when the card fields list them", async () => {
      await renderBoard(boardData([PROGRESS], [FULL], { cardFields: ALL_FIELDS }));

      const card = screen.getByRole("article");
      expect(within(card).getByText("Checkout")).toBeInTheDocument();
      expect(within(card).getByRole("img", { name: "Alex Morgan" })).toBeInTheDocument();
      expect(within(card).getByRole("img", { name: "Sam Lee" })).toBeInTheDocument();
      expect(within(card).getByText("2.4.0")).toBeInTheDocument();
      expect(within(card).getByRole("img", { name: "High priority" })).toBeInTheDocument();
    });

    it("hides epic, assignees, release and priority when the card fields do not list them", async () => {
      await renderBoard(boardData([PROGRESS], [FULL], { cardFields: [] }));

      const card = screen.getByRole("article");
      expect(within(card).queryByText("Checkout")).not.toBeInTheDocument();
      expect(within(card).queryByRole("img", { name: "Alex Morgan" })).not.toBeInTheDocument();
      expect(within(card).queryByText("2.4.0")).not.toBeInTheDocument();
      expect(within(card).queryByRole("img", { name: "High priority" })).not.toBeInTheDocument();
    });

    it("leaves out the fields a card has no value for", async () => {
      await renderBoard(boardData([PROGRESS], [PRICING], { cardFields: ALL_FIELDS }));

      const card = screen.getByRole("article");
      expect(within(card).queryByRole("img")).not.toBeInTheDocument();
      expect(within(card).queryByText("2.4.0")).not.toBeInTheDocument();
    });

    it("shows only the fields that are listed", async () => {
      await renderBoard(boardData([PROGRESS], [FULL], { cardFields: ["priority"] }));

      const card = screen.getByRole("article");
      expect(within(card).getByRole("img", { name: "High priority" })).toBeInTheDocument();
      expect(within(card).queryByText("Checkout")).not.toBeInTheDocument();
      expect(within(card).queryByText("2.4.0")).not.toBeInTheDocument();
    });

    it("writes the summary before the key", async () => {
      await renderBoard(boardData([PROGRESS], [PRICING]));

      const card = screen.getByRole("article");
      const summary = within(card).getByText("Redesign the pricing page");
      const key = within(card).getByText("NW-1042");
      expect(summary.compareDocumentPosition(key) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    });

    describe("labels", () => {
      const LABELLED = row({ id: "1", key: "NW-1042", summary: "Redesign the pricing page", labels: [{ name: "frontend", tint: 1 }, { name: "design", tint: 2 }] });

      it("shows the issue's labels when the card fields list them", async () => {
        await renderBoard(boardData([PROGRESS], [LABELLED], { cardFields: ["labels"] }), view({ layout: "board", inlineLabels: false }));

        const card = screen.getByRole("article");
        expect(within(card).getByText("frontend")).toBeInTheDocument();
        expect(within(card).getByText("design")).toBeInTheDocument();
      });

      it("shows each label once when the card fields list them and the view is inline", async () => {
        await renderBoard(boardData([PROGRESS], [LABELLED], { cardFields: ["labels"] }), view({ layout: "board", inlineLabels: true }));

        expect(within(screen.getByRole("article")).getAllByText("frontend")).toHaveLength(1);
      });

      it("shows the labels after the title when they are not a card field and the view is inline", async () => {
        await renderBoard(boardData([PROGRESS], [LABELLED], { cardFields: [] }), view({ layout: "board", inlineLabels: true }));

        const card = screen.getByRole("article");
        const summary = within(card).getByText("Redesign the pricing page");
        const label = within(card).getByText("frontend");
        expect(summary.compareDocumentPosition(label) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
      });

      it("hides the labels when they are not a card field and the view is not inline", async () => {
        await renderBoard(boardData([PROGRESS], [LABELLED], { cardFields: [] }), view({ layout: "board", inlineLabels: false }));

        const card = screen.getByRole("article");
        expect(within(card).queryByText("frontend")).not.toBeInTheDocument();
        expect(within(card).queryByText("design")).not.toBeInTheDocument();
      });
    });

    it("shows the comment count when there are comments, whatever the card fields", async () => {
      await renderBoard(boardData([PROGRESS], [FULL]));

      expect(within(screen.getByRole("article")).getByLabelText("3 comments")).toBeInTheDocument();
    });

    it("shows no comment count without comments", async () => {
      await renderBoard(boardData([PROGRESS], [PRICING]));

      expect(within(screen.getByRole("article")).queryByLabelText(/comment/)).not.toBeInTheDocument();
    });

    it("shows no change dot or tint on a card even when Rust reports the issue unread", async () => {
      const unread = Object.assign(row({ id: "1", key: "NW-1042", summary: "Redesign the pricing page" }), { changed: true, changeNote: "2 new comments" });
      await renderBoard(boardData([PROGRESS], [unread]));

      const card = screen.getByRole("article");
      expect(card).not.toHaveClass("board-card--changed");
      expect(card.querySelector(".board-card__dot")).toBeNull();
      expect(screen.queryByTitle("Changed since yesterday")).not.toBeInTheDocument();
      expect(screen.queryByText("2 new comments")).not.toBeInTheDocument();
    });

    it("makes nothing draggable", async () => {
      await renderBoard(boardData([PROGRESS, DONE], [PRICING, NOTES]));

      expect(document.querySelector("[draggable]")).toBeNull();
    });
  });

  describe("opening a card", () => {
    it("opens the Issue view with the board as its origin when the card is clicked", async () => {
      await renderBoard(boardData([PROGRESS], [PRICING]));

      await userEvent.click(screen.getByRole("article"));

      expect(useStore.getState().issueView).toEqual({ origin: { listId: BOARD.listId, viewId: BOARD.id }, stack: ["1"] });
    });

    it("opens the Issue view when Enter is pressed on the focused card", async () => {
      await renderBoard(boardData([PROGRESS], [PRICING]));

      screen.getByRole("article").focus();
      await userEvent.keyboard("{Enter}");

      expect(useStore.getState().issueView?.stack).toEqual(["1"]);
    });

    it("does not open the Issue view when Enter is pressed on one of the card's own buttons", async () => {
      await renderBoard(boardData([PROGRESS], [PRICING]));

      screen.getByRole("button", { name: "Copy NW-1042" }).focus();
      await userEvent.keyboard("{Enter}");

      expect(useStore.getState().issueView).toBeNull();
    });
  });

  describe("picking", () => {
    const cards = [
      row({ id: "1", key: "NW-101", summary: "Draft the sitemap" }),
      row({ id: "2", key: "NW-102", summary: "Write the footer copy" }),
      row({ id: "3", key: "NW-103", summary: "Pick the typefaces" }),
      row({ id: "4", key: "NW-104", summary: "Build the header" }),
      row({ id: "5", key: "NW-105", summary: "Wire up the search" }),
      row({ id: "6", key: "NW-106", summary: "Register the domain" }),
      row({ id: "7", key: "NW-107", summary: "Check the contrast" }),
    ];
    const BOARD_DATA = boardData(
      [
        boardColumn({ key: "1", name: "To Do", style: "todo", ids: ["1", "2", "3"] }),
        boardColumn({ key: "4", name: "In Review", style: "progress", ids: ["7"], collapsed: true }),
        boardColumn({ key: "3", name: "In Progress", style: "progress", ids: ["4", "5"] }),
        boardColumn({ key: "5", name: "Done", style: "done", ids: ["6"] }),
      ],
      cards,
    );
    const card = (summary: string) => screen.getByRole("article", { name: new RegExp(summary) });
    const pickedKeys = () =>
      screen
        .getAllByRole("checkbox")
        .filter((b) => (b as HTMLInputElement).checked)
        .map((b) => b.getAttribute("aria-label") ?? "")
        .filter((label) => !label.startsWith("Pick all "))
        .map((label) => label.replace("Pick ", ""));
    const press = (id: string) => act(async () => void (await getCommand(id)?.run()));

    beforeEach(() => {
      installCommands("main");
    });

    describe("a column's box", () => {
      const columnBox = (name: string) => screen.getByRole<HTMLInputElement>("checkbox", { name: `Pick all in ${name}` });
      const box = (key: string) => screen.getByRole("checkbox", { name: `Pick ${key}` });
      const count = async (picked: string) => within(await screen.findByRole("toolbar", { name: "Picked issues" })).getByText(picked);

      it("picks all cards of its column and shows their count in the bulk bar", async () => {
        await renderBoard(BOARD_DATA);

        await userEvent.click(columnBox("To Do"));

        expect(pickedKeys()).toEqual(["NW-101", "NW-102", "NW-103"]);
        expect(columnBox("To Do")).toBeChecked();
        expect(await count("3 picked")).toBeInTheDocument();
        expect(useStore.getState().issueView).toBeNull();
      });

      it("unpicks them again when clicked a second time", async () => {
        await renderBoard(BOARD_DATA);
        await userEvent.click(columnBox("To Do"));

        await userEvent.click(columnBox("To Do"));

        expect(pickedKeys()).toEqual([]);
        expect(columnBox("To Do")).not.toBeChecked();
      });

      it("shows a dash while only some of the column's cards are picked", async () => {
        await renderBoard(BOARD_DATA);

        await userEvent.click(box("NW-102"));

        expect(columnBox("To Do").indeterminate).toBe(true);
        expect(columnBox("To Do")).not.toBeChecked();
        expect(columnBox("In Progress").indeterminate).toBe(false);
      });

      it("picks the rest of the column when some of it is picked", async () => {
        await renderBoard(BOARD_DATA);
        await userEvent.click(box("NW-102"));

        await userEvent.click(columnBox("To Do"));

        expect(pickedKeys()).toEqual(["NW-101", "NW-102", "NW-103"]);
        expect(columnBox("To Do").indeterminate).toBe(false);
      });

      it("leaves the column open", async () => {
        await renderBoard(BOARD_DATA);

        await userEvent.click(columnBox("To Do"));

        expect(screen.queryByRole("button", { name: /^Expand To Do/ })).not.toBeInTheDocument();
        expect(card("Draft the sitemap")).toBeInTheDocument();
      });

      it("keeps the picks of another column when picking", async () => {
        await renderBoard(BOARD_DATA);
        await userEvent.click(box("NW-104"));

        await userEvent.click(columnBox("To Do"));

        expect(pickedKeys()).toEqual(["NW-101", "NW-102", "NW-103", "NW-104"]);
        expect(columnBox("In Progress").indeterminate).toBe(true);
      });

      it("keeps the picks of another column when unpicking", async () => {
        await renderBoard(BOARD_DATA);
        await userEvent.click(box("NW-104"));
        await userEvent.click(columnBox("To Do"));

        await userEvent.click(columnBox("To Do"));

        expect(pickedKeys()).toEqual(["NW-104"]);
      });

      it("is offered by open columns only, not by a collapsed one", async () => {
        await renderBoard(BOARD_DATA);

        expect(screen.getByRole("checkbox", { name: "Pick all in Done" })).toBeInTheDocument();
        expect(screen.queryByRole("checkbox", { name: "Pick all in In Review" })).not.toBeInTheDocument();
      });
    });

    it("picks a ⌘-clicked card without opening the Issue view", async () => {
      await renderBoard(BOARD_DATA);

      fireEvent.click(card("Write the footer copy"), { metaKey: true });

      expect(pickedKeys()).toEqual(["NW-102"]);
      expect(useStore.getState().issueView).toBeNull();
    });

    describe("highlighting", () => {
      const box = (key: string) => screen.getByRole("checkbox", { name: `Pick ${key}` });

      it("shows no checkbox without the pointer while nothing is picked", async () => {
        await renderBoard(BOARD_DATA);

        screen.getAllByRole("checkbox").forEach((b) => expect(b).not.toHaveClass("pick-box--shown"));
      });

      it("marks the picked cards as picked, and the current one also as selected", async () => {
        await renderBoard(BOARD_DATA);

        fireEvent.click(card("Write the footer copy"), { metaKey: true });
        fireEvent.click(card("Pick the typefaces"), { metaKey: true });

        expect(card("Write the footer copy")).toHaveClass("board-card--picked");
        expect(card("Write the footer copy")).not.toHaveClass("board-card--selected");
        expect(card("Pick the typefaces")).toHaveClass("board-card--picked", "board-card--selected");
        for (const summary of ["Write the footer copy", "Pick the typefaces"]) {
          expect(card(summary)).toHaveAttribute("aria-current", "true");
        }
        expect(card("Draft the sitemap")).not.toHaveAttribute("aria-current");
      });

      it("shows no extra checkbox for the current card while cards are picked", async () => {
        await renderBoard(BOARD_DATA);

        fireEvent.click(card("Write the footer copy"), { metaKey: true });
        fireEvent.click(card("Pick the typefaces"), { metaKey: true });

        expect(box("NW-103")).toBeChecked();
        expect(box("NW-102")).toBeChecked();
        expect(box("NW-101")).not.toBeChecked();
        screen.getAllByRole("checkbox").forEach((b) => expect(b).not.toHaveClass("pick-box--shown"));
      });
    });

    describe("a ⌘-double-click on a card", () => {
      const twoTabs = () => mocked.navTabNew.mockResolvedValue(tabbedNav([tab(1, { listId: 11, viewId: 101 }), tab(2, { listId: 11, viewId: 101 })], 1));
      const metaDoubleClick = (target: HTMLElement, shiftKey = false) => {
        fireEvent.click(target, { metaKey: true, shiftKey, detail: 1 });
        fireEvent.click(target, { metaKey: true, shiftKey, detail: 2 });
        fireEvent.dblClick(target, { metaKey: true, shiftKey });
      };

      it("opens the card in a new tab behind the shown one, leaving the picks as they were", async () => {
        twoTabs();
        await renderBoard(BOARD_DATA);

        metaDoubleClick(card("Write the footer copy"));

        await waitFor(() => expect(mocked.navTabNew).toHaveBeenCalledWith(11, 101, false));
        expect(useStore.getState().parkedIssueViews[2]).toEqual({ origin: { listId: 11, viewId: 101 }, stack: ["2"] });
        expect(mocked.navTabActivate).not.toHaveBeenCalled();
        expect(useStore.getState().issueView).toBeNull();
        expect(pickedKeys()).toEqual([]);
        expect(screen.queryByRole("toolbar", { name: "Picked issues" })).not.toBeInTheDocument();
      });

      it("keeps the cards that were picked before it", async () => {
        twoTabs();
        await renderBoard(BOARD_DATA);
        fireEvent.click(card("Draft the sitemap"), { metaKey: true });
        expect(pickedKeys()).toEqual(["NW-101"]);

        metaDoubleClick(card("Write the footer copy"));

        await waitFor(() => expect(mocked.navTabNew).toHaveBeenCalled());
        expect(pickedKeys()).toEqual(["NW-101"]);
      });

      it("also shows the new tab with ⇧", async () => {
        twoTabs();
        await renderBoard(BOARD_DATA);

        metaDoubleClick(card("Write the footer copy"), true);

        await waitFor(() => expect(mocked.navTabActivate).toHaveBeenCalledWith(2));
        expect(pickedKeys()).toEqual([]);
      });
    });

    describe("Open in a new tab (⌘⇧↵)", () => {
      it("opens the current card in a new tab and shows it", async () => {
        mocked.navTabNew.mockResolvedValue(tabbedNav([tab(1, { listId: 11, viewId: 101 }), tab(2, { listId: 11, viewId: 101 })], 1));
        await renderBoard(BOARD_DATA);
        await press("issue.next");

        await press("issue.openInNewTab");

        await waitFor(() => expect(mocked.navTabActivate).toHaveBeenCalledWith(2));
        expect(mocked.navTabNew).toHaveBeenCalledWith(11, 101, false);
        expect(useStore.getState().parkedIssueViews[2]?.stack).toEqual(["1"]);
      });

      it("is disabled while no card is current", async () => {
        await renderBoard(BOARD_DATA);

        expect(getCommand("issue.openInNewTab")?.when?.()).toBe(false);
      });
    });

    it("picks the current card too with the first ⌘-click, and unpicks on a second", async () => {
      await renderBoard(BOARD_DATA);
      fireEvent.click(card("Draft the sitemap"), { metaKey: true });
      fireEvent.click(card("Pick the typefaces"), { metaKey: true });
      expect(pickedKeys()).toEqual(["NW-101", "NW-103"]);

      fireEvent.click(card("Pick the typefaces"), { metaKey: true });

      expect(pickedKeys()).toEqual(["NW-101"]);
    });

    it("picks a ⇧-clicked range in reading order across the open columns", async () => {
      await renderBoard(BOARD_DATA);
      fireEvent.click(card("Write the footer copy"), { metaKey: true });

      fireEvent.click(card("Wire up the search"), { shiftKey: true });

      expect(pickedKeys()).toEqual(["NW-102", "NW-103", "NW-104", "NW-105"]);
      expect(useStore.getState().issueView).toBeNull();
    });

    it("drops the picks and opens the Issue view on a plain click", async () => {
      await renderBoard(BOARD_DATA);
      fireEvent.click(card("Draft the sitemap"), { metaKey: true });

      await userEvent.click(card("Pick the typefaces"));

      expect(pickedKeys()).toEqual([]);
      expect(useStore.getState().issueView?.stack).toEqual(["3"]);
    });

    it("picks a card from its checkbox without opening the Issue view", async () => {
      await renderBoard(BOARD_DATA);

      await userEvent.click(screen.getByRole("checkbox", { name: "Pick NW-104" }));

      expect(pickedKeys()).toEqual(["NW-104"]);
      expect(useStore.getState().issueView).toBeNull();
    });

    it("unpicks a card from its checkbox", async () => {
      await renderBoard(BOARD_DATA);
      await userEvent.click(screen.getByRole("checkbox", { name: "Pick NW-104" }));

      await userEvent.click(screen.getByRole("checkbox", { name: "Pick NW-104" }));

      expect(pickedKeys()).toEqual([]);
    });

    it("picks every card of the open columns on ⌘A, leaving a collapsed column out", async () => {
      await renderBoard(BOARD_DATA);

      await press("issue.pickAll");

      expect(pickedKeys()).toEqual(["NW-101", "NW-102", "NW-103", "NW-104", "NW-105", "NW-106"]);
    });

    it("drops the picks on Esc", async () => {
      await renderBoard(BOARD_DATA);
      await press("issue.pickAll");

      await press("peek.close");

      expect(pickedKeys()).toEqual([]);
    });

    it("answers Esc only while cards are picked, as the Board has no preview", async () => {
      await renderBoard(BOARD_DATA);
      expect(getCommand("peek.close")?.when?.()).toBe(false);

      await press("issue.pickAll");

      expect(getCommand("peek.close")?.when?.()).toBe(true);
    });

    it("keeps the picks when J or K moves the current card", async () => {
      await renderBoard(BOARD_DATA);
      await press("issue.pickAll");

      await press("issue.next");
      await press("issue.next");
      await press("issue.previous");

      expect(pickedKeys()).toEqual(["NW-101", "NW-102", "NW-103", "NW-104", "NW-105", "NW-106"]);
      expect(card("Draft the sitemap")).toHaveClass("board-card--selected", "board-card--picked");
      expect(card("Write the footer copy")).not.toHaveClass("board-card--selected");
    });

    it("keeps the selected highlight on a picked current card only", async () => {
      await renderBoard(BOARD_DATA);
      await press("issue.next");
      await press("issue.togglePick");
      await press("issue.next");
      await press("issue.togglePick");

      expect(card("Draft the sitemap")).toHaveClass("board-card--picked");
      expect(card("Draft the sitemap")).not.toHaveClass("board-card--selected");
      expect(card("Write the footer copy")).toHaveClass("board-card--picked", "board-card--selected");
    });

    it("picks the current card on X and drops it on a second X", async () => {
      await renderBoard(BOARD_DATA);
      await press("issue.next");

      await press("issue.togglePick");
      expect(pickedKeys()).toEqual(["NW-101"]);
      expect(within(await screen.findByRole("toolbar", { name: "Picked issues" })).getByText("1 picked")).toBeInTheDocument();

      await press("issue.togglePick");
      expect(pickedKeys()).toEqual([]);
    });

    it("picks two cards with X, J and X", async () => {
      await renderBoard(BOARD_DATA);
      await press("issue.next");

      await press("issue.togglePick");
      await press("issue.next");
      await press("issue.togglePick");

      expect(pickedKeys()).toEqual(["NW-101", "NW-102"]);
    });

    it("disables X while no card is current", async () => {
      await renderBoard(BOARD_DATA);

      expect(getCommand("issue.togglePick")?.when?.()).toBe(false);
    });

    it("titles a pick box with its action", async () => {
      await renderBoard(BOARD_DATA);
      const box = screen.getByRole("checkbox", { name: "Pick NW-101" });
      expect(box).toHaveAttribute("title", "Pick (X)");

      await userEvent.click(box);

      expect(screen.getByRole("checkbox", { name: "Pick NW-101" })).toHaveAttribute("title", "Drop from the picks (X)");
    });

    describe("the bulk bar", () => {
      const bar = () => screen.queryByRole("toolbar", { name: "Picked issues" });
      const statusButton = () => within(screen.getByRole("toolbar", { name: "Picked issues" })).getByRole("button", { name: "Status" });
      const DONE_STATUS = { statusName: "Done", style: "done" as const, changes: [{ issueId: "1", change: { kind: "transition" as const, transitionId: "31" } }] };

      beforeEach(() => {
        mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: true }) }));
      });

      it("shows no bar while nothing is picked", async () => {
        await renderBoard(BOARD_DATA);

        expect(bar()).not.toBeInTheDocument();
      });

      it("shows the bar with the count once cards are picked", async () => {
        await renderBoard(BOARD_DATA);

        fireEvent.click(card("Write the footer copy"), { metaKey: true });

        expect(within(await screen.findByRole("toolbar", { name: "Picked issues" })).getByText("1 picked")).toBeInTheDocument();
      });

      it("drops the picks and hides the bar with the × button", async () => {
        await renderBoard(BOARD_DATA);
        await press("issue.pickAll");

        await userEvent.click(await screen.findByRole("button", { name: "Drop the picks" }));

        expect(pickedKeys()).toEqual([]);
        await waitFor(() => expect(bar()).not.toBeInTheDocument());
      });

      it("D opens the bulk status menu for the picks instead of the single issue's", async () => {
        await renderBoard(BOARD_DATA);
        await press("issue.pickAll");
        await waitFor(() => expect(statusButton()).toBeEnabled());

        await press("issue.changeStatus");

        expect(await screen.findByRole("menu", { name: "Status of the picked issues" })).toBeInTheDocument();
        expect(mocked.issuesBulkStatuses).toHaveBeenCalledWith(["1", "2", "3", "4", "5", "6"]);
        expect(mocked.issueTransitions).not.toHaveBeenCalled();
      });

      it("keeps the picks after a bulk change", async () => {
        mocked.issuesBulkStatuses.mockResolvedValue([DONE_STATUS]);
        await renderBoard(BOARD_DATA);
        await press("issue.pickAll");
        await waitFor(() => expect(statusButton()).toBeEnabled());
        await userEvent.click(statusButton());

        await userEvent.click(within(await screen.findByRole("menu", { name: "Status of the picked issues" })).getByRole("menuitem", { name: /Done/ }));

        await waitFor(() => expect(mocked.issuesWriteMany).toHaveBeenCalledWith(DONE_STATUS.changes, "Moved to Done", 6));
        expect(pickedKeys()).toEqual(["NW-101", "NW-102", "NW-103", "NW-104", "NW-105", "NW-106"]);
        expect(bar()).toBeInTheDocument();
      });
    });
  });

  describe("keys", () => {
    const todo =[row({ id: "1", key: "NW-101", summary: "Draft the sitemap" }), row({ id: "2", key: "NW-102", summary: "Write the footer copy" }), row({ id: "3", key: "NW-103", summary: "Pick the typefaces" })];
    const progress = [row({ id: "4", key: "NW-104", summary: "Build the header" }), row({ id: "5", key: "NW-105", summary: "Wire up the search" })];
    const review = [row({ id: "7", key: "NW-107", summary: "Check the contrast" })];
    const done = [row({ id: "6", key: "NW-106", summary: "Register the domain" })];
    const rows = [...todo, ...progress, ...review, ...done];

    const BACKLOG = boardColumn({ key: "10", name: "Backlog", style: "todo", ids: [] });
    const TODO_COLUMN = boardColumn({ key: "1", name: "To Do", style: "todo", ids: ["1", "2", "3"] });
    const REVIEW_COLUMN = boardColumn({ key: "4", name: "In Review", style: "progress", ids: ["7"], collapsed: true });
    const PROGRESS_COLUMN = boardColumn({ key: "3", name: "In Progress", style: "progress", ids: ["4", "5"] });
    const DONE_COLUMN = boardColumn({ key: "5", name: "Done", style: "done", ids: ["6"] });
    const FULL_BOARD = boardData([BACKLOG, TODO_COLUMN, REVIEW_COLUMN, PROGRESS_COLUMN, DONE_COLUMN], rows);

    function Keys() {
      useCommandKeys();
      return null;
    }

    async function renderKeyed(data: BoardData = FULL_BOARD) {
      mocked.viewBoard.mockResolvedValue(data);
      render(
        <QueryClientProvider client={createQueryClient()}>
          <Keys />
          <BoardView view={BOARD} />
        </QueryClientProvider>,
      );
      await screen.findByRole("list", { name: "Board" });
    }

    const currentKeys = () => screen.queryAllByRole("article", { current: true }).map((card) => within(card).getByText(/^NW-\d+$/).textContent);

    beforeEach(() => {
      installCommands("main");
    });

    describe("moving down and up", () => {
      it.each(["j", "{ArrowDown}"])("%s selects the first card of the first open column, skipping empty ones", async (key) => {
        await renderKeyed();

        await userEvent.keyboard(key);

        expect(currentKeys()).toEqual(["NW-101"]);
      });

      it.each(["k", "{ArrowUp}"])("%s with no card selected also starts on the first card", async (key) => {
        await renderKeyed();

        await userEvent.keyboard(key);

        expect(currentKeys()).toEqual(["NW-101"]);
      });

      it.each([
        ["j", "NW-102"],
        ["{ArrowDown}", "NW-102"],
      ])("%s moves to the next card in the column", async (key, expected) => {
        await renderKeyed();
        await userEvent.keyboard("j");

        await userEvent.keyboard(key);

        expect(currentKeys()).toEqual([expected]);
      });

      it.each(["k", "{ArrowUp}"])("%s moves to the previous card in the column", async (key) => {
        await renderKeyed();
        await userEvent.keyboard("jj");

        await userEvent.keyboard(key);

        expect(currentKeys()).toEqual(["NW-101"]);
      });

      it("stops at the last card of the column", async () => {
        await renderKeyed();

        await userEvent.keyboard("jjjjj");

        expect(currentKeys()).toEqual(["NW-103"]);
      });

      it("stops at the first card of the column", async () => {
        await renderKeyed();
        await userEvent.keyboard("j");

        await userEvent.keyboard("kk");

        expect(currentKeys()).toEqual(["NW-101"]);
      });

      it("selects nothing on a board whose columns are all collapsed or empty", async () => {
        await renderKeyed(boardData([BACKLOG, REVIEW_COLUMN], review));

        await userEvent.keyboard("j");

        expect(currentKeys()).toEqual([]);
      });
    });

    describe("moving between columns", () => {
      it("→ goes to the card at the same place in the next open column, skipping a collapsed column", async () => {
        await renderKeyed();
        await userEvent.keyboard("jj");

        await userEvent.keyboard("{ArrowRight}");

        expect(currentKeys()).toEqual(["NW-105"]);
      });

      it("→ lands on the last card when the next column is shorter", async () => {
        await renderKeyed();
        await userEvent.keyboard("jjj");

        await userEvent.keyboard("{ArrowRight}");

        expect(currentKeys()).toEqual(["NW-105"]);
      });

      it("→ stays in the last column", async () => {
        await renderKeyed();
        await userEvent.keyboard("j{ArrowRight}{ArrowRight}");

        await userEvent.keyboard("{ArrowRight}");

        expect(currentKeys()).toEqual(["NW-106"]);
      });

      it("← goes back to the same place in the previous open column", async () => {
        await renderKeyed();
        await userEvent.keyboard("j{ArrowRight}j");
        expect(currentKeys()).toEqual(["NW-105"]);

        await userEvent.keyboard("{ArrowLeft}");

        expect(currentKeys()).toEqual(["NW-102"]);
      });

      it("← stays in the first column", async () => {
        await renderKeyed();
        await userEvent.keyboard("j");

        await userEvent.keyboard("{ArrowLeft}");

        expect(currentKeys()).toEqual(["NW-101"]);
      });

      it("ignores ← and → while no card is selected", async () => {
        await renderKeyed();

        await userEvent.keyboard("{ArrowRight}{ArrowLeft}");

        expect(currentKeys()).toEqual([]);
      });
    });

    describe("a long column", () => {
      const many = Array.from({ length: 300 }, (_, i) => row({ id: String(i + 1), key: `NW-${1000 + i}`, summary: `Sample task ${i + 1}` }));
      const LONG = boardData([boardColumn({ ids: many.map((r) => r.id) })], many);

      it("mounts only part of its cards, starting with the first", async () => {
        await renderKeyed(LONG);

        const cards = screen.getAllByRole("article");
        expect(cards.length).toBeLessThan(many.length);
        expect(screen.getByRole("article", { name: "NW-1000 Sample task 1" })).toBeInTheDocument();
        expect(screen.queryByRole("article", { name: "NW-1299 Sample task 300" })).not.toBeInTheDocument();
      });

      it("marks the current card while moving down inside the rendered cards", async () => {
        await renderKeyed(LONG);

        await userEvent.keyboard("jjj");

        expect(currentKeys()).toEqual(["NW-1002"]);
      });

    });

    describe("acting on the selected card", () => {
      const ORIGIN = { listId: BOARD.listId, viewId: BOARD.id };

      it.each([
        ["↩", "{Enter}"],
        ["Space", " "],
      ])("%s opens the Issue view for the card", async (_name, key) => {
        await renderKeyed();
        await userEvent.keyboard("jj");

        await userEvent.keyboard(key);

        expect(useStore.getState().issueView).toEqual({ origin: ORIGIN, stack: ["2"] });
      });

      it("P pins the card's issue", async () => {
        await renderKeyed();
        await userEvent.keyboard("jj");

        await userEvent.keyboard("p");

        expect(mocked.pinToggleIssue).toHaveBeenCalledWith("2");
      });

      it("M toggles the read state of the card's issue", async () => {
        await renderKeyed();
        await userEvent.keyboard("jj");

        await userEvent.keyboard("m");

        expect(mocked.issueToggleSeen).toHaveBeenCalledWith("2");
      });

      it("⌘C copies the card's key", async () => {
        await renderKeyed();
        await userEvent.keyboard("jj");

        await userEvent.keyboard("{Meta>}c{/Meta}");

        expect(mocked.copyText).toHaveBeenCalledWith("NW-102");
      });

      it.each([
        ["↩", "{Enter}"],
        ["Space", " "],
        ["P", "p"],
        ["M", "m"],
        ["⌘C", "{Meta>}c{/Meta}"],
      ])("%s does nothing while no card is selected", async (_name, key) => {
        await renderKeyed();

        await userEvent.keyboard(key);

        expect(useStore.getState().issueView).toBeNull();
        expect(mocked.pinToggleIssue).not.toHaveBeenCalled();
        expect(mocked.issueToggleSeen).not.toHaveBeenCalled();
        expect(mocked.copyText).not.toHaveBeenCalled();
      });
    });
  });

  describe("the current card", () => {
    const PLACE_KEY = narrowingKey(BOARD.listId, BOARD.id);
    const currentCards = () => screen.queryAllByRole("article", { current: true }).map((card) => within(card).getByText(/^NW-\d+$/).textContent);

    function Keys() {
      useCommandKeys();
      return null;
    }

    beforeEach(() => {
      installCommands("main");
    });

    it("makes a clicked card current, remembers it in the view's place and opens it", async () => {
      await renderBoard(boardData([PROGRESS, DONE], [PRICING, NOTES]));

      await userEvent.click(screen.getByRole("article", { name: /NW-1001/ }));

      expect(currentCards()).toEqual(["NW-1001"]);
      expect(useStore.getState().places[PLACE_KEY]?.selectedId).toBe("2");
      expect(useStore.getState().issueView?.stack).toEqual(["2"]);
    });

    it("moves the current card with J and keeps it in the view's place", async () => {
      const column = boardColumn({ key: "3", name: "In Progress", style: "progress", ids: ["1", "2"] });
      mocked.viewBoard.mockResolvedValue(boardData([column], [PRICING, NOTES]));
      render(
        <QueryClientProvider client={createQueryClient()}>
          <Keys />
          <BoardView view={BOARD} />
        </QueryClientProvider>,
      );
      await screen.findByRole("list", { name: "Board" });

      await userEvent.keyboard("jj");

      expect(currentCards()).toEqual(["NW-1001"]);
      expect(useStore.getState().places[PLACE_KEY]?.selectedId).toBe("2");
    });

    it("marks the same card current after the Board is shown again", async () => {
      const data = boardData([PROGRESS, DONE], [PRICING, NOTES]);
      const first = await renderBoard(data);
      await userEvent.click(screen.getByRole("article", { name: /NW-1001/ }));
      first.unmount();

      await renderBoard(data);

      await waitFor(() => expect(currentCards()).toEqual(["NW-1001"]));
    });

    it("marks the card saved by Rust current on the first render", async () => {
      mocked.placeGet.mockResolvedValue({ scrollTop: 0, toggled: {}, collapsedParents: [], selectedId: "1", peekOpen: false });

      await renderBoard(boardData([PROGRESS, DONE], [PRICING, NOTES]));

      await waitFor(() => expect(currentCards()).toEqual(["NW-1042"]));
      expect(mocked.placeGet).toHaveBeenCalledWith(BOARD.listId, BOARD.id);
    });
  });

  describe("the key on a card", () => {
    it("copies the key and says so in a toast, without opening the card", async () => {
      await renderBoard(boardData([PROGRESS], [PRICING]));

      await userEvent.click(within(screen.getByRole("article")).getByText("NW-1042"));

      expect(mocked.copyText).toHaveBeenCalledWith("NW-1042");
      await waitFor(() => expect(shownToasts().map((t) => t.message)).toContain("Copied NW-1042"));
      expect(useStore.getState().issueView).toBeNull();
    });
  });

  describe("hover toolbar", () => {
    it("copies the key without opening the card", async () => {
      await renderBoard(boardData([PROGRESS], [PRICING]));

      await userEvent.click(screen.getByRole("button", { name: "Copy NW-1042" }));

      expect(mocked.copyText).toHaveBeenCalledWith("NW-1042");
      expect(useStore.getState().issueView).toBeNull();
    });

    it("bookmarks an issue without opening the card", async () => {
      await renderBoard(boardData([PROGRESS], [PRICING]));

      await userEvent.click(screen.getByRole("button", { name: "Bookmark NW-1042" }));

      expect(mocked.pinToggleIssue).toHaveBeenCalledWith("1");
      expect(useStore.getState().issueView).toBeNull();
    });

    it("offers Remove the bookmark of a bookmarked issue", async () => {
      mocked.pinsList.mockResolvedValue(pins([pinItem({ target: issueTarget({ id: "1", key: "NW-1042" }) })]));
      await renderBoard(boardData([PROGRESS], [PRICING]));

      expect(await screen.findByRole("button", { name: "Remove the bookmark of NW-1042" })).toHaveAttribute("aria-pressed", "true");
    });

    it("offers no read toggle on a card", async () => {
      await renderBoard(boardData([PROGRESS, DONE], [PRICING, NOTES]));

      expect(screen.queryByRole("button", { name: /as (read|unread)$/ })).not.toBeInTheDocument();
    });
  });
});
