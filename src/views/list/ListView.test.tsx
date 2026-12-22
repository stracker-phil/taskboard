import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClientProvider } from "@tanstack/react-query";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { getPageCommand, MenuHost, shownToasts } from "@burrow/ui";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { api, type IssueOpening, type Narrowing, type Row, type ViewData, type ViewPlace } from "../../api";
import { installCommands } from "../../commands";
import { createQueryClient } from "../../queries/queryClient";
import { NO_NARROWING } from "../../queries/views";
import { EMPTY_PLACE } from "../../state/slices/places";
import { resetStore, useStore } from "../../state/store";
import { clipboardWrites } from "../../test/clipboard";
import { ALEX, COLUMNS, groupOf, row, SAM, viewData } from "../../test/issues";
import { connectionView } from "../../test/jira";
import { tab, tabbedNav } from "../../test/nav";
import { startMotionTimers, stubMotion } from "../../test/motion";
import { issueTarget, pinItem, pins } from "../../test/pins";
import { behaviour, settings } from "../../test/settings";
import { sidebarTree, space } from "../../test/spaces";
import { ListView } from "./ListView";

const mocked = vi.mocked(api, true);

type Restorable = { mockRestore: () => void };
let spies: Restorable[] = [];

const place = () => useStore.getState().places["11:101"];

/** Waits until the settings, and with them the permission to change Jira, have reached the view. */
const settingsLoaded = async () => {
  await waitFor(() => expect(mocked.getSettings).toHaveBeenCalled());
  await act(async () => {
    await mocked.getSettings.mock.results[0]?.value;
  });
};

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  mocked.getSettings.mockResolvedValue(settings());
  mocked.sidebarTree.mockResolvedValue(sidebarTree([]));
  mocked.pinsList.mockResolvedValue(pins());
  mocked.columnsCatalogue.mockResolvedValue(COLUMNS);
  mocked.placeGet.mockResolvedValue(null);
  mocked.connectionGet.mockResolvedValue(connectionView({ siteUrl: "" }));
  spies = [
    vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(1000),
    vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800),
  ];
});

afterEach(() => {
  spies.forEach((s) => s.mockRestore());
});

async function renderList(data: ViewData, openWith: IssueOpening | null = null) {
  mocked.viewRows.mockResolvedValue(data);
  const client = createQueryClient();
  const tree = (narrowing: Narrowing) => (
    <QueryClientProvider client={client}>
      <ListView listId={11} viewId={101} openWith={openWith} narrowing={narrowing} />
      <MenuHost />
    </QueryClientProvider>
  );
  const { rerender, unmount } = render(tree(NO_NARROWING));
  await screen.findByRole("grid");
  await waitFor(() => expect(place()).toBeDefined());
  await waitFor(() => expect(mocked.getSettings).toHaveBeenCalled());
  await act(async () => {});
  return { narrowTo: (narrowing: Narrowing) => rerender(tree(narrowing)), unmount };
}

const OPEN = row({ id: "1", key: "NW-1042", summary: "Redesign the pricing page", commentCount: 3 });
const DONE = row({ id: "2", key: "NW-1001", summary: "Publish the launch notes", style: "done", statusName: "Done" });

/** A preview opens once the double-click interval (500ms in the API mock) has passed. */
const PREVIEW_WAIT = { timeout: 2000 };
const pastDoubleClickInterval = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 700)));

describe("ListView", () => {
  it("renders nothing until the rows have loaded", () => {
    mocked.viewRows.mockReturnValue(new Promise(() => {}));
    render(
      <QueryClientProvider client={createQueryClient()}>
        <ListView listId={11} viewId={101} />
      </QueryClientProvider>,
    );

    expect(screen.queryByRole("grid")).not.toBeInTheDocument();
  });

  it("asks Rust for the rows of the list and view", async () => {
    await renderList(viewData([groupOf([OPEN])], [OPEN]));

    expect(mocked.viewRows).toHaveBeenCalledWith(11, 101, { me: false, text: "", epic: null, person: null, listDraft: null, viewDraft: null, meOn: null });
  });

  it("shows what the level is missing instead of a grid when the view has no issues", async () => {
    mocked.sidebarTree.mockResolvedValue(sidebarTree([space()]));
    mocked.viewRows.mockResolvedValue(viewData([], []));

    render(
      <QueryClientProvider client={createQueryClient()}>
        <ListView listId={11} viewId={101} />
      </QueryClientProvider>,
    );

    expect(await screen.findByRole("heading", { name: "Nothing in Website relaunch" })).toBeInTheDocument();
    expect(screen.getByText("No issues here yet.")).toBeInTheDocument();
    expect(screen.queryByRole("grid")).not.toBeInTheDocument();
  });

  describe("rows", () => {
    it("shows key, summary and comment count", async () => {
      await renderList(viewData([groupOf([OPEN])], [OPEN]));

      const issue = await screen.findByRole("row", { name: /NW-1042/ });
      expect(issue).toHaveTextContent("Redesign the pricing page");
      expect(within(issue).getByLabelText("3 comments")).toBeInTheDocument();
    });

    it("shows no change chip or marker on a row even when Rust reports the issue unread", async () => {
      const unread = Object.assign(row({ id: "3", key: "NW-1003", summary: "Fix the footer links" }), { changed: true, changeNote: "2 new comments" });
      await renderList(viewData([groupOf([OPEN, unread])], [OPEN, unread]));

      const issue = await screen.findByRole("row", { name: /NW-1003/ });
      expect(issue).not.toHaveClass("list-row--changed");
      expect(within(issue).queryByText("2 new comments")).not.toBeInTheDocument();
    });

    it("offers no read toggle on a row", async () => {
      await renderList(viewData([groupOf([OPEN])], [OPEN]));

      await screen.findByRole("row", { name: /NW-1042/ });
      expect(screen.queryByRole("button", { name: /as (read|unread)$/ })).not.toBeInTheDocument();
    });

    it("selects the row that is clicked", async () => {
      await renderList(viewData([groupOf([OPEN, DONE])], [OPEN, DONE]));

      await userEvent.click(await screen.findByText("Publish the launch notes"));

      expect(screen.getByRole("row", { name: /NW-1001/ })).toHaveAttribute("aria-selected", "true");
      expect(screen.getByRole("row", { name: /NW-1042/ })).toHaveAttribute("aria-selected", "false");
    });

    it("remembers the clicked row as the view's selection and opens its peek", async () => {
      await renderList(viewData([groupOf([OPEN, DONE])], [OPEN, DONE]));

      await userEvent.click(await screen.findByText("Publish the launch notes"));

      expect(place().selectedId).toBe("2");
      await waitFor(() => expect(place().peekOpen).toBe(true), PREVIEW_WAIT);
    });

    it("asks Rust to sync the history and web links of the clicked row", async () => {
      await renderList(viewData([groupOf([OPEN, DONE])], [OPEN, DONE]));

      await userEvent.click(await screen.findByText("Publish the launch notes"));

      expect(mocked.issueSyncHistory).toHaveBeenCalledWith("2");
      expect(mocked.issueSyncWebLinks).toHaveBeenCalledWith("2");
    });

    it("shows no toast when syncing the history and web links fails", async () => {
      mocked.issueSyncHistory.mockRejectedValue({ kind: "network", message: "Offline", code: null });
      mocked.issueSyncWebLinks.mockRejectedValue({ kind: "network", message: "Offline", code: null });
      await renderList(viewData([groupOf([OPEN, DONE])], [OPEN, DONE]));

      await userEvent.click(await screen.findByText("Publish the launch notes"));

      await waitFor(() => expect(mocked.issueSyncWebLinks).toHaveBeenCalled());
      expect(screen.getByRole("row", { name: /NW-1001/ })).toHaveAttribute("aria-selected", "true");
      expect(shownToasts()).toEqual([]);
    });
  });

  describe("opening an issue by click", () => {
    const click = async () => userEvent.click(await screen.findByText("Publish the launch notes"));
    const data = () => viewData([groupOf([OPEN, DONE])], [OPEN, DONE]);

    it("selects the row, opens the preview and no Issue view when the view opens with the preview", async () => {
      await renderList(data(), "preview");

      await click();

      await waitFor(() => expect(place()).toMatchObject({ selectedId: "2", peekOpen: true }), PREVIEW_WAIT);
      expect(useStore.getState().issueView).toBeNull();
    });

    it("selects the row at once and opens the preview only after the double-click interval", async () => {
      await renderList(data(), "preview");

      await click();

      expect(place()).toMatchObject({ selectedId: "2", peekOpen: false });
      await waitFor(() => expect(place().peekOpen).toBe(true), PREVIEW_WAIT);
    });

    it("moves an open preview to the clicked row at once", async () => {
      await renderList(data(), "preview");
      await userEvent.click(await screen.findByText("Redesign the pricing page"));
      await waitFor(() => expect(place()).toMatchObject({ selectedId: "1", peekOpen: true }), PREVIEW_WAIT);

      await click();

      expect(place()).toMatchObject({ selectedId: "2", peekOpen: true });
    });

    it("does not open the preview for a row the selection has left in the meantime", async () => {
      installCommands("main");
      await renderList(data(), "preview");
      await userEvent.click(await screen.findByText("Redesign the pricing page"));

      await act(async () => void (await getPageCommand("issue.next")?.run()));
      await pastDoubleClickInterval();

      expect(place()).toMatchObject({ selectedId: "2", peekOpen: false });
    });

    it("selects the row without the preview and opens the Issue view over the view when the view opens in full", async () => {
      await renderList(data(), "full");

      await click();

      expect(screen.getByRole("row", { name: /NW-1001/ })).toHaveAttribute("aria-selected", "true");
      expect(place().peekOpen).toBe(false);
      expect(useStore.getState().issueView).toEqual({ origin: { listId: 11, viewId: 101 }, stack: ["2"] });
    });

    it("follows the app setting when the view has no choice", async () => {
      mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ openIssuesIn: "full" }) }));
      await renderList(data());

      await click();

      expect(useStore.getState().issueView).toEqual({ origin: { listId: 11, viewId: 101 }, stack: ["2"] });
    });

    it("prefers the view's choice over the app setting", async () => {
      mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ openIssuesIn: "full" }) }));
      await renderList(data(), "preview");

      await click();

      await waitFor(() => expect(place()).toMatchObject({ selectedId: "2", peekOpen: true }), PREVIEW_WAIT);
      expect(useStore.getState().issueView).toBeNull();
    });
  });

  describe("opening an issue by double-click", () => {
    const data = () => viewData([groupOf([OPEN, DONE])], [OPEN, DONE]);

    it("opens the Issue view alone, never the preview, even after the interval has passed", async () => {
      await renderList(data(), "preview");

      await userEvent.dblClick(await screen.findByText("Publish the launch notes"));
      await pastDoubleClickInterval();

      expect(useStore.getState().issueView).toEqual({ origin: { listId: 11, viewId: 101 }, stack: ["2"] });
      expect(place()).toMatchObject({ selectedId: "2", peekOpen: false });
    });

    it("opens the Issue view even when the view opens with the preview", async () => {
      await renderList(data(), "preview");

      await userEvent.dblClick(await screen.findByText("Publish the launch notes"));

      expect(useStore.getState().issueView).toEqual({ origin: { listId: 11, viewId: 101 }, stack: ["2"] });
    });

    it("opens no Issue view when a row's action button is double-clicked", async () => {
      await renderList(data(), "preview");

      await userEvent.dblClick(await screen.findByRole("button", { name: "Copy NW-1001" }));

      expect(useStore.getState().issueView).toBeNull();
    });
  });

  describe("title wrapping", () => {
    const renderWith = (wrapTitles?: boolean) => {
      mocked.viewRows.mockResolvedValue(viewData([groupOf([OPEN])], [OPEN]));
      return render(
        <QueryClientProvider client={createQueryClient()}>
          <ListView listId={11} viewId={101} wrapTitles={wrapTitles} />
        </QueryClientProvider>,
      );
    };

    it.each([
      ["by default", undefined],
      ["when wrapping is on", true],
    ])("lets the rows wrap their titles %s", async (_, wrapTitles) => {
      renderWith(wrapTitles);

      expect(await screen.findByRole("row", { name: /NW-1042/ })).toHaveClass("list-row--wrap");
    });

    it("still shows a wrapping row's comment count", async () => {
      const changed = row({ id: "3", key: "NW-1003", summary: "Fix the footer links", commentCount: 4 });
      mocked.viewRows.mockResolvedValue(viewData([groupOf([changed])], [changed]));
      render(
        <QueryClientProvider client={createQueryClient()}>
          <ListView listId={11} viewId={101} wrapTitles />
        </QueryClientProvider>,
      );

      const issue = await screen.findByRole("row", { name: /NW-1003/ });
      expect(within(issue).getByLabelText("4 comments")).toBeInTheDocument();
    });

    it("keeps titles on one line when wrapping is off", async () => {
      renderWith(false);

      expect(await screen.findByRole("row", { name: /NW-1042/ })).not.toHaveClass("list-row--wrap");
    });
  });

  describe("inline labels", () => {
    const LABELED = row({ id: "5", key: "NW-1005", summary: "Update the footer", labels: [{ name: "launch", tint: 1 }] });
    const renderWith = async (inlineLabels: boolean | undefined, columns: string[]) => {
      mocked.viewRows.mockResolvedValue(viewData([groupOf([LABELED])], [LABELED], { columns }));
      render(
        <QueryClientProvider client={createQueryClient()}>
          <ListView listId={11} viewId={101} inlineLabels={inlineLabels} />
        </QueryClientProvider>,
      );
      const issue = await screen.findByRole("row", { name: /NW-1005/ });
      return within(issue).getAllByRole("gridcell");
    };

    it.each([
      ["by default", undefined],
      ["when inline labels are on", true],
    ])("shows the labels after the title %s", async (_, inlineLabels) => {
      const [title] = await renderWith(inlineLabels, []);

      expect(within(title).getByText("launch")).toBeInTheDocument();
    });

    it("shows no labels after the title when inline labels are off", async () => {
      await renderWith(false, []);

      expect(screen.queryByText("launch")).not.toBeInTheDocument();
    });

    it("shows the labels only in the Labels column when the view has it", async () => {
      const [title, labels] = await renderWith(true, ["labels"]);

      expect(within(title).queryByText("launch")).not.toBeInTheDocument();
      expect(within(labels).getByText("launch")).toBeInTheDocument();
    });
  });

  describe("saved place", () => {
    const groups = () => [
      groupOf([OPEN], { key: "status:progress", label: "In Progress" }),
      groupOf([DONE], { key: "status:done", label: "Done", collapsedByDefault: true }),
    ];
    const saved: ViewPlace = { scrollTop: 0, toggled: { "status:done": true, "status:progress": false }, collapsedParents: [], selectedId: "2", peekOpen: false };

    it("restores the selection and the opened and closed groups", async () => {
      mocked.placeGet.mockResolvedValue(saved);
      await renderList(viewData(groups(), [OPEN, DONE]));

      expect(await screen.findByRole("row", { name: /NW-1001/ })).toHaveAttribute("aria-selected", "true");
      expect(screen.queryByText("Redesign the pricing page")).not.toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Collapse Done" })).toHaveAttribute("aria-expanded", "true");
    });

    it("asks Rust for the place of this list and view", async () => {
      await renderList(viewData(groups(), [OPEN, DONE]));

      expect(mocked.placeGet).toHaveBeenCalledWith(11, 101);
    });

    describe("with a remembered scroll", () => {
      // jsdom has no Element.scrollTo, which the virtualizer scrolls to its start with as it mounts.
      beforeEach(() => {
        Element.prototype.scrollTo = function (this: Element, options?: ScrollToOptions | number, y?: number) {
          this.scrollTop = (typeof options === "number" ? y : options?.top) ?? this.scrollTop;
        };
      });

      afterEach(() => {
        Reflect.deleteProperty(Element.prototype, "scrollTo");
      });

      it("stands there after mounting when the place was loaded before the view", async () => {
        const scrolled: ViewPlace = { ...EMPTY_PLACE, scrollTop: 400 };
        mocked.placeGet.mockResolvedValue(scrolled);
        useStore.setState({ places: { "11:101": scrolled } });

        await renderList(viewData(groups(), [OPEN, DONE]));

        expect(screen.getByRole("grid").scrollTop).toBe(400);
      });
    });

    describe("with the preview open", () => {
      const previewing: ViewPlace = { ...saved, peekOpen: true };
      const pricing: Narrowing = { ...NO_NARROWING, text: "pricing" };
      const refetchWith = (rows: Row[]) => mocked.viewRows.mockResolvedValue(viewData([groupOf(rows)], rows));

      it("closes the preview and keeps the selection when a narrowing drops the selected issue", async () => {
        mocked.placeGet.mockResolvedValue(previewing);
        const { narrowTo } = await renderList(viewData(groups(), [OPEN, DONE]));
        await waitFor(() => expect(place()).toMatchObject({ selectedId: "2", peekOpen: true }));

        refetchWith([OPEN]);
        narrowTo(pricing);

        await waitFor(() => expect(place()).toMatchObject({ selectedId: "2", peekOpen: false }));
      });

      it("keeps the preview open when the selected issue is still among the rows", async () => {
        mocked.placeGet.mockResolvedValue(previewing);
        const { narrowTo } = await renderList(viewData(groups(), [OPEN, DONE]));
        await waitFor(() => expect(place()).toMatchObject({ selectedId: "2", peekOpen: true }));

        refetchWith([OPEN, DONE]);
        narrowTo(pricing);
        await waitFor(() => expect(mocked.viewRows).toHaveBeenCalledWith(11, 101, expect.objectContaining({ text: "pricing" })));
        await act(async () => {});

        expect(place()).toMatchObject({ selectedId: "2", peekOpen: true });
      });
    });

    it("keeps a toggled group in the place and saves it", async () => {
      await renderList(viewData(groups(), [OPEN, DONE]));

      await userEvent.click(await screen.findByRole("button", { name: "Expand Done" }));

      expect(place().toggled).toEqual({ "status:done": true });
      await waitFor(() => expect(mocked.placeSet).toHaveBeenCalledWith(11, 101, expect.objectContaining({ toggled: { "status:done": true } })));
    });
  });

  describe("subtasks", () => {
    const PARENT = row({ id: "1", key: "NW-1042", summary: "Redesign the pricing page", childCount: 2 });
    const STEP = row({ id: "11", key: "NW-1043", summary: "Draft the price table", isSubtask: true, parentId: "1", depth: 1 });
    const LAST_STEP = row({ id: "12", key: "NW-1044", summary: "Review the price table", isSubtask: true, parentId: "1", depth: 1 });
    const OTHER = row({ id: "2", key: "NW-1001", summary: "Publish the launch notes" });
    const modeData = (subtasks: ViewData["subtasks"], rows = [PARENT, STEP, LAST_STEP, OTHER]) => viewData([groupOf(rows)], rows, { subtasks });
    const rowOf = (key: RegExp) => screen.getByRole("row", { name: key });
    const caret = (name: "Collapse subtasks" | "Expand subtasks") => screen.findByRole("button", { name });
    const caretOf = (key: RegExp) => {
      const before = rowOf(key).previousElementSibling;
      return before instanceof HTMLButtonElement && /subtasks$/.test(before.getAttribute("aria-label") ?? "") ? before : null;
    };
    const toggleCaretOf = async (key: RegExp) => {
      const button = caretOf(key);
      if (!button) throw new Error(`No subtask caret before ${key}`);
      await userEvent.click(button);
    };

    it("shows a parent's child count as a chip after its title in Hidden", async () => {
      const single = row({ id: "3", key: "NW-1003", summary: "Fix the footer links", childCount: 1 });
      const many = row({ id: "4", key: "NW-1004", summary: "Migrate the blog posts", childCount: 76 });
      await renderList(modeData("hidden", [PARENT, single, many, OTHER]));

      expect(within(await screen.findByRole("row", { name: /NW-1042/ })).getByLabelText("2 child issues")).toBeInTheDocument();
      expect(within(rowOf(/NW-1003/)).getByLabelText("1 child issue")).toBeInTheDocument();
      expect(within(rowOf(/NW-1004/)).getByLabelText("76 child issues")).toBeInTheDocument();
      expect(within(rowOf(/NW-1001/)).queryByLabelText(/child issue/)).not.toBeInTheDocument();
      expect(screen.queryByRole("button", { name: /subtasks$/ })).not.toBeInTheDocument();
    });

    it("indents the subtasks and gives the parent a caret in Hierarchy", async () => {
      await renderList(modeData("hierarchy"));

      expect(await screen.findByRole("row", { name: /NW-1043/ })).toHaveClass("list-row--child");
      expect(rowOf(/NW-1044/)).toHaveClass("list-row--child");
      expect(rowOf(/NW-1042/)).not.toHaveClass("list-row--child");
      expect(rowOf(/NW-1001/)).not.toHaveClass("list-row--child");
      expect(caretOf(/NW-1042/)).toHaveAccessibleName("Collapse subtasks");
      expect(caretOf(/NW-1042/)).toHaveAttribute("aria-expanded", "true");
      expect(within(rowOf(/NW-1042/)).queryByLabelText("2 child issues")).not.toBeInTheDocument();
      expect(caretOf(/NW-1001/)).toBeNull();
    });

    it("leaves the selection where it was when a caret is clicked", async () => {
      await renderList(modeData("hierarchy"));
      await userEvent.click(await screen.findByText("Publish the launch notes"));

      await toggleCaretOf(/NW-1042/);

      expect(rowOf(/NW-1001/)).toHaveAttribute("aria-selected", "true");
      expect(rowOf(/NW-1042/)).toHaveAttribute("aria-selected", "false");
      expect(place().selectedId).toBe("2");
    });

    it("selects nothing when a caret is clicked with no selection", async () => {
      await renderList(modeData("hierarchy"));
      await screen.findByRole("row", { name: /NW-1042/ });

      await toggleCaretOf(/NW-1042/);

      expect(place().selectedId).toBeNull();
    });

    it("shows the key and subtask icon inside the title, before the summary", async () => {
      await renderList(modeData("hierarchy"));

      const step = await screen.findByRole("row", { name: /NW-1043/ });
      const key = within(step).getByText("NW-1043");
      const summary = within(step).getByText("Draft the price table");
      expect(key.compareDocumentPosition(summary) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
      expect(summary.parentElement).toContainElement(key);
      expect(summary.parentElement).toContainElement(step.querySelector<HTMLElement>(".subtask-icon"));
    });

    it("puts the status square after the key and the subtask icon, right before the summary", async () => {
      await renderList(modeData("list"));

      const step = await screen.findByRole("row", { name: /NW-1043/ });
      const key = within(step).getByText("NW-1043");
      const icon = step.querySelector(".subtask-icon")!;
      const square = step.querySelector(".status-square")!;
      const summary = within(step).getByText("Draft the price table");
      const follows = (first: Element, second: Element) => Boolean(first.compareDocumentPosition(second) & Node.DOCUMENT_POSITION_FOLLOWING);
      expect(follows(key, icon)).toBe(true);
      expect(follows(icon, square)).toBe(true);
      expect(follows(square, summary)).toBe(true);
    });

    it("puts the status square after the key of a row without a subtask icon", async () => {
      await renderList(viewData([groupOf([OPEN])], [OPEN]));

      const issue = await screen.findByRole("row", { name: /NW-1042/ });
      const square = issue.querySelector(".status-square")!;
      expect(within(issue).getByText("NW-1042").compareDocumentPosition(square) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
      expect(square.compareDocumentPosition(within(issue).getByText("Redesign the pricing page")) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    });

    it("copies a parent's key in Hierarchy without selecting the row or toggling its subtasks", async () => {
      await renderList(modeData("hierarchy"));

      await userEvent.click(within(await screen.findByRole("row", { name: /NW-1042/ })).getByText("NW-1042"));

      expect(clipboardWrites()).toHaveBeenCalledWith("NW-1042");
      expect(rowOf(/NW-1042/)).toHaveAttribute("aria-selected", "false");
      expect(caretOf(/NW-1042/)).toHaveAccessibleName("Collapse subtasks");
      expect(screen.getByText("Draft the price table")).toBeInTheDocument();
    });

    describe("with several levels in Hierarchy", () => {
      const TOP = row({ id: "20", key: "NW-2001", summary: "Launch the help center", childCount: 2 });
      const MID = row({ id: "21", key: "NW-2002", summary: "Write the onboarding articles", parentId: "20", depth: 1, childCount: 1 });
      const LEAF = row({ id: "22", key: "NW-2003", summary: "Proofread the welcome article", parentId: "21", depth: 2, childCount: 1 });
      const DEEP = row({ id: "23", key: "NW-2004", summary: "Check the screenshots", parentId: "22", depth: 3 });
      const SIBLING = row({ id: "24", key: "NW-2005", summary: "Set up the search index", parentId: "20", depth: 1 });
      const NEXT = row({ id: "25", key: "NW-2006", summary: "Plan the support rota" });
      const tree = [TOP, MID, LEAF, DEEP, SIBLING, NEXT];
      const depthOf = (key: RegExp) => rowOf(key).style.getPropertyValue("--depth");
      const press = (id: string) => act(async () => void (await getPageCommand(id)?.run()));
      const selectedKeys = () =>
        screen
          .getAllByRole("row")
          .filter((r) => r.getAttribute("aria-selected") === "true")
          .map((r) => /NW-\d+/.exec(r.textContent ?? "")?.[0]);

      beforeEach(() => {
        installCommands("main");
      });

      it("indents every row by its depth", async () => {
        await renderList(modeData("hierarchy", tree));

        await screen.findByRole("row", { name: /NW-2001/ });
        expect([/NW-2001/, /NW-2002/, /NW-2003/, /NW-2004/, /NW-2005/, /NW-2006/].map(depthOf)).toEqual(["0", "1", "2", "3", "1", "0"]);
      });

      describe("indent guides", () => {
        const guidesOf = (key: RegExp) => [...rowOf(key).querySelectorAll(".tree-guide")];
        const isMarked = (guide: Element) => guide.classList.contains("tree-guide--through") || guide.classList.contains("tree-guide--end");

        it("draws one hidden guide per level on a nested row and none on a top-level row", async () => {
          await renderList(modeData("hierarchy", tree));

          await screen.findByRole("row", { name: /NW-2003/ });
          expect([/NW-2001/, /NW-2002/, /NW-2003/, /NW-2004/].map((key) => guidesOf(key).length)).toEqual([0, 1, 2, 3]);
          expect(rowOf(/NW-2003/).querySelector(".tree-guides")).toHaveAttribute("aria-hidden", "true");
        });

        it("marks the path up to the parent while the pointer is over a depth-2 row, and no other row", async () => {
          await renderList(modeData("hierarchy", tree));
          await screen.findByRole("row", { name: /NW-2003/ });

          await userEvent.hover(rowOf(/NW-2003/));

          expect(guidesOf(/NW-2003/)[1]).toHaveClass("tree-guide--end");
          expect(guidesOf(/NW-2002/)[0]).toHaveClass("tree-guide--end");
          expect(guidesOf(/NW-2002/)[0]).not.toHaveClass("tree-guide--through");
          expect(guidesOf(/NW-2005/).some(isMarked)).toBe(false);
          expect(guidesOf(/NW-2004/).some(isMarked)).toBe(false);
        });
      });

      it("gives a caret to every row with children at any level, and none to the leaves", async () => {
        await renderList(modeData("hierarchy", tree));

        await screen.findByRole("row", { name: /NW-2001/ });
        for (const key of [/NW-2001/, /NW-2002/, /NW-2003/]) {
          expect(caretOf(key)).toHaveAccessibleName("Collapse subtasks");
        }
        for (const key of [/NW-2004/, /NW-2005/, /NW-2006/]) {
          expect(caretOf(key)).toBeNull();
        }
      });

      it("collapses only the subtree of a mid-level row and leaves its siblings and the rest", async () => {
        await renderList(modeData("hierarchy", tree));

        await screen.findByRole("row", { name: /NW-2002/ });
        await toggleCaretOf(/NW-2002/);

        expect(screen.queryByText("Proofread the welcome article")).not.toBeInTheDocument();
        expect(screen.queryByText("Check the screenshots")).not.toBeInTheDocument();
        expect(screen.getByText("Write the onboarding articles")).toBeInTheDocument();
        expect(screen.getByText("Set up the search index")).toBeInTheDocument();
        expect(screen.getByText("Plan the support rota")).toBeInTheDocument();
        expect(within(rowOf(/NW-2002/)).getByLabelText("1 child issue")).toBeInTheDocument();
      });

      it("moves the selection onto the collapsed row when it held the selected row", async () => {
        await renderList(modeData("hierarchy", tree));
        await userEvent.click(await screen.findByText("Check the screenshots"));

        await toggleCaretOf(/NW-2002/);

        expect(selectedKeys()).toEqual(["NW-2002"]);
      });

      it("collapses an open mid-level row on left and expands it on right", async () => {
        await renderList(modeData("hierarchy", tree));
        await userEvent.click(await screen.findByText("Write the onboarding articles"));

        await press("group.collapse");
        expect(screen.queryByText("Proofread the welcome article")).not.toBeInTheDocument();
        expect(screen.getByText("Set up the search index")).toBeInTheDocument();

        await press("group.expand");
        expect(await screen.findByText("Proofread the welcome article")).toBeInTheDocument();
      });

      it("selects the parent on left from a nested leaf", async () => {
        await renderList(modeData("hierarchy", tree));
        await userEvent.click(await screen.findByText("Check the screenshots"));

        await press("group.collapse");

        expect(selectedKeys()).toEqual(["NW-2003"]);
      });

      it("selects the parent on left from a mid-level row whose subtree is already collapsed", async () => {
        await renderList(modeData("hierarchy", tree));
        await userEvent.click(await screen.findByText("Write the onboarding articles"));
        await press("group.collapse");

        await press("group.collapse");

        expect(selectedKeys()).toEqual(["NW-2001"]);
      });

      it("walks the visible rows with next and previous, skipping a collapsed subtree", async () => {
        await renderList(modeData("hierarchy", tree));
        await screen.findByRole("row", { name: /NW-2002/ });
        await toggleCaretOf(/NW-2002/);
        await userEvent.click(screen.getByText("Write the onboarding articles"));

        await press("issue.next");
        expect(selectedKeys()).toEqual(["NW-2005"]);
        await press("issue.next");
        expect(selectedKeys()).toEqual(["NW-2006"]);
        await press("issue.previous");
        await press("issue.previous");
        expect(selectedKeys()).toEqual(["NW-2002"]);
      });
    });

    it("shows the subtask icon before the title of a subtask in every mode, and no indent in List", async () => {
      await renderList(modeData("list"));

      const step = await screen.findByRole("row", { name: /NW-1043/ });
      const icon = step.querySelector(".subtask-icon");
      expect(icon).not.toBeNull();
      expect(icon!.compareDocumentPosition(within(step).getByText("Draft the price table")) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
      expect(step).not.toHaveClass("list-row--child");
      expect(rowOf(/NW-1042/).querySelector(".subtask-icon")).toBeNull();
      expect(screen.queryByRole("button", { name: /subtasks$/ })).not.toBeInTheDocument();
    });

    it("collapses a parent's subtasks with the caret and leaves its count as a chip", async () => {
      await renderList(modeData("hierarchy"));

      await userEvent.click(await caret("Collapse subtasks"));

      expect(screen.queryByText("Draft the price table")).not.toBeInTheDocument();
      expect(screen.queryByText("Review the price table")).not.toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Expand subtasks" })).toHaveAttribute("aria-expanded", "false");
      expect(within(rowOf(/NW-1042/)).getByLabelText("2 child issues")).toBeInTheDocument();
      expect(rowOf(/NW-1042/)).toHaveAttribute("aria-selected", "false");
    });

    it("expands them again with the caret", async () => {
      await renderList(modeData("hierarchy"));
      await userEvent.click(await caret("Collapse subtasks"));

      await userEvent.click(await caret("Expand subtasks"));

      expect(await screen.findByText("Draft the price table")).toBeInTheDocument();
      expect(screen.getByText("Review the price table")).toBeInTheDocument();
      expect(screen.queryByLabelText("2 child issues")).not.toBeInTheDocument();
    });

    it("saves the collapsed parents in the view's place", async () => {
      await renderList(modeData("hierarchy"));

      await userEvent.click(await caret("Collapse subtasks"));

      expect(place().collapsedParents).toEqual(["1"]);
      await waitFor(() => expect(mocked.placeSet).toHaveBeenCalledWith(11, 101, expect.objectContaining({ collapsedParents: ["1"] })));
    });

    it("restores a saved collapse", async () => {
      mocked.placeGet.mockResolvedValue({ scrollTop: 0, toggled: {}, collapsedParents: ["1"], selectedId: null, peekOpen: false });
      await renderList(modeData("hierarchy"));

      expect(await screen.findByRole("button", { name: "Expand subtasks" })).toBeInTheDocument();
      expect(screen.queryByText("Draft the price table")).not.toBeInTheDocument();
    });

    describe("keys", () => {
      const press = (id: string) => act(async () => void (await getPageCommand(id)?.run()));
      const selectedKeys = () =>
        screen
          .getAllByRole("row")
          .filter((r) => r.getAttribute("aria-selected") === "true")
          .map((r) => /NW-\d+/.exec(r.textContent ?? "")?.[0]);

      beforeEach(() => {
        installCommands("main");
      });

      it("walks into the subtask rows with next and back out with previous", async () => {
        await renderList(modeData("hierarchy"));
        await userEvent.click(await screen.findByText("Redesign the pricing page"));

        await press("issue.next");
        expect(selectedKeys()).toEqual(["NW-1043"]);
        await press("issue.next");
        expect(selectedKeys()).toEqual(["NW-1044"]);
        await press("issue.next");
        expect(selectedKeys()).toEqual(["NW-1001"]);
        await press("issue.previous");
        await press("issue.previous");
        expect(selectedKeys()).toEqual(["NW-1043"]);
      });

      it("skips the subtasks of a collapsed parent", async () => {
        await renderList(modeData("hierarchy"));
        await userEvent.click(await caret("Collapse subtasks"));
        await userEvent.click(screen.getByText("Redesign the pricing page"));

        await press("issue.next");

        expect(selectedKeys()).toEqual(["NW-1001"]);
      });

      it("selects the parent when the subtask is selected and left is pressed", async () => {
        await renderList(modeData("hierarchy"));
        await userEvent.click(await screen.findByText("Review the price table"));

        await press("group.collapse");

        expect(selectedKeys()).toEqual(["NW-1042"]);
        expect(screen.getByText("Review the price table")).toBeInTheDocument();
      });

      it("collapses the subtasks of the selected parent on left and expands them on right", async () => {
        await renderList(modeData("hierarchy"));
        await userEvent.click(await screen.findByText("Redesign the pricing page"));

        await press("group.collapse");
        expect(screen.queryByText("Draft the price table")).not.toBeInTheDocument();
        expect(screen.getByRole("button", { name: "Collapse In Progress" })).toBeInTheDocument();

        await press("group.expand");
        expect(await screen.findByText("Draft the price table")).toBeInTheDocument();
      });

      it("closes the group on left once the parent's subtasks are already collapsed", async () => {
        const groups = [groupOf([PARENT, STEP, LAST_STEP], { key: "a", label: "Alpha" }), groupOf([OTHER], { key: "b", label: "Beta" })];
        await renderList(viewData(groups, [PARENT, STEP, LAST_STEP, OTHER], { subtasks: "hierarchy" }));
        await userEvent.click(await screen.findByText("Redesign the pricing page"));
        await press("group.collapse");

        await press("group.collapse");

        expect(screen.queryByText("Redesign the pricing page")).not.toBeInTheDocument();
        expect(screen.getByRole("button", { name: "Expand Alpha" })).toBeInTheDocument();
      });

      it("closes the group on left from a subtask in List mode, where it has no parent to go to", async () => {
        await renderList(modeData("list"));
        await userEvent.click(await screen.findByText("Review the price table"));

        await press("group.collapse");

        expect(screen.queryByText("Review the price table")).not.toBeInTheDocument();
        expect(screen.getByRole("button", { name: "Expand In Progress" })).toBeInTheDocument();
      });
    });
  });

  describe("the key in a row", () => {
    const keyOf = async (key: string) => within(await screen.findByRole("row", { name: new RegExp(key) })).getByText(key);

    it("copies the key and says so in a toast", async () => {
      await renderList(viewData([groupOf([OPEN])], [OPEN]));

      await userEvent.click(await keyOf("NW-1042"));

      expect(clipboardWrites()).toHaveBeenCalledWith("NW-1042");
      await waitFor(() => expect(shownToasts().map((t) => t.message)).toContain("Copied NW-1042"));
    });

    it("neither selects the row nor opens the preview or the Issue view when clicked", async () => {
      await renderList(viewData([groupOf([OPEN])], [OPEN]), "full");

      await userEvent.click(await keyOf("NW-1042"));

      expect(screen.getByRole("row", { name: /NW-1042/ })).toHaveAttribute("aria-selected", "false");
      expect(place()).toMatchObject({ selectedId: null, peekOpen: false });
      expect(useStore.getState().issueView).toBeNull();
    });

    it("opens no Issue view when double-clicked", async () => {
      await renderList(viewData([groupOf([OPEN])], [OPEN]), "preview");

      await userEvent.dblClick(await keyOf("NW-1042"));

      expect(useStore.getState().issueView).toBeNull();
    });
  });

  describe("row actions", () => {
    const action = (name: string) => screen.findByRole("button", { name });

    it("copies the key without selecting the row", async () => {
      await renderList(viewData([groupOf([OPEN])], [OPEN]));

      await userEvent.click(await action("Copy NW-1042"));

      expect(clipboardWrites()).toHaveBeenCalledWith("NW-1042");
      expect(screen.getByRole("row", { name: /NW-1042/ })).toHaveAttribute("aria-selected", "false");
      expect(place().selectedId).toBeNull();
    });

    it("opens the issue on the Jira site without selecting the row", async () => {
      mocked.connectionGet.mockResolvedValue(connectionView({ siteUrl: "https://example.atlassian.net" }));
      await renderList(viewData([groupOf([OPEN])], [OPEN]));

      await userEvent.click(await action("Open NW-1042 in Jira"));

      expect(mocked.openUrl).toHaveBeenCalledWith("https://example.atlassian.net/browse/NW-1042");
      expect(screen.getByRole("row", { name: /NW-1042/ })).toHaveAttribute("aria-selected", "false");
    });

    it("offers no Open in Jira without a site", async () => {
      await renderList(viewData([groupOf([OPEN])], [OPEN]));
      await screen.findByRole("row", { name: /NW-1042/ });
      await waitFor(() => expect(mocked.connectionGet).toHaveBeenCalled());

      expect(screen.queryByRole("button", { name: /in Jira$/ })).not.toBeInTheDocument();
    });

    it("toggles the issue's bookmark without selecting the row", async () => {
      await renderList(viewData([groupOf([OPEN])], [OPEN]));

      await userEvent.click(await action("Bookmark NW-1042"));

      expect(mocked.pinToggleIssue).toHaveBeenCalledWith("1");
      expect(screen.getByRole("row", { name: /NW-1042/ })).toHaveAttribute("aria-selected", "false");
      expect(place().selectedId).toBeNull();
    });

    it("reads Remove the bookmark of an issue that is bookmarked", async () => {
      mocked.pinsList.mockResolvedValue(pins([pinItem({ target: issueTarget({ id: "1", key: "NW-1042" }) })]));
      await renderList(viewData([groupOf([OPEN])], [OPEN]));

      expect(await action("Remove the bookmark of NW-1042")).toHaveAttribute("aria-pressed", "true");
      expect(screen.queryByRole("button", { name: "Bookmark NW-1042" })).not.toBeInTheDocument();
    });

    it.each([true, false])("offers no Assign to me button in the row toolbar, with changes to Jira on: %s", async (allowJiraChanges) => {
      mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges }) }));
      await renderList(viewData([groupOf([OPEN])], [OPEN]));
      await screen.findByRole("button", { name: "Bookmark NW-1042" });
      await settingsLoaded();

      expect(screen.queryByRole("button", { name: /to me or unassign it$/ })).not.toBeInTheDocument();
    });
  });

  describe("issue keys", () => {
    const FOLLOW_UP = row({ id: "3", key: "NW-1003", summary: "Fix the footer links" });
    const LAST = row({ id: "4", key: "NW-1004", summary: "Plan the content migration" });
    const rows = [OPEN, FOLLOW_UP, LAST];

    const press = (id: string) => act(async () => void (await getPageCommand(id)?.run()));
    const selectedKeys = () =>
      screen
        .getAllByRole("row")
        .filter((r) => r.getAttribute("aria-selected") === "true")
        .map((r) => /NW-\d+/.exec(r.textContent ?? "")?.[0]);

    beforeEach(() => {
      installCommands("main");
    });

    it("selects the first row on the first next, then the following ones", async () => {
      await renderList(viewData([groupOf(rows)], rows));
      await screen.findByRole("row", { name: /NW-1042/ });

      await press("issue.next");
      expect(selectedKeys()).toEqual(["NW-1042"]);

      await press("issue.next");
      expect(selectedKeys()).toEqual(["NW-1003"]);
    });

    it("goes back with previous", async () => {
      await renderList(viewData([groupOf(rows)], rows));
      await userEvent.click(await screen.findByText("Fix the footer links"));

      await press("issue.previous");

      expect(selectedKeys()).toEqual(["NW-1042"]);
    });

    it("stays on the first row at the top and on the last row at the bottom", async () => {
      await renderList(viewData([groupOf(rows)], rows));
      await userEvent.click(await screen.findByText("Redesign the pricing page"));

      await press("issue.previous");
      expect(selectedKeys()).toEqual(["NW-1042"]);

      await press("issue.next");
      await press("issue.next");
      await press("issue.next");
      expect(selectedKeys()).toEqual(["NW-1004"]);
      expect(place().selectedId).toBe("4");
    });

    it("moves through the rows of the open groups in order", async () => {
      const groups = [groupOf([OPEN], { key: "a", label: "Alpha" }), groupOf([FOLLOW_UP], { key: "b", label: "Beta" })];
      await renderList(viewData(groups, [OPEN, FOLLOW_UP]));
      await screen.findByRole("row", { name: /NW-1042/ });

      await press("issue.next");
      await press("issue.next");

      expect(selectedKeys()).toEqual(["NW-1003"]);
    });

    it("keeps the peek open or closed as it was while moving", async () => {
      await renderList(viewData([groupOf(rows)], rows));
      await userEvent.click(await screen.findByText("Redesign the pricing page"));
      await waitFor(() => expect(place().peekOpen).toBe(true), PREVIEW_WAIT);
      await press("peek.close");
      expect(place().peekOpen).toBe(false);

      await press("issue.next");

      expect(place()).toMatchObject({ selectedId: "3", peekOpen: false });
    });

    it("opens the selected issue in the Issue view with the view as origin", async () => {
      await renderList(viewData([groupOf(rows)], rows));
      await userEvent.click(await screen.findByText("Fix the footer links"));

      await press("issue.open");

      expect(useStore.getState().issueView).toEqual({ origin: { listId: 11, viewId: 101 }, stack: ["3"] });
    });

    it("I assigns the selected issue to me or unassigns it while changes to Jira are on", async () => {
      mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: true }) }));
      await renderList(viewData([groupOf(rows)], rows));
      await userEvent.click(await screen.findByText("Fix the footer links"));
      await settingsLoaded();

      await press("issue.toggleMine");

      expect(mocked.issueToggleMine).toHaveBeenCalledWith("3");
    });

    it("I explains that changes to Jira are off instead of changing the issue", async () => {
      await renderList(viewData([groupOf(rows)], rows));
      await userEvent.click(await screen.findByText("Fix the footer links"));

      await press("issue.toggleMine");

      expect(shownToasts().map((t) => [t.kind, t.message])).toEqual([["info", "Changes to Jira are off. Turn them on in Settings → Connection."]]);
      expect(mocked.issueToggleMine).not.toHaveBeenCalled();
    });

    it("D asks Jira for the selected issue's moves while changes to Jira are on", async () => {
      mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: true }) }));
      await renderList(viewData([groupOf(rows)], rows));
      await userEvent.click(await screen.findByText("Fix the footer links"));
      await settingsLoaded();

      await press("issue.changeStatus");

      expect(mocked.issueTransitions).toHaveBeenCalledWith("3");
    });

    it("D explains that changes to Jira are off instead of opening the status menu", async () => {
      await renderList(viewData([groupOf(rows)], rows));
      await userEvent.click(await screen.findByText("Fix the footer links"));

      await press("issue.changeStatus");

      expect(shownToasts().map((t) => [t.kind, t.message])).toEqual([["info", "Changes to Jira are off. Turn them on in Settings → Connection."]]);
      expect(mocked.issueTransitions).not.toHaveBeenCalled();
    });

    it("A asks Rust for the selected issue's team while changes to Jira are on", async () => {
      mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: true }) }));
      await renderList(viewData([groupOf(rows)], rows));
      await userEvent.click(await screen.findByText("Fix the footer links"));
      await settingsLoaded();

      await press("issue.assignTo");

      expect(mocked.issueAssignees).toHaveBeenCalledWith("3");
    });

    it("A explains that changes to Jira are off instead of opening the assignee menu", async () => {
      await renderList(viewData([groupOf(rows)], rows));
      await userEvent.click(await screen.findByText("Fix the footer links"));

      await press("issue.assignTo");

      expect(shownToasts().map((t) => [t.kind, t.message])).toEqual([["info", "Changes to Jira are off. Turn them on in Settings → Connection."]]);
      expect(mocked.issueAssignees).not.toHaveBeenCalled();
    });

    it("I does nothing without a selected issue", async () => {
      await renderList(viewData([groupOf(rows)], rows));
      await screen.findByRole("row", { name: /NW-1042/ });

      await press("issue.toggleMine");

      expect(shownToasts()).toEqual([]);
      expect(mocked.issueToggleMine).not.toHaveBeenCalled();
    });

    it("M toggles the read state of the selected issue", async () => {
      await renderList(viewData([groupOf(rows)], rows));
      await userEvent.click(await screen.findByText("Fix the footer links"));

      await press("issue.markSeen");

      expect(mocked.issueToggleSeen).toHaveBeenCalledWith("3");
    });

    it("M toggles nothing without a selected issue", async () => {
      await renderList(viewData([groupOf(rows)], rows));
      await screen.findByRole("row", { name: /NW-1042/ });

      await press("issue.markSeen");

      expect(mocked.issueToggleSeen).not.toHaveBeenCalled();
    });

    it("closes the selected issue's peek and opens it again", async () => {
      await renderList(viewData([groupOf(rows)], rows));
      await userEvent.click(await screen.findByText("Fix the footer links"));
      await waitFor(() => expect(place()).toMatchObject({ selectedId: "3", peekOpen: true }), PREVIEW_WAIT);

      await press("issue.togglePeek");
      expect(place()).toMatchObject({ selectedId: "3", peekOpen: false });

      await press("issue.togglePeek");
      expect(place()).toMatchObject({ selectedId: "3", peekOpen: true });
    });

    it("opens no peek without a selected issue", async () => {
      await renderList(viewData([groupOf(rows)], rows));
      await screen.findByRole("row", { name: /NW-1042/ });

      await press("issue.togglePeek");

      expect(place().peekOpen).toBe(false);
      expect(place().selectedId).toBeNull();
    });

    it("opens nothing without a selected issue", async () => {
      await renderList(viewData([groupOf(rows)], rows));
      await screen.findByRole("row", { name: /NW-1042/ });

      await press("issue.open");

      expect(useStore.getState().issueView).toBeNull();
    });

    it("opens the selected issue's epic in the Issue view", async () => {
      const inEpic = row({ id: "5", key: "NW-1005", summary: "Review the copy", epic: { id: "9", name: "Launch Q4", color: 2 } });
      await renderList(viewData([groupOf([OPEN, inEpic])], [OPEN, inEpic]));
      await userEvent.click(await screen.findByText("Review the copy"));

      await press("issue.openEpic");

      expect(useStore.getState().issueView).toEqual({ origin: { listId: 11, viewId: 101 }, stack: ["9"] });
    });

    it("opens no epic for an issue without one", async () => {
      await renderList(viewData([groupOf(rows)], rows));
      await userEvent.click(await screen.findByText("Fix the footer links"));

      await press("issue.openEpic");

      expect(useStore.getState().issueView).toBeNull();
    });

    it("collapses the selected row's group", async () => {
      const groups = [groupOf([OPEN], { key: "a", label: "Alpha" }), groupOf([FOLLOW_UP], { key: "b", label: "Beta" })];
      await renderList(viewData(groups, [OPEN, FOLLOW_UP]));
      await userEvent.click(await screen.findByText("Redesign the pricing page"));

      await press("group.collapse");

      expect(screen.queryByText("Redesign the pricing page")).not.toBeInTheDocument();
      expect(screen.getByText("Fix the footer links")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Expand Alpha" })).toBeInTheDocument();
    });
  });

  describe("picking", () => {
    const SECOND = row({ id: "3", key: "NW-1003", summary: "Fix the footer links" });
    const rows = [OPEN, DONE, SECOND];
    const data = () => viewData([groupOf(rows)], rows);
    const press = (id: string) => act(async () => void (await getPageCommand(id)?.run()));
    const box = (key: string) => screen.getByRole("checkbox", { name: `Pick ${key}` });
    const pickedKeys = () =>
      screen
        .getAllByRole("checkbox")
        .filter((b) => (b as HTMLInputElement).checked)
        .map((b) => b.getAttribute("aria-label") ?? "")
        .filter((label) => !label.startsWith("Pick all "))
        .map((label) => label.replace("Pick ", ""));
    const text = (summary: string) => screen.findByText(summary);

    beforeEach(() => {
      installCommands("main");
    });

    it("picks the ⌘-clicked row with the selected one, and opens no preview even after the double-click interval", async () => {
      await renderList(data(), "preview");
      await userEvent.click(await text("Redesign the pricing page"));

      fireEvent.click(await text("Publish the launch notes"), { metaKey: true });
      await pastDoubleClickInterval();

      expect(pickedKeys()).toEqual(["NW-1042", "NW-1001"]);
      expect(place()).toMatchObject({ selectedId: "2", peekOpen: false });
    });

    it("picks only the ⌘-clicked row when nothing is selected", async () => {
      await renderList(data(), "preview");

      fireEvent.click(await text("Publish the launch notes"), { metaKey: true });

      expect(pickedKeys()).toEqual(["NW-1001"]);
    });

    it("unpicks a picked row on a second ⌘-click", async () => {
      await renderList(data(), "preview");
      fireEvent.click(await text("Publish the launch notes"), { metaKey: true });
      fireEvent.click(await text("Fix the footer links"), { metaKey: true });
      expect(pickedKeys()).toEqual(["NW-1001", "NW-1003"]);

      fireEvent.click(await text("Fix the footer links"), { metaKey: true });

      expect(pickedKeys()).toEqual(["NW-1001"]);
    });

    it("marks the picked rows as selected and the others not", async () => {
      await renderList(data(), "preview");

      fireEvent.click(await text("Publish the launch notes"), { metaKey: true });

      expect(screen.getByRole("row", { name: /NW-1001/ })).toHaveAttribute("aria-selected", "true");
      expect(screen.getByRole("row", { name: /NW-1042/ })).toHaveAttribute("aria-selected", "false");
    });

    it("highlights the selected row", async () => {
      await renderList(data(), "preview");

      await userEvent.click(await text("Redesign the pricing page"));

      const selected = screen.getByRole("row", { name: /NW-1042/ });
      expect(selected).toHaveClass("list-row--selected");
      expect(selected).toHaveAttribute("aria-selected", "true");
      expect(screen.getByRole("row", { name: /NW-1001/ })).toHaveAttribute("aria-selected", "false");
    });

    it("highlights the picked rows as picked and keeps the selected highlight on the current row", async () => {
      await renderList(data(), "preview");
      await userEvent.click(await text("Redesign the pricing page"));

      fireEvent.click(await text("Publish the launch notes"), { metaKey: true });

      const current = screen.getByRole("row", { name: /NW-1001/ });
      const other = screen.getByRole("row", { name: /NW-1042/ });
      expect(current).toHaveClass("list-row--picked", "list-row--selected");
      expect(current).toHaveAttribute("aria-selected", "true");
      expect(other).toHaveClass("list-row--picked");
      expect(other).not.toHaveClass("list-row--selected");
      expect(other).toHaveAttribute("aria-selected", "true");
      expect(screen.getByRole("row", { name: /NW-1003/ })).toHaveAttribute("aria-selected", "false");
    });

    it("titles a pick box with its action and key", async () => {
      await renderList(data(), "preview");
      await screen.findByRole("row", { name: /NW-1042/ });
      expect(box("NW-1042")).toHaveAttribute("title", "Pick (X)");

      await userEvent.click(box("NW-1042"));

      expect(box("NW-1042")).toHaveAttribute("title", "Drop from the picks (X)");
    });

    it("shows no extra checkbox for the current row while rows are picked", async () => {
      await renderList(data(), "preview");
      await userEvent.click(await text("Redesign the pricing page"));

      fireEvent.click(await text("Publish the launch notes"), { metaKey: true });

      expect(box("NW-1001")).toBeChecked();
      expect(box("NW-1042")).toBeChecked();
      expect(box("NW-1003")).not.toBeChecked();
      screen.getAllByRole("checkbox").forEach((b) => expect(b).not.toHaveClass("pick-box--shown"));
    });

    it("shows no checkbox without the pointer while nothing is picked", async () => {
      await renderList(data(), "preview");

      await userEvent.click(await text("Redesign the pricing page"));

      screen.getAllByRole("checkbox").forEach((b) => expect(b).not.toHaveClass("pick-box--shown"));
    });

    it("picks the rows from the selected one to the ⇧-clicked one", async () => {
      await renderList(data(), "preview");
      await userEvent.click(await text("Redesign the pricing page"));

      fireEvent.click(await text("Fix the footer links"), { shiftKey: true });

      expect(pickedKeys()).toEqual(["NW-1042", "NW-1001", "NW-1003"]);
    });

    it("picks the range upward when the ⇧-clicked row is above the selected one", async () => {
      await renderList(data(), "preview");
      await userEvent.click(await text("Fix the footer links"));

      fireEvent.click(await text("Publish the launch notes"), { shiftKey: true });

      expect(pickedKeys()).toEqual(["NW-1001", "NW-1003"]);
    });

    it("drops the picks and selects the row on a plain click", async () => {
      await renderList(data(), "preview");
      fireEvent.click(await text("Publish the launch notes"), { metaKey: true });

      await userEvent.click(await text("Fix the footer links"));

      expect(pickedKeys()).toEqual([]);
      expect(place().selectedId).toBe("3");
    });

    it("picks only its own row from the checkbox, leaving the selection and the preview alone", async () => {
      await renderList(data(), "preview");
      await userEvent.click(await text("Redesign the pricing page"));
      await waitFor(() => expect(place().peekOpen).toBe(true), PREVIEW_WAIT);
      await press("peek.close");

      await userEvent.click(box("NW-1003"));
      await pastDoubleClickInterval();

      expect(pickedKeys()).toEqual(["NW-1003"]);
      expect(place()).toMatchObject({ selectedId: "1", peekOpen: false });
      expect(useStore.getState().issueView).toBeNull();
    });

    it("unpicks a row from its checkbox", async () => {
      await renderList(data(), "preview");
      await userEvent.click(await screen.findByRole("checkbox", { name: "Pick NW-1003" }));

      await userEvent.click(box("NW-1003"));

      expect(pickedKeys()).toEqual([]);
    });

    it("opens no Issue view when a checkbox is double-clicked", async () => {
      await renderList(data(), "preview");

      await userEvent.dblClick(await screen.findByRole("checkbox", { name: "Pick NW-1003" }));

      expect(useStore.getState().issueView).toBeNull();
    });

    describe("a group's box", () => {
      const LATER = row({ id: "4", key: "NW-1004", summary: "Review the copy" });
      const alpha = () => groupOf([OPEN, SECOND], { key: "a", label: "Alpha" });
      const beta = (patch: Parameters<typeof groupOf>[1] = {}) => groupOf([DONE, LATER], { key: "b", label: "Beta", ...patch });
      const grouped = (second = beta()) => viewData([alpha(), second], [OPEN, DONE, SECOND, LATER]);
      const renderGrouped = async (second = beta()) => {
        await renderList(grouped(second), "preview");
        await screen.findByRole("row", { name: /NW-1042/ });
      };
      const groupBox = (name: string) => screen.getByRole<HTMLInputElement>("checkbox", { name: `Pick all in ${name}` });
      const count = async (picked: string) => within(await screen.findByRole("toolbar", { name: "Picked issues" })).getByText(picked);

      it("picks all issues of its group and shows their count in the bulk bar", async () => {
        await renderGrouped();

        await userEvent.click(groupBox("Alpha"));

        expect(pickedKeys()).toEqual(["NW-1042", "NW-1003"]);
        expect(groupBox("Alpha")).toBeChecked();
        expect(await count("2 picked")).toBeInTheDocument();
      });

      it("unpicks them again when clicked a second time", async () => {
        await renderGrouped();
        await userEvent.click(groupBox("Alpha"));

        await userEvent.click(groupBox("Alpha"));

        expect(pickedKeys()).toEqual([]);
        expect(groupBox("Alpha")).not.toBeChecked();
      });

      it("shows a dash while only some of the group's issues are picked", async () => {
        await renderGrouped();

        await userEvent.click(box("NW-1042"));

        expect(groupBox("Alpha").indeterminate).toBe(true);
        expect(groupBox("Alpha")).not.toBeChecked();
        expect(groupBox("Beta").indeterminate).toBe(false);
      });

      it("shows no dash once all of the group's issues are picked", async () => {
        await renderGrouped();
        await userEvent.click(box("NW-1042"));

        await userEvent.click(box("NW-1003"));

        expect(groupBox("Alpha").indeterminate).toBe(false);
        expect(groupBox("Alpha")).toBeChecked();
      });

      it("picks the rest of the group when some of it is picked", async () => {
        await renderGrouped();
        await userEvent.click(box("NW-1042"));

        await userEvent.click(groupBox("Alpha"));

        expect(pickedKeys()).toEqual(["NW-1042", "NW-1003"]);
        expect(groupBox("Alpha").indeterminate).toBe(false);
      });

      it("leaves the group open", async () => {
        await renderGrouped();

        await userEvent.click(groupBox("Alpha"));

        expect(screen.getByRole("button", { name: "Collapse Alpha" })).toHaveAttribute("aria-expanded", "true");
        expect(screen.getByText("Redesign the pricing page")).toBeInTheDocument();
      });

      it("leaves a collapsed group collapsed", async () => {
        await renderGrouped(beta({ collapsedByDefault: true }));

        await userEvent.click(groupBox("Beta"));

        expect(screen.getByRole("button", { name: "Expand Beta" })).toHaveAttribute("aria-expanded", "false");
        expect(screen.queryByText("Publish the launch notes")).not.toBeInTheDocument();
      });

      it("picks the hidden rows of a collapsed group", async () => {
        await renderGrouped(beta({ collapsedByDefault: true }));

        await userEvent.click(groupBox("Beta"));
        expect(await count("2 picked")).toBeInTheDocument();
        await userEvent.click(screen.getByRole("button", { name: "Expand Beta" }));

        expect(await screen.findByRole("checkbox", { name: "Pick NW-1001" })).toBeChecked();
        expect(pickedKeys()).toEqual(["NW-1001", "NW-1004"]);
      });

      it("keeps the picks of another group when picking", async () => {
        await renderGrouped();
        await userEvent.click(box("NW-1001"));

        await userEvent.click(groupBox("Alpha"));

        expect(pickedKeys()).toEqual(["NW-1042", "NW-1003", "NW-1001"]);
        expect(groupBox("Beta").indeterminate).toBe(true);
      });

      it("keeps the picks of another group when unpicking", async () => {
        await renderGrouped();
        await userEvent.click(box("NW-1001"));
        await userEvent.click(groupBox("Alpha"));

        await userEvent.click(groupBox("Alpha"));

        expect(pickedKeys()).toEqual(["NW-1001"]);
      });
    });

    describe("a ⌘-double-click", () => {
      const twoTabs = () => mocked.navTabNew.mockResolvedValue(tabbedNav([tab(1, { listId: 11, viewId: 101 }), tab(2, { listId: 11, viewId: 101 })], 1));
      const metaDoubleClick = (target: HTMLElement, shiftKey = false) => {
        fireEvent.click(target, { metaKey: true, shiftKey, detail: 1 });
        fireEvent.click(target, { metaKey: true, shiftKey, detail: 2 });
        fireEvent.dblClick(target, { metaKey: true, shiftKey });
      };

      it("opens the issue in a new tab behind the shown one, leaving the view as it was", async () => {
        twoTabs();
        await renderList(data(), "preview");
        await userEvent.click(await text("Redesign the pricing page"));

        metaDoubleClick(await text("Publish the launch notes"));

        await waitFor(() => expect(mocked.navTabNew).toHaveBeenCalledWith(11, 101, false));
        expect(useStore.getState().parkedIssueViews[2]).toEqual({ origin: { listId: 11, viewId: 101 }, stack: ["2"] });
        expect(mocked.navTabActivate).not.toHaveBeenCalled();
        expect(useStore.getState().issueView).toBeNull();
        expect(pickedKeys()).toEqual([]);
        expect(place().selectedId).toBe("1");
        expect(screen.queryByRole("toolbar", { name: "Picked issues" })).not.toBeInTheDocument();
      });

      it("keeps the rows that were picked before it", async () => {
        twoTabs();
        await renderList(data(), "preview");
        await userEvent.click(await text("Redesign the pricing page"));
        fireEvent.click(await text("Fix the footer links"), { shiftKey: true });
        expect(pickedKeys()).toEqual(["NW-1042", "NW-1001", "NW-1003"]);

        metaDoubleClick(await text("Publish the launch notes"));

        await waitFor(() => expect(mocked.navTabNew).toHaveBeenCalled());
        expect(pickedKeys()).toEqual(["NW-1042", "NW-1001", "NW-1003"]);
      });

      it("also shows the new tab with ⇧", async () => {
        twoTabs();
        await renderList(data(), "preview");

        metaDoubleClick(await text("Publish the launch notes"), true);

        await waitFor(() => expect(mocked.navTabActivate).toHaveBeenCalledWith(2));
        expect(pickedKeys()).toEqual([]);
      });
    });

    describe("Open in a new tab (⇧⌘↩)", () => {
      it("opens the selected issue in a new tab and shows it", async () => {
        mocked.navTabNew.mockResolvedValue(tabbedNav([tab(1, { listId: 11, viewId: 101 }), tab(2, { listId: 11, viewId: 101 })], 1));
        await renderList(data(), "preview");
        await userEvent.click(await text("Publish the launch notes"));

        await press("issue.openInNewTab");

        expect(mocked.navTabNew).toHaveBeenCalledWith(11, 101, false);
        await waitFor(() => expect(mocked.navTabActivate).toHaveBeenCalledWith(2));
        expect(useStore.getState().parkedIssueViews[2]).toEqual({ origin: { listId: 11, viewId: 101 }, stack: ["2"] });
      });

      it("is disabled while no row is selected", async () => {
        await renderList(data(), "preview");
        await screen.findByRole("row", { name: /NW-1042/ });

        expect(getPageCommand("issue.openInNewTab")?.when?.()).toBe(false);
      });
    });

    it("opens nothing on a ⇧-double-click", async () => {
      await renderList(data(), "preview");

      fireEvent.dblClick(await text("Publish the launch notes"), { shiftKey: true });

      expect(useStore.getState().issueView).toBeNull();
      expect(mocked.navTabNew).not.toHaveBeenCalled();
    });

    it("picks every shown row on ⌘A", async () => {
      await renderList(data(), "preview");
      await screen.findByRole("row", { name: /NW-1042/ });

      await press("issue.pickAll");

      expect(pickedKeys()).toEqual(["NW-1042", "NW-1001", "NW-1003"]);
    });

    it("drops the picks on Esc", async () => {
      await renderList(data(), "preview");
      await screen.findByRole("row", { name: /NW-1042/ });
      await press("issue.pickAll");

      await press("peek.close");

      expect(pickedKeys()).toEqual([]);
    });

    it("adds the row below the picks on ⇧J and selects it", async () => {
      await renderList(data(), "preview");
      await userEvent.click(await text("Redesign the pricing page"));

      await press("issue.pickNext");
      expect(pickedKeys()).toEqual(["NW-1042", "NW-1001"]);
      await press("issue.pickNext");

      expect(pickedKeys()).toEqual(["NW-1042", "NW-1001", "NW-1003"]);
      expect(place().selectedId).toBe("3");
    });

    it("adds the row above the picks on ⇧K", async () => {
      await renderList(data(), "preview");
      await userEvent.click(await text("Fix the footer links"));

      await press("issue.pickPrevious");

      expect(pickedKeys()).toEqual(["NW-1001", "NW-1003"]);
    });

    it("keeps the picks when J moves the selection", async () => {
      await renderList(data(), "preview");
      await userEvent.click(await text("Redesign the pricing page"));
      await press("issue.pickNext");

      await press("issue.next");

      expect(pickedKeys()).toEqual(["NW-1042", "NW-1001"]);
      expect(place().selectedId).toBe("3");
    });

    it("keeps the picks when K moves the selection", async () => {
      await renderList(data(), "preview");
      await userEvent.click(await text("Fix the footer links"));
      await press("issue.pickPrevious");

      await press("issue.previous");

      expect(pickedKeys()).toEqual(["NW-1001", "NW-1003"]);
      expect(place().selectedId).toBe("1");
    });

    it("picks the selected row on X and drops it on a second X", async () => {
      await renderList(data(), "preview");
      await userEvent.click(await text("Redesign the pricing page"));

      await press("issue.togglePick");
      expect(pickedKeys()).toEqual(["NW-1042"]);
      expect(within(await screen.findByRole("toolbar", { name: "Picked issues" })).getByText("1 picked")).toBeInTheDocument();

      await press("issue.togglePick");
      expect(pickedKeys()).toEqual([]);
    });

    it("picks two rows with X, J and X", async () => {
      await renderList(data(), "preview");
      await userEvent.click(await text("Redesign the pricing page"));

      await press("issue.togglePick");
      await press("issue.next");
      await press("issue.togglePick");

      expect(pickedKeys()).toEqual(["NW-1042", "NW-1001"]);
      expect(screen.getByRole("row", { name: /NW-1001/ })).toHaveClass("list-row--selected");
    });

    it("disables X while no row is selected", async () => {
      await renderList(data(), "preview");
      await screen.findByRole("row", { name: /NW-1042/ });

      expect(getPageCommand("issue.togglePick")?.when?.()).toBe(false);
    });

    it("opens the preview and drops the picks on Space", async () => {
      await renderList(data(), "preview");
      fireEvent.click(await text("Publish the launch notes"), { metaKey: true });

      await press("issue.togglePeek");

      expect(pickedKeys()).toEqual([]);
      expect(place()).toMatchObject({ selectedId: "2", peekOpen: true });
    });

    it("closes an open preview when rows get picked", async () => {
      await renderList(data(), "preview");
      await userEvent.click(await text("Redesign the pricing page"));
      await waitFor(() => expect(place().peekOpen).toBe(true), PREVIEW_WAIT);

      fireEvent.click(await text("Publish the launch notes"), { metaKey: true });

      expect(pickedKeys()).toEqual(["NW-1042", "NW-1001"]);
      expect(place().peekOpen).toBe(false);
    });

    it("forgets the picks when the view goes away", async () => {
      const { unmount } = await renderList(data(), "preview");
      await screen.findByRole("row", { name: /NW-1042/ });
      await press("issue.pickAll");
      expect(useStore.getState().picked["11:101"]).toEqual(["1", "2", "3"]);

      unmount();

      expect(useStore.getState().picked["11:101"]).toEqual([]);
    });

    describe("the bulk bar", () => {
      const bar = () => screen.queryByRole("toolbar", { name: "Picked issues" });
      const statusButton = () => within(screen.getByRole("toolbar", { name: "Picked issues" })).getByRole("button", { name: "Status" });
      const DONE_STATUS = { statusName: "Done", style: "done" as const, changes: [{ issueId: "1", change: { kind: "transition" as const, transitionId: "31" } }] };

      beforeEach(() => {
        mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: true }) }));
      });

      it("shows no bar while nothing is picked", async () => {
        await renderList(data(), "preview");
        await screen.findByRole("row", { name: /NW-1042/ });

        expect(bar()).not.toBeInTheDocument();
      });

      it("shows the bar with the count once rows are picked", async () => {
        await renderList(data(), "preview");

        fireEvent.click(await text("Publish the launch notes"), { metaKey: true });

        expect(within(await screen.findByRole("toolbar", { name: "Picked issues" })).getByText("1 picked")).toBeInTheDocument();
      });

      it("drops the picks and hides the bar with the × button", async () => {
        await renderList(data(), "preview");
        await screen.findByRole("row", { name: /NW-1042/ });
        await press("issue.pickAll");

        await userEvent.click(await screen.findByRole("button", { name: "Drop the picks" }));

        expect(pickedKeys()).toEqual([]);
        await waitFor(() => expect(bar()).not.toBeInTheDocument());
      });

      it("D opens the bulk status menu for the picks instead of the single issue's", async () => {
        await renderList(data(), "preview");
        await screen.findByRole("row", { name: /NW-1042/ });
        await press("issue.pickAll");
        await waitFor(() => expect(statusButton()).toBeEnabled());

        await press("issue.changeStatus");

        expect(await screen.findByRole("menu", { name: "Status of the picked issues" })).toBeInTheDocument();
        expect(mocked.issuesBulkStatuses).toHaveBeenCalledWith(["1", "2", "3"]);
        expect(mocked.issueTransitions).not.toHaveBeenCalled();
      });

      it("keeps the picks after a bulk change", async () => {
        mocked.issuesBulkStatuses.mockResolvedValue([DONE_STATUS]);
        await renderList(data(), "preview");
        await screen.findByRole("row", { name: /NW-1042/ });
        await press("issue.pickAll");
        await waitFor(() => expect(statusButton()).toBeEnabled());
        await userEvent.click(statusButton());

        await userEvent.click(within(await screen.findByRole("menu", { name: "Status of the picked issues" })).getByRole("menuitem", { name: /Done/ }));

        await waitFor(() => expect(mocked.issuesWriteMany).toHaveBeenCalledWith(DONE_STATUS.changes, "Moved to Done", 3));
        expect(pickedKeys()).toEqual(["NW-1042", "NW-1001", "NW-1003"]);
        expect(bar()).toBeInTheDocument();
      });
    });
  });

  describe("narrow width", () => {
    afterEach(() => {
      vi.unstubAllGlobals();
    });

    it("hides the columns that do not fit from the right and keeps the title", async () => {
      vi.stubGlobal(
        "ResizeObserver",
        class {
          constructor(private callback: (entries: unknown[], observer: unknown) => void) {}
          observe() {
            this.callback([], this);
          }
          unobserve() {}
          disconnect() {}
        },
      );
      spies.push(vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(400));
      const issue = row({ id: "4", key: "NW-1004", summary: "Plan the content migration", assignees: [ALEX], priority: { name: "High", level: 2 } });

      await renderList(viewData([groupOf([issue])], [issue], { columns: ["assignee", "priority"], groupBy: "none" }));

      await screen.findByText("Plan the content migration");
      expect((await screen.findAllByRole("columnheader")).map((h) => h.textContent)).toEqual([""]);
      expect(screen.queryByText("High")).not.toBeInTheDocument();
    });
  });

  describe("columns", () => {
    const withEpic = row({
      id: "4",
      key: "NW-1004",
      summary: "Plan the content migration",
      assignees: [ALEX],
      epic: { id: "9", name: "Launch Q4", color: 2 },
      priority: { name: "High", level: 2 },
    });

    it("shows headers and cells for the view's chosen columns only", async () => {
      await renderList(viewData([groupOf([withEpic])], [withEpic], { columns: ["assignee", "priority"], groupBy: "none" }));

      const headers = (await screen.findAllByRole("columnheader")).map((h) => h.textContent);
      expect(headers).toEqual(["", "Assignee", "Priority"]);
      const issue = screen.getByRole("row", { name: /NW-1004/ });
      expect(within(issue).getByRole("img", { name: "Alex Morgan" })).toBeInTheDocument();
      expect(within(issue).getByText("High")).toBeInTheDocument();
      expect(screen.queryByText("Launch Q4")).not.toBeInTheDocument();
    });

    it("shows the reporter's avatar in the Reporter column, and a dash when the issue has no reporter", async () => {
      mocked.columnsCatalogue.mockResolvedValue([...COLUMNS, { id: "reporter", name: "Reporter", custom: false }]);
      const reported = row({ id: "4", key: "NW-1004", summary: "Plan the content migration", reporter: SAM });
      const unreported = row({ id: "5", key: "NW-1005", summary: "Check the footer links", reporter: null });

      await renderList(viewData([groupOf([reported, unreported])], [reported, unreported], { columns: ["reporter"], groupBy: "none" }));

      expect(await screen.findByRole("columnheader", { name: "Reporter" })).toBeInTheDocument();
      expect(within(screen.getByRole("row", { name: /NW-1004/ })).getByRole("img", { name: "Sam Lee" })).toBeInTheDocument();
      const empty = screen.getByRole("row", { name: /NW-1005/ });
      expect(within(empty).queryByRole("img")).not.toBeInTheDocument();
      expect(empty).toHaveTextContent("—");
    });

    it("shows the status as a pill in the row when the view has the Status column, beside the title's status square", async () => {
      await renderList(viewData([groupOf([OPEN])], [OPEN], { columns: ["status"], groupBy: "none" }));

      expect(await screen.findByRole("columnheader", { name: "Status" })).toBeInTheDocument();
      const issue = screen.getByRole("row", { name: /NW-1042/ });
      expect(within(issue).getByText("In Progress")).toBeInTheDocument();
      expect(issue.querySelector(".status-square")).not.toBeNull();
    });

    it("shows the status type's name as a pill when the view has the Status type column", async () => {
      const inReview = row({ id: "5", key: "NW-1005", summary: "Check the footer links", style: "review", statusName: "Code review" });
      mocked.columnsCatalogue.mockResolvedValue([...COLUMNS, { id: "statusType", name: "Status type", custom: false }]);
      await renderList(viewData([groupOf([inReview])], [inReview], { columns: ["statusType"], groupBy: "none" }));

      expect(await screen.findByRole("columnheader", { name: "Status type" })).toBeInTheDocument();
      const issue = screen.getByRole("row", { name: /NW-1005/ });
      expect(within(issue).getByText("In review")).toHaveClass("status-pill", "status-pill--review");
      expect(within(issue).queryByText("Code review")).not.toBeInTheDocument();
    });

    it("shows the status square but no pill when the view lacks the Status column", async () => {
      await renderList(viewData([groupOf([OPEN])], [OPEN], { columns: ["assignee"], groupBy: "none" }));

      const issue = await screen.findByRole("row", { name: /NW-1042/ });
      expect(within(issue).queryByText("In Progress")).not.toBeInTheDocument();
      expect(issue.querySelector(".status-square")).not.toBeNull();
    });

    it("shows the epic chip when the view has the Epic column", async () => {
      await renderList(viewData([groupOf([withEpic])], [withEpic], { columns: ["epic"] }));

      expect(await screen.findByText("Launch Q4")).toBeInTheDocument();
    });

    it("sets the scroller's column template with the title taking the remaining space", async () => {
      await renderList(viewData([groupOf([withEpic])], [withEpic], { columns: ["assignee", "priority"] }));

      const template = (await screen.findByRole("grid")).style.getPropertyValue("--list-columns");
      expect(template).toMatch(/^minmax\(0, 1fr\) \d+px \d+px$/);
    });

    it("sizes a column wider for a longer value, across all groups", async () => {
      const short = row({ id: "6", key: "NW-1006", priority: { name: "Low", level: 1 } });
      const long = row({ id: "7", key: "NW-1007", priority: { name: "Highest priority of all", level: 3 } });
      const groups = [groupOf([short], { key: "a", label: "Alpha" }), groupOf([long], { key: "b", label: "Beta", collapsedByDefault: true })];
      await renderList(viewData(groups, [short, long], { columns: ["priority"] }));

      const template = (await screen.findByRole("grid")).style.getPropertyValue("--list-columns");
      // 14 + 6 + 23 chars at the 7px estimate, though the longest value sits in a collapsed group
      expect(template).toBe("minmax(0, 1fr) 181px");
    });

    describe("last view and last interaction columns", () => {
      const catalogue = () =>
        mocked.columnsCatalogue.mockResolvedValue([
          ...COLUMNS,
          { id: "lastView", name: "Last view", custom: false },
          { id: "lastInteraction", name: "Last interaction", custom: false },
        ]);
      const cellsOf = async (issue: Row) => {
        catalogue();
        await renderList(viewData([groupOf([issue])], [issue], { columns: ["lastView", "lastInteraction"], groupBy: "none" }));
        return within(await screen.findByRole("row", { name: new RegExp(issue.key) })).getAllByRole("gridcell").slice(1);
      };

      it("shows when the issue was last viewed and last interacted with", async () => {
        const cells = await cellsOf(row({ lastView: "Oct 30", lastInteraction: "Oct 29" }));

        expect(cells.map((c) => c.textContent)).toEqual(["Oct 30", "Oct 29"]);
        expect(screen.getByRole("columnheader", { name: "Last view" })).toBeInTheDocument();
        expect(screen.getByRole("columnheader", { name: "Last interaction" })).toBeInTheDocument();
      });

      it("shows a dash for an issue that was never viewed or interacted with", async () => {
        const cells = await cellsOf(row({ lastView: null, lastInteraction: null }));

        expect(cells.map((c) => c.textContent)).toEqual(["—", "—"]);
      });
    });

    describe("cells without a value", () => {
      const bare = row({ id: "6", key: "NW-1006", summary: "Update the footer" });
      const cellsOf = async (issue: Row) => {
        await renderList(viewData([groupOf([issue])], [issue], { columns: ["assignee", "epic", "priority"], groupBy: "none" }));
        return within(await screen.findByRole("row", { name: new RegExp(issue.key) })).getAllByRole("gridcell").slice(1);
      };

      it("shows a dash in the assignee, epic and priority cells of an issue without them", async () => {
        const cells = await cellsOf(bare);

        expect(cells.map((c) => c.textContent)).toEqual(["—", "—", "—"]);
      });

      it("shows the values and no dash when the issue has them", async () => {
        const cells = await cellsOf(withEpic);

        expect(within(cells[0]).getByRole("img", { name: "Alex Morgan" })).toBeInTheDocument();
        expect(cells[1]).toHaveTextContent("Launch Q4");
        expect(cells[2]).toHaveTextContent("High");
        expect(screen.queryByText("—")).not.toBeInTheDocument();
      });
    });

    it("shows a person custom field as an avatar under the field's name", async () => {
      const reviewed: Row = row({ id: "5", key: "NW-1005", summary: "Review the copy", custom: { customfield_10071: { kind: "person", value: SAM } } });
      await renderList(viewData([groupOf([reviewed])], [reviewed], { columns: ["customfield_10071"] }));

      expect(await screen.findByRole("columnheader", { name: "Reviewer" })).toBeInTheDocument();
      expect(within(screen.getByRole("row", { name: /NW-1005/ })).getByRole("img", { name: "Sam Lee" })).toBeInTheDocument();
    });
  });

  describe("groups", () => {
    const groups = () => [
      groupOf([OPEN], { key: "status:progress", label: "In Progress", mark: { kind: "status", style: "progress" } }),
      groupOf([DONE], { key: "status:done", label: "Done", count: 12, collapsedByDefault: true, mark: { kind: "status", style: "done" } }),
    ];

    const groupRow = (label: string) => screen.getByRole("button", { name: new RegExp(`^(Collapse|Expand) ${label}$`) }).closest<HTMLElement>('[role="row"]')!;

    it("shows a collapsed-by-default group with its header and count but not its rows", async () => {
      await renderList(viewData(groups(), [OPEN, DONE]));

      expect(await screen.findByRole("button", { name: "Done" })).toBeInTheDocument();
      expect(screen.getByText("12")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Expand Done" })).toHaveAttribute("aria-expanded", "false");
      expect(screen.queryByText("Publish the launch notes")).not.toBeInTheDocument();
    });

    it("labels the chevron of an open group as collapsing it", async () => {
      await renderList(viewData(groups(), [OPEN, DONE]));

      expect(await screen.findByRole("button", { name: "Collapse In Progress" })).toHaveAttribute("aria-expanded", "true");
    });

    it("shows the rows of a collapsed group once its chevron is clicked", async () => {
      await renderList(viewData(groups(), [OPEN, DONE]));

      await userEvent.click(await screen.findByRole("button", { name: "Expand Done" }));

      expect(await screen.findByText("Publish the launch notes")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Collapse Done" })).toHaveAttribute("aria-expanded", "true");
    });

    it("hides the rows of an open group when its chevron is clicked", async () => {
      await renderList(viewData(groups(), [OPEN, DONE]));
      expect(await screen.findByText("Redesign the pricing page")).toBeInTheDocument();

      await userEvent.click(screen.getByRole("button", { name: "Collapse In Progress" }));

      expect(screen.queryByText("Redesign the pricing page")).not.toBeInTheDocument();
    });

    it("toggles the group when its tab is clicked, keeping the tab and the count", async () => {
      await renderList(viewData([groupOf([OPEN], { label: "In Progress", count: 7 })], [OPEN]));

      await userEvent.click(await screen.findByRole("button", { name: "In Progress" }));

      expect(screen.queryByText("Redesign the pricing page")).not.toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Expand In Progress" })).toHaveAttribute("aria-expanded", "false");
      expect(screen.getByRole("button", { name: "In Progress" })).toBeInTheDocument();
      expect(screen.getByText("7")).toBeInTheDocument();

      await userEvent.click(screen.getByRole("button", { name: "In Progress" }));

      expect(await screen.findByText("Redesign the pricing page")).toBeInTheDocument();
    });

    describe("a Space group's tab", () => {
      const spaceGroup = (icon: string | null) =>
        groupOf([OPEN], { key: "space:web", label: "Website", mark: { kind: "space", icon, initial: "W", color: "2" } });

      it("shows the Space's initial when it has no icon", async () => {
        await renderList(viewData([spaceGroup(null)], [OPEN], { groupBy: "project" }));

        const tab = await screen.findByRole("button", { name: "Website" });
        expect(within(tab).getByText("W")).toBeInTheDocument();
      });

      it("shows the Space's emoji icon instead of the initial", async () => {
        await renderList(viewData([spaceGroup("🚀")], [OPEN], { groupBy: "project" }));

        const tab = await screen.findByRole("button", { name: "Website" });
        expect(within(tab).getByText("🚀")).toBeInTheDocument();
        expect(within(tab).queryByText("W")).not.toBeInTheDocument();
      });
    });

    it("lists the visible columns' names in every group header", async () => {
      await renderList(viewData(groups(), [OPEN, DONE], { columns: ["assignee", "priority"] }));

      await screen.findByRole("button", { name: "Collapse In Progress" });
      for (const label of ["In Progress", "Done"]) {
        const names = within(groupRow(label)).getAllByRole("columnheader").map((h) => h.textContent);
        expect(names.slice(1)).toEqual(["Assignee", "Priority"]);
      }
    });

    it("shows one tabless header with the column names and no chevron when the view is not grouped", async () => {
      await renderList(viewData([groupOf([OPEN])], [OPEN], { groupBy: "none", columns: ["epic"] }));

      expect(await screen.findByText("Redesign the pricing page")).toBeInTheDocument();
      expect(screen.queryByRole("button", { name: /^(Collapse|Expand) / })).not.toBeInTheDocument();
      expect(screen.getByRole("columnheader", { name: "Epic" })).toBeInTheDocument();
    });

    describe("card positions", () => {
      const second = row({ id: "8", key: "NW-1008", summary: "Update the footer" });
      const third = row({ id: "9", key: "NW-1009", summary: "Archive the old blog" });

      it("marks the first row of a card first and the last row last, with the rows between in the middle", async () => {
        await renderList(viewData([groupOf([OPEN, second, third])], [OPEN, second, third]));

        expect(await screen.findByRole("row", { name: /NW-1042/ })).toHaveClass("list-row--first");
        expect(screen.getByRole("row", { name: /NW-1008/ })).toHaveClass("list-row--middle");
        expect(screen.getByRole("row", { name: /NW-1009/ })).toHaveClass("list-row--last");
      });

      it("marks the only row of a card only", async () => {
        await renderList(viewData([groupOf([OPEN])], [OPEN]));

        expect(await screen.findByRole("row", { name: /NW-1042/ })).toHaveClass("list-row--only");
      });

      it("positions the rows of each group within its own card", async () => {
        await renderList(viewData([groupOf([OPEN, second], { key: "a", label: "Alpha" }), groupOf([third], { key: "b", label: "Beta" })], [OPEN, second, third]));

        expect(await screen.findByRole("row", { name: /NW-1008/ })).toHaveClass("list-row--last");
        expect(screen.getByRole("row", { name: /NW-1009/ })).toHaveClass("list-row--only");
      });
    });

    describe("active header", () => {
      it("marks the header of the group the pointer is over and clears it when the pointer leaves the grid", async () => {
        await renderList(viewData(groups(), [OPEN, DONE]));
        const issue = await screen.findByRole("row", { name: /NW-1042/ });

        await userEvent.hover(issue);

        expect(groupRow("In Progress")).toHaveClass("list-group--active");
        expect(groupRow("Done")).not.toHaveClass("list-group--active");

        await userEvent.unhover(issue);

        expect(groupRow("In Progress")).not.toHaveClass("list-group--active");
      });

      it("moves the mark to another group when the pointer moves there", async () => {
        await renderList(viewData(groups(), [OPEN, DONE]));
        await screen.findByRole("row", { name: /NW-1042/ });

        await userEvent.hover(groupRow("In Progress"));
        await userEvent.hover(groupRow("Done"));

        expect(groupRow("Done")).toHaveClass("list-group--active");
        expect(groupRow("In Progress")).not.toHaveClass("list-group--active");
      });

      it("marks the header of the group that has focus and follows the focus", async () => {
        await renderList(viewData(groups(), [OPEN, DONE]));
        await screen.findByRole("button", { name: "Collapse In Progress" });

        act(() => screen.getByRole("button", { name: "Collapse In Progress" }).focus());

        expect(groupRow("In Progress")).toHaveClass("list-group--active");
        expect(groupRow("Done")).not.toHaveClass("list-group--active");

        act(() => screen.getByRole("button", { name: "Expand Done" }).focus());

        expect(groupRow("Done")).toHaveClass("list-group--active");
        expect(groupRow("In Progress")).not.toHaveClass("list-group--active");
      });

      it("clears the mark when focus leaves the grid", async () => {
        await renderList(viewData(groups(), [OPEN, DONE]));
        await screen.findByRole("button", { name: "Collapse In Progress" });

        const chevron = screen.getByRole("button", { name: "Expand Done" });
        act(() => chevron.focus());
        expect(groupRow("Done")).toHaveClass("list-group--active");
        act(() => chevron.blur());

        expect(groupRow("Done")).not.toHaveClass("list-group--active");
      });
    });
  });

  describe("with motion", () => {
    const groups = () => [
      groupOf([OPEN], { key: "status:progress", label: "In Progress" }),
      groupOf([DONE], { key: "status:done", label: "Done", collapsedByDefault: true }),
    ];

    afterEach(() => {
      vi.useRealTimers();
    });

    async function renderWithMotion() {
      spies.push(stubMotion({ "--motion-slow": "200ms" }));
      await renderList(viewData(groups(), [OPEN, DONE]));
      await screen.findByText("Redesign the pricing page");
      startMotionTimers();
    }

    it("keeps the rows of a collapsing group until the motion time has passed, with the chevron already collapsed", async () => {
      await renderWithMotion();

      await userEvent.click(screen.getByRole("button", { name: "Collapse In Progress" }));

      expect(screen.getByText("Redesign the pricing page")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Expand In Progress" })).toHaveAttribute("aria-expanded", "false");
      await act(() => vi.advanceTimersByTimeAsync(400));
      expect(screen.queryByText("Redesign the pricing page")).not.toBeInTheDocument();
    });

    it("renders the rows of an expanding group at once", async () => {
      await renderWithMotion();

      await userEvent.click(screen.getByRole("button", { name: "Expand Done" }));

      expect(screen.getByText("Publish the launch notes")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Collapse Done" })).toHaveAttribute("aria-expanded", "true");
      await act(() => vi.advanceTimersByTimeAsync(400));
      expect(screen.getByText("Publish the launch notes")).toBeInTheDocument();
    });
  });

  describe("editable cells", () => {
    const EDITABLE = row({
      id: "1",
      key: "NW-1042",
      summary: "Redesign the pricing page",
      assignees: [ALEX],
      epic: { id: "9", name: "Launch Q4", color: 2 },
      priority: { name: "High", level: 2 },
    });
    const REVIEW = { id: "31", statusId: "3", statusName: "In Review", style: "review", opensJira: false } as const;
    const cell = (text: string) => within(screen.getByRole("row", { name: /NW-1042/ })).getByText(text).closest<HTMLElement>('[role="gridcell"]')!;
    const assigneeCell = () => within(screen.getByRole("row", { name: /NW-1042/ })).getByRole("img", { name: "Alex Morgan" }).closest<HTMLElement>('[role="gridcell"]')!;

    const OTHER = row({ id: "2", key: "NW-1001", summary: "Publish the launch notes", priority: { name: "Low", level: 4 } });

    async function renderEditable(patch: Partial<ReturnType<typeof behaviour>> = {}, openWith: IssueOpening | null = null) {
      mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: true, ...patch }) }));
      await renderList(viewData([groupOf([EDITABLE, OTHER])], [EDITABLE, OTHER], { columns: ["status", "assignee", "priority", "epic"], groupBy: "none" }), openWith);
      await settingsLoaded();
    }

    beforeEach(() => {
      mocked.issueTransitions.mockResolvedValue([REVIEW]);
    });

    it("opens the priority menu from the Priority cell, and choosing an entry writes it", async () => {
      await renderEditable();

      await userEvent.click(cell("High"));
      const menu = await screen.findByRole("menu", { name: "Priority of NW-1042" });
      await userEvent.click(within(menu).getByRole("menuitemradio", { name: /Highest/ }));

      expect(mocked.issueWrite).toHaveBeenCalledWith("1", { kind: "priority", name: "Highest" });
    });

    it("opens the status menu from the Status cell", async () => {
      await renderEditable();

      await userEvent.click(cell("In Progress"));

      const menu = await screen.findByRole("menu", { name: "Status of NW-1042" });
      expect(within(menu).getByRole("menuitem", { name: /In Review/ })).toBeInTheDocument();
    });

    it("opens the assignee menu from the Assignee cell", async () => {
      mocked.issueAssignees.mockResolvedValue({ people: [ALEX, SAM], current: ALEX.accountId });
      await renderEditable();

      await userEvent.click(assigneeCell());

      expect(await screen.findByRole("menu", { name: "Assignee of NW-1042" })).toBeInTheDocument();
    });

    it("selects the row when an editable cell is clicked", async () => {
      await renderEditable();

      await userEvent.click(cell("High"));

      expect(screen.getByRole("row", { name: /NW-1042/ })).toHaveAttribute("aria-selected", "true");
    });

    it("opens the status menu from the status square, without opening the preview", async () => {
      await renderEditable({}, "preview");

      await userEvent.click(screen.getByRole("button", { name: "Change the status of NW-1042 (In Progress)" }));
      await pastDoubleClickInterval();

      const menu = await screen.findByRole("menu", { name: "Status of NW-1042" });
      expect(within(menu).getByRole("menuitem", { name: /In Review/ })).toBeInTheDocument();
      expect(place()).toMatchObject({ selectedId: "1", peekOpen: false });
      expect(useStore.getState().issueView).toBeNull();
    });

    it("leaves the status square a plain, named square while changes to Jira are off", async () => {
      await renderEditable({ allowJiraChanges: false });

      expect(screen.queryByRole("button", { name: /Change the status of/ })).not.toBeInTheDocument();
      expect(within(screen.getByRole("row", { name: /NW-1042/ })).getAllByTitle("In Progress").length).toBeGreaterThan(0);
    });

    it("selects the row without opening the preview, even after the double-click interval", async () => {
      await renderEditable({}, "preview");

      await userEvent.click(cell("High"));
      await pastDoubleClickInterval();

      expect(place()).toMatchObject({ selectedId: "1", peekOpen: false });
      expect(screen.getByRole("menu", { name: "Priority of NW-1042" })).toBeInTheDocument();
    });

    it("opens no Issue view when an editable cell is double-clicked", async () => {
      await renderEditable({}, "preview");

      await userEvent.dblClick(cell("High"));
      await pastDoubleClickInterval();

      expect(useStore.getState().issueView).toBeNull();
    });

    it("keeps an open preview open on the row whose cell is clicked", async () => {
      await renderEditable({}, "preview");
      await userEvent.click(screen.getByText("Publish the launch notes"));
      await waitFor(() => expect(place()).toMatchObject({ selectedId: "2", peekOpen: true }), PREVIEW_WAIT);

      await userEvent.click(cell("High"));

      expect(place()).toMatchObject({ selectedId: "1", peekOpen: true });
    });

    it("still opens the preview after the double-click interval when the row itself is clicked", async () => {
      await renderEditable({}, "preview");

      await userEvent.click(screen.getByText("Redesign the pricing page"));

      await waitFor(() => expect(place()).toMatchObject({ selectedId: "1", peekOpen: true }), PREVIEW_WAIT);
    });

    it("marks the editable cells as opening a menu and leaves the other cells alone", async () => {
      await renderEditable();

      expect([cell("High"), cell("In Progress"), assigneeCell()].map((c) => c.getAttribute("aria-haspopup"))).toEqual(["menu", "menu", "menu"]);
      expect(cell("Launch Q4")).not.toHaveAttribute("aria-haspopup");
    });

    it("opens nothing from the Epic cell", async () => {
      await renderEditable();

      await userEvent.click(cell("Launch Q4"));

      expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    });

    it("opens nothing from the Priority cell while priority changes are switched off", async () => {
      await renderEditable({ disabledChanges: ["changePriority"] });

      await userEvent.click(cell("High"));

      expect(cell("High")).not.toHaveAttribute("aria-haspopup");
      expect(screen.queryByRole("menu")).not.toBeInTheDocument();
      expect(mocked.issuePriorities).not.toHaveBeenCalled();
      expect(cell("In Progress")).toHaveAttribute("aria-haspopup", "menu");
    });

    it("opens no menu from any cell while changes to Jira are off", async () => {
      await renderEditable({ allowJiraChanges: false });

      await userEvent.click(cell("High"));
      await userEvent.click(cell("In Progress"));

      expect(screen.queryByRole("menu")).not.toBeInTheDocument();
      expect(cell("High")).not.toHaveAttribute("aria-haspopup");
      expect(cell("In Progress")).not.toHaveAttribute("aria-haspopup");
    });
  });

  describe("virtualization", () => {
    it("renders only the visible part of 5,000 rows", async () => {
      const many = Array.from({ length: 5000 }, (_, i) => row({ id: String(i), key: `NW-${i + 1}`, summary: `Task ${i + 1}` }));
      await renderList(viewData([groupOf(many)], many));

      await screen.findByText("Task 1");
      const rendered = within(screen.getByRole("grid")).getAllByRole("row").length;
      expect(rendered).toBeGreaterThan(0);
      expect(rendered).toBeLessThan(200);
    });
  });
});
