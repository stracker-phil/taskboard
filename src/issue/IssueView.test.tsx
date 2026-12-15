import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClientProvider } from "@tanstack/react-query";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { bindingOf, getPageCommand, listPageCommands, pageCommandForKey, shownToasts } from "@burrow/ui";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type Capability, type IssueDetail, type Row, type ViewPlace } from "../api";
import { installCommands } from "../commands";
import { issueKey } from "../queries/issues";
import { createQueryClient } from "../queries/queryClient";
import type { IssueOrigin } from "../state/slices/issueView";
import { narrowingKey } from "../state/slices/narrowing";
import { resetStore, useStore } from "../state/store";
import { clipboardWrites } from "../test/clipboard";
import { emulateContentEditable } from "../test/contentEditable";
import { metaClick, metaShiftClick } from "../test/modifierClick";
import { tab, tabbedNav } from "../test/nav";
import { attachment, commentItem, groupOf, issueDetail, related, relatedIssue, row, SAM, viewData } from "../test/issues";
import { connectionView } from "../test/jira";
import { pinItem, pins } from "../test/pins";
import { behaviour, settings } from "../test/settings";
import { sidebarTree, space } from "../test/spaces";
import { listNode, view } from "../test/views";
import { prStatus, pullRequest } from "../test/pullRequests";
import { webLink } from "../test/webLinks";
import { IssueView } from "./IssueView";

const mocked = vi.mocked(api, true);

const keyCommand = (key: string, shiftKey = false, target: EventTarget | null = document.activeElement) =>
  pageCommandForKey({ key, metaKey: false, ctrlKey: false, altKey: false, shiftKey, target });

const ORIGIN: IssueOrigin = { listId: 11, viewId: 101 };
const EPIC = issueDetail({ id: "10001", key: "NW-1001", issueType: "Epic", summary: "Checkout", isEpic: true, epic: null, commentCount: 1 });

function serve(...issues: IssueDetail[]) {
  mocked.issueGet.mockImplementation(async (id) => {
    const found = issues.find((issue) => issue.id === id);
    if (!found) throw Object.assign(new Error("No such issue"), { kind: "not_found", code: null });
    return found;
  });
}

const STEP_ISSUES = ["10041", "10042", "10043", "10044"].map((id) => issueDetail({ id, key: `NW-${id.slice(1)}`, summary: `Step ${id}` }));
const stepRows = (...ids: string[]) => ids.map((id) => row({ id, key: `NW-${id.slice(1)}` }));

function Stepping() {
  const view = useStore((s) => s.issueView);
  return view ? <IssueView id={view.stack.at(-1)!} origin={view.origin} /> : null;
}

/** Renders the Issue view the way the app does: it shows whichever issue is on top of the store's stack. */
function renderStepping(id: string, place: Partial<ViewPlace> = {}) {
  resetStore({ issueView: { origin: ORIGIN, stack: [id] } });
  useStore.getState().updatePlace(ORIGIN.listId, ORIGIN.viewId, place);
  const client = createQueryClient();
  const view = render(
    <QueryClientProvider client={client}>
      <Stepping />
    </QueryClientProvider>,
  );
  return { ...view, client };
}

function renderIssue(id = "10042", origin = ORIGIN) {
  resetStore({ issueView: { origin, stack: [id] } });
  const client = createQueryClient();
  const view = render(
    <QueryClientProvider client={client}>
      <IssueView id={id} origin={origin} />
    </QueryClientProvider>,
  );
  return { ...view, client };
}

const stack = () => useStore.getState().issueView?.stack;
const title = (name: string) => screen.findByRole("heading", { level: 1, name });

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  mocked.pinsList.mockResolvedValue(pins());
  mocked.getSettings.mockResolvedValue(settings());
  serve(issueDetail(), EPIC);
  mocked.issueRelated.mockResolvedValue(related());
  mocked.issueActivity.mockResolvedValue([]);
  mocked.issueSyncComments.mockResolvedValue(false);
  mocked.viewRows.mockResolvedValue(viewData([], []));
  mocked.connectionGet.mockResolvedValue(connectionView({ siteUrl: "" }));
  mocked.sidebarTree.mockResolvedValue(sidebarTree([space({ lists: [listNode({ id: 21, name: "My open issues" })] })]));
  mocked.viewsOf.mockResolvedValue([view()]);
});

describe("IssueView", () => {
  describe("header", () => {
    it("bookmarks the issue from the Bookmark this issue button", async () => {
      renderIssue();
      await title("Checkout: address validation for DACH postcodes");

      await userEvent.click(await screen.findByRole("button", { name: "Bookmark this issue" }));
      await userEvent.click(screen.getByRole("button", { name: "Until removed" }));
      await userEvent.click(screen.getByRole("button", { name: "Bookmark" }));

      expect(mocked.pinCreate).toHaveBeenCalledWith("issue", "10042", "untilUnpinned", null);
    });

    it("removes the bookmark of a bookmarked issue from the same button", async () => {
      mocked.pinsList.mockResolvedValue(pins([pinItem({ id: 6 })]));
      renderIssue();
      await title("Checkout: address validation for DACH postcodes");

      await userEvent.click(await screen.findByRole("button", { name: "Remove bookmark" }));

      expect(mocked.pinRemove).toHaveBeenCalledWith(6);
    });

    it("shows the breadcrumb with the Space, the view the issue was opened from and the key", async () => {
      renderIssue();

      await title("Checkout: address validation for DACH postcodes");
      const crumbs = within(screen.getByRole("navigation", { name: "Breadcrumb" }));
      expect(await crumbs.findByText("List")).toBeInTheDocument();
      expect(crumbs.getByText("Website relaunch")).toBeInTheDocument();
      expect(crumbs.getByText("NW-1042")).toBeInTheDocument();
    });

    it("names the list instead of a view when opened from a filter list", async () => {
      renderIssue("10042", { listId: 21, viewId: 201 });

      const crumbs = within(screen.getByRole("navigation", { name: "Breadcrumb" }));
      expect(await crumbs.findByText("My open issues")).toBeInTheDocument();
      expect(crumbs.getByText("Website relaunch")).toBeInTheDocument();
    });

    it("opens the Space from its breadcrumb button", async () => {
      renderIssue();
      const crumbs = within(screen.getByRole("navigation", { name: "Breadcrumb" }));

      await userEvent.click(await crumbs.findByRole("button", { name: "Website relaunch" }));

      expect(mocked.navGo).toHaveBeenCalledWith(11, null);
    });

    it.each([
      ["view", { listId: 11, viewId: 101 }, "List"],
      ["filter list", { listId: 21, viewId: 201 }, "My open issues"],
    ])("opens the %s the issue was opened from, at its view, from its breadcrumb button", async (_kind, origin, name) => {
      renderIssue("10042", origin);
      const crumbs = within(screen.getByRole("navigation", { name: "Breadcrumb" }));

      await userEvent.click(await crumbs.findByRole("button", { name }));

      expect(mocked.navGo).toHaveBeenCalledWith(origin.listId, origin.viewId);
    });

    it("copies the link to the issue and says so in a toast on the Jira site", async () => {
      mocked.connectionGet.mockResolvedValue(connectionView({ siteUrl: "https://example.atlassian.net" }));
      renderIssue();

      await userEvent.click(await screen.findByRole("button", { name: "Copy the link to NW-1042" }));

      expect(clipboardWrites()).toHaveBeenCalledWith("https://example.atlassian.net/browse/NW-1042");
      await waitFor(() => expect(shownToasts().map((t) => t.message)).toContain("Copied the link to NW-1042"));
    });

    it("copies the key from the breadcrumb and says so in a toast", async () => {
      renderIssue();
      const crumbs = within(screen.getByRole("navigation", { name: "Breadcrumb" }));

      await userEvent.click(await crumbs.findByText("NW-1042"));

      expect(clipboardWrites()).toHaveBeenCalledWith("NW-1042");
      await waitFor(() => expect(shownToasts().map((t) => t.message)).toContain("Copied NW-1042"));
    });

    it("copies the key from the title line too", async () => {
      renderIssue();
      await title("Checkout: address validation for DACH postcodes");
      const crumbs = screen.getByRole("navigation", { name: "Breadcrumb" });
      const inTitleLine = screen.getAllByTitle("Click to copy").find((el) => !crumbs.contains(el))!;

      await userEvent.click(inTitleLine);

      expect(clipboardWrites()).toHaveBeenCalledWith("NW-1042");
    });

    it("offers no copy link button without a site", async () => {
      renderIssue();

      await title("Checkout: address validation for DACH postcodes");
      await waitFor(() => expect(mocked.connectionGet).toHaveBeenCalled());
      expect(screen.queryByRole("button", { name: /^Copy the link to/ })).not.toBeInTheDocument();
    });

    it("goes back to the origin from the Close button", async () => {
      renderIssue();

      await userEvent.click(await screen.findByRole("button", { name: "Close" }));

      expect(useStore.getState().issueView).toBeNull();
    });

    it("goes back to the previous issue from Close when the issue was opened from another one", async () => {
      renderIssue();
      act(() => useStore.getState().openRelated("10001"));

      await userEvent.click(await screen.findByRole("button", { name: "Close" }));

      expect(stack()).toEqual(["10042"]);
    });

    it("has no Back button and no Updated time", async () => {
      renderIssue();
      await title("Checkout: address validation for DACH postcodes");

      expect(screen.queryByRole("button", { name: /^Back/ })).not.toBeInTheDocument();
      expect(screen.queryByText(/^Updated/)).not.toBeInTheDocument();
    });

    it("puts Close last, after the other header actions", async () => {
      mocked.connectionGet.mockResolvedValue(connectionView({ siteUrl: "https://example.atlassian.net" }));
      renderIssue();
      await screen.findByRole("button", { name: "Open in Jira" });

      const order = ["Previous issue", "Next issue", "Mark as unread", "Bookmark this issue", "Copy as Markdown", "Open in Jira", "Close"];
      const buttons = screen.getAllByRole("button").map((b) => b.getAttribute("aria-label"));
      expect(buttons.filter((label) => label && order.includes(label))).toEqual(order);
    });

    it("offers Open in Jira as an icon button on the Jira site", async () => {
      mocked.connectionGet.mockResolvedValue(connectionView({ siteUrl: "https://example.atlassian.net" }));
      renderIssue();

      const open = await screen.findByRole("button", { name: "Open in Jira" });
      expect(open.textContent).toBe("");
      await userEvent.click(open);

      expect(mocked.openUrl).toHaveBeenCalledWith("https://example.atlassian.net/browse/NW-1042");
    });

    it("copies the issue as Markdown and says so in a toast", async () => {
      mocked.issueMarkdown.mockResolvedValue("# NW-1042 Checkout");
      renderIssue();

      await userEvent.click(await screen.findByRole("button", { name: "Copy as Markdown" }));

      expect(mocked.issueMarkdown).toHaveBeenCalledWith("10042");
      await waitFor(() => expect(clipboardWrites()).toHaveBeenCalledWith("# NW-1042 Checkout"));
      await waitFor(() => expect(shownToasts().map((t) => t.message)).toContain("Copied NW-1042 as Markdown"));
    });

    it("copies nothing and shows an error toast when the Markdown cannot be made", async () => {
      mocked.issueMarkdown.mockRejectedValue({ kind: "db", message: "Disk full", code: null });
      renderIssue();

      await userEvent.click(await screen.findByRole("button", { name: "Copy as Markdown" }));

      await waitFor(() => expect(shownToasts().map((t) => t.message)).toContain("Could not make the Markdown: Disk full"));
      expect(clipboardWrites()).not.toHaveBeenCalled();
    });

    it("registers the issue.copyMarkdown command without a default key", () => {
      installCommands("main");

      expect(listPageCommands().find((c) => c.id === "issue.copyMarkdown")?.title).toBe("Copy issue as Markdown");
      expect(bindingOf("issue.copyMarkdown", {})).toBeNull();
    });

    it("offers no Open in Jira without a site", async () => {
      renderIssue();

      await title("Checkout: address validation for DACH postcodes");
      await waitFor(() => expect(mocked.connectionGet).toHaveBeenCalled());
      expect(screen.queryByRole("button", { name: "Open in Jira" })).not.toBeInTheDocument();
    });
  });

  describe("previous and next", () => {
    const rows: Row[] = [row({ id: "10041", key: "NW-1041" }), row({ id: "10042", key: "NW-1042" }), row({ id: "10043", key: "NW-1043" })];

    beforeEach(() => {
      mocked.viewRows.mockResolvedValue(viewData([groupOf(rows)], rows));
    });

    it("moves to the neighbors in the order of the view the issue was opened from", async () => {
      renderIssue("10042");
      const next = screen.getByRole("button", { name: "Next issue" });
      await waitFor(() => expect(next).toBeEnabled());

      await userEvent.click(next);
      expect(stack()).toEqual(["10043"]);
    });

    it("moves to the previous issue", async () => {
      renderIssue("10042");
      const previous = screen.getByRole("button", { name: "Previous issue" });
      await waitFor(() => expect(previous).toBeEnabled());

      await userEvent.click(previous);

      expect(stack()).toEqual(["10041"]);
    });

    it("records a view of the issue when it opens", async () => {
      renderIssue("10042");

      await waitFor(() => expect(mocked.issueViewed).toHaveBeenCalledWith("10042"));
    });

    it("records a view of each issue stepped to with Next and Previous", async () => {
      renderStepping("10042");
      const next = screen.getByRole("button", { name: "Next issue" });
      await waitFor(() => expect(next).toBeEnabled());

      await userEvent.click(next);
      await waitFor(() => expect(mocked.issueViewed).toHaveBeenCalledWith("10043"));
      const previous = screen.getByRole("button", { name: "Previous issue" });
      await waitFor(() => expect(previous).toBeEnabled());
      await userEvent.click(previous);

      await waitFor(() => expect(mocked.issueViewed.mock.calls.map(([id]) => id)).toEqual(["10042", "10043", "10042"]));
    });

    it("disables Previous on the first issue", async () => {
      renderIssue("10041");

      await waitFor(() => expect(screen.getByRole("button", { name: "Next issue" })).toBeEnabled());
      expect(screen.getByRole("button", { name: "Previous issue" })).toBeDisabled();
    });

    it("disables Next on the last issue", async () => {
      renderIssue("10043");

      await waitFor(() => expect(screen.getByRole("button", { name: "Previous issue" })).toBeEnabled());
      expect(screen.getByRole("button", { name: "Next issue" })).toBeDisabled();
    });

    it("follows the order of the origin view with its unsaved Me chip and filter", async () => {
      const draft = { field: "priority", op: "is", value: "High" } as const;
      renderIssue("10042");
      act(() => useStore.getState().setNarrowing(narrowingKey(11, 101), { me: true, view: [draft] }));

      await waitFor(() => expect(mocked.viewRows).toHaveBeenCalledWith(11, 101, { me: true, text: "", epic: null, person: null, listDraft: null, viewDraft: [draft], meOn: null }));
    });

    it("follows the person the origin view saved", async () => {
      mocked.viewsOf.mockResolvedValue([view({ person: "demo-account-2" })]);

      renderIssue("10042");

      await waitFor(() => expect(mocked.viewRows).toHaveBeenCalledWith(11, 101, expect.objectContaining({ person: "demo-account-2" })));
    });

    it("follows the Me chip the origin view saved", async () => {
      mocked.viewsOf.mockResolvedValue([view({ onlyMine: true })]);

      renderIssue("10042");

      await waitFor(() => expect(mocked.viewRows).toHaveBeenCalledWith(11, 101, expect.objectContaining({ me: true })));
    });

    it("disables both when the issue is not in the origin view", async () => {
      renderIssue("10001");

      await waitFor(() => expect(mocked.viewRows).toHaveBeenCalled());
      expect(screen.getByRole("button", { name: "Previous issue" })).toBeDisabled();
      expect(screen.getByRole("button", { name: "Next issue" })).toBeDisabled();
    });
  });

  describe("stepping with J and K", () => {
    const press = (id: string) => act(async () => void (await getPageCommand(id)?.run()));
    const stepTitle = (id: string) => title(`Step ${id}`);

    beforeEach(() => {
      installCommands("main");
      serve(...STEP_ISSUES);
    });

    async function ready() {
      await waitFor(() => expect(screen.getByRole("button", { name: "Next issue" })).toBeEnabled());
    }

    it("keeps the previous issue on screen until the next one has loaded", async () => {
      let release: (issue: IssueDetail) => void = () => {};
      const pending = new Promise<IssueDetail>((resolve) => (release = resolve));
      mocked.issueGet.mockImplementation(async (id) => (id === "10043" ? pending : STEP_ISSUES.find((issue) => issue.id === id)!));
      mocked.viewRows.mockResolvedValue(viewData([groupOf(stepRows("10041", "10042", "10043"))], stepRows("10041", "10042", "10043")));
      renderStepping("10042");
      await stepTitle("10042");
      await ready();

      await press("issue.next");

      expect(screen.getByRole("heading", { level: 1, name: "Step 10042" })).toBeInTheDocument();
      await act(async () => release(STEP_ISSUES[2]));
      expect(await stepTitle("10043")).toBeInTheDocument();
      expect(screen.queryByRole("heading", { level: 1, name: "Step 10042" })).not.toBeInTheDocument();
    });

    it("shows a neighbor at once because it was loaded ahead", async () => {
      const rows = stepRows("10041", "10042", "10043");
      mocked.viewRows.mockResolvedValue(viewData([groupOf(rows)], rows));
      const { client } = renderStepping("10042");
      await stepTitle("10042");
      await ready();
      await waitFor(() => expect(client.getQueryData(issueKey("10043"))).toBeDefined());

      await press("issue.next");

      expect(screen.getByRole("heading", { level: 1, name: "Step 10043" })).toBeInTheDocument();
    });

    it("steps back with K", async () => {
      const rows = stepRows("10041", "10042", "10043");
      mocked.viewRows.mockResolvedValue(viewData([groupOf(rows)], rows));
      renderStepping("10042");
      await stepTitle("10042");
      await ready();

      await press("issue.previous");

      expect(await stepTitle("10041")).toBeInTheDocument();
    });

    it("skips the issues of a group the List has collapsed", async () => {
      const [a, b, c] = [stepRows("10041", "10042"), stepRows("10043"), stepRows("10044")];
      mocked.viewRows.mockResolvedValue(
        viewData([groupOf(a, { key: "status:a" }), groupOf(b, { key: "status:b" }), groupOf(c, { key: "status:c" })], [...a, ...b, ...c]),
      );
      renderStepping("10042", { toggled: { "status:b": false } });
      await stepTitle("10042");
      await ready();

      await press("issue.next");

      expect(await stepTitle("10044")).toBeInTheDocument();
    });

    it("skips a group that is collapsed by default and steps into one the List opened", async () => {
      const [a, b, c] = [stepRows("10041"), stepRows("10042"), stepRows("10043")];
      mocked.viewRows.mockResolvedValue(
        viewData(
          [groupOf(a, { key: "status:a" }), groupOf(b, { key: "status:b", collapsedByDefault: true }), groupOf(c, { key: "status:c", collapsedByDefault: true })],
          [...a, ...b, ...c],
        ),
      );
      renderStepping("10041", { toggled: { "status:c": true } });
      await stepTitle("10041");
      await ready();

      await press("issue.next");

      expect(await stepTitle("10043")).toBeInTheDocument();
    });

    it("skips the subtasks of a collapsed parent in Hierarchy", async () => {
      const rows = [row({ id: "10041", key: "NW-1041" }), row({ id: "10042", key: "NW-1042", depth: 1, isSubtask: true, parentId: "10041" }), row({ id: "10043", key: "NW-1043" })];
      mocked.viewRows.mockResolvedValue(viewData([groupOf(rows)], rows, { subtasks: "hierarchy" }));
      renderStepping("10041", { collapsedParents: ["10041"] });
      await stepTitle("10041");
      await ready();

      await press("issue.next");

      expect(await stepTitle("10043")).toBeInTheDocument();
    });

    it("steps into the subtasks of an expanded parent in Hierarchy", async () => {
      const rows = [row({ id: "10041", key: "NW-1041" }), row({ id: "10042", key: "NW-1042", depth: 1, isSubtask: true, parentId: "10041" }), row({ id: "10043", key: "NW-1043" })];
      mocked.viewRows.mockResolvedValue(viewData([groupOf(rows)], rows, { subtasks: "hierarchy" }));
      renderStepping("10041");
      await stepTitle("10041");
      await ready();

      await press("issue.next");

      expect(await stepTitle("10042")).toBeInTheDocument();
    });

    it("steps through every row of the view when the shown issue is hidden in the List", async () => {
      const [a, b, c] = [stepRows("10041"), stepRows("10042"), stepRows("10043")];
      mocked.viewRows.mockResolvedValue(
        viewData([groupOf(a, { key: "status:a" }), groupOf(b, { key: "status:b" }), groupOf(c, { key: "status:c" })], [...a, ...b, ...c]),
      );
      renderStepping("10042", { toggled: { "status:b": false } });
      await stepTitle("10042");
      await ready();

      await press("issue.previous");

      expect(await stepTitle("10041")).toBeInTheDocument();
    });

    it("leaves the last shown issue selected in the origin view when going back", async () => {
      const rows = stepRows("10041", "10042", "10043", "10044");
      mocked.viewRows.mockResolvedValue(viewData([groupOf(rows)], rows));
      renderStepping("10041");
      await stepTitle("10041");
      await ready();

      await press("issue.next");
      await stepTitle("10042");
      await press("issue.next");
      await stepTitle("10043");
      await press("issue.back");

      expect(useStore.getState().issueView).toBeNull();
      expect(useStore.getState().places[narrowingKey(ORIGIN.listId, ORIGIN.viewId)].selectedId).toBe("10043");
    });
  });

  describe("main column", () => {
    it("shows the type badge, key, comment count and title", async () => {
      renderIssue();

      expect(await title("Checkout: address validation for DACH postcodes")).toBeInTheDocument();
      expect(screen.getByText("Story")).toBeInTheDocument();
      expect(screen.getByText("4 comments")).toBeInTheDocument();
    });

    it("uses the singular for one comment", async () => {
      serve(issueDetail({ commentCount: 1 }));
      renderIssue();

      expect(await screen.findByText("1 comment")).toBeInTheDocument();
    });

    it("counts the attachments on the type line and lists them in an Attachments section", async () => {
      serve(issueDetail({ attachments: [attachment(), attachment({ id: "30002", filename: "wireframes.png", badge: "PNG" })] }));
      renderIssue();

      expect(await screen.findByText("2 attachments")).toBeInTheDocument();
      const section = within(screen.getByRole("region", { name: "Attachments" }));
      expect(section.getByRole("button", { name: /^release-notes\.pdf/ })).toBeInTheDocument();
      expect(section.getByRole("button", { name: /^wireframes\.png/ })).toBeInTheDocument();
    });

    it("previews an attachment of the issue when its tile is clicked", async () => {
      serve(issueDetail({ attachments: [attachment({ id: "30002", filename: "wireframes.png", badge: "PNG" })] }));
      renderIssue();

      await userEvent.click(await screen.findByRole("button", { name: /^wireframes\.png/ }));

      expect(mocked.attachmentPreview).toHaveBeenCalledWith("10042", "30002");
    });

    it("uses the singular for one attachment", async () => {
      serve(issueDetail({ attachments: [attachment()] }));
      renderIssue();

      expect(await screen.findByText("1 attachment")).toBeInTheDocument();
    });

    it("mentions no attachments and shows no section when there are none", async () => {
      renderIssue();

      await title("Checkout: address validation for DACH postcodes");
      expect(screen.queryByText(/attachment/)).not.toBeInTheDocument();
      expect(screen.queryByRole("region", { name: "Attachments" })).not.toBeInTheDocument();
    });

    it("shows the sanitized description as text without its tags", async () => {
      serve(issueDetail({ descriptionHtml: "<p>Validate <strong>DACH</strong> postcodes.</p><script>alert(1)</script>" }));
      renderIssue();

      const description = within(await screen.findByRole("region", { name: "Description" }));
      expect(description.getByText("DACH")).toBeInTheDocument();
      expect(description.queryByText(/alert/)).not.toBeInTheDocument();
    });

    it("says there is no description when there is none", async () => {
      serve(issueDetail({ descriptionHtml: null }));
      renderIssue();

      expect(await screen.findByText("No description.")).toBeInTheDocument();
    });

    it("says the issue is no longer in the cache when Rust cannot find it", async () => {
      mocked.issueGet.mockRejectedValue({ kind: "not_found", message: "No such issue", code: null });
      renderIssue();

      expect(await screen.findByText("This issue is no longer in the cache.")).toBeInTheDocument();
      expect(screen.queryByRole("heading", { level: 1 })).not.toBeInTheDocument();
    });

    it("names the reason when the issue fails to load for another cause", async () => {
      mocked.issueGet.mockRejectedValue({ kind: "db", message: "Disk full", code: null });
      renderIssue();

      expect(await screen.findByText("Could not load this issue: Disk full")).toBeInTheDocument();
      expect(screen.queryByText("This issue is no longer in the cache.")).not.toBeInTheDocument();
    });

    it("lists the issue's web links", async () => {
      mocked.issueWebLinks.mockResolvedValue([webLink()]);
      renderIssue();

      const section = within(await screen.findByRole("region", { name: "Web links" }));
      expect(section.getByRole("button", { name: /Postcode guide/ })).toHaveTextContent("docs.example.com");
    });

    it("shows the pull requests after the fields and before the links and the description", async () => {
      serve(issueDetail());
      mocked.issuePullRequests.mockResolvedValue({ items: [pullRequest({ status: prStatus() })], refreshInMs: null });
      mocked.issueRelated.mockResolvedValue(related({ links: [{ relation: "blocks", issue: relatedIssue() }] }));
      renderIssue();

      const pullRequests = await screen.findByRole("region", { name: "Pull requests" });
      const links = await screen.findByRole("region", { name: "Links" });
      const before = (a: HTMLElement, b: HTMLElement) => Boolean(a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING);
      expect(before(pullRequests, links)).toBe(true);
      expect(before(pullRequests, screen.getByRole("region", { name: "Description" }))).toBe(true);
    });

    it("asks Rust to sync the issue's comments", async () => {
      renderIssue();

      await waitFor(() => expect(mocked.issueSyncComments).toHaveBeenCalledWith("10042"));
    });

    it("asks Rust to sync the issue's history and web links", async () => {
      renderIssue();

      await waitFor(() => expect(mocked.issueSyncHistory).toHaveBeenCalledWith("10042"));
      expect(mocked.issueSyncWebLinks).toHaveBeenCalledWith("10042");
    });

    it("shows no toast when the history and web link syncs fail", async () => {
      mocked.issueSyncHistory.mockRejectedValue({ kind: "network", message: "Offline", code: null });
      mocked.issueSyncWebLinks.mockRejectedValue({ kind: "network", message: "Offline", code: null });
      renderIssue();

      expect(await title("Checkout: address validation for DACH postcodes")).toBeInTheDocument();
      await waitFor(() => expect(mocked.issueSyncHistory).toHaveBeenCalled());
      expect(shownToasts()).toEqual([]);
    });

    it("keeps showing the cached issue when the comment sync fails", async () => {
      mocked.issueSyncComments.mockRejectedValue({ kind: "network", message: "Offline", code: null });
      renderIssue();

      expect(await title("Checkout: address validation for DACH postcodes")).toBeInTheDocument();
    });
  });

  describe("an issue Jira deleted", () => {
    const GONE = issueDetail({ gone: true });

    it("shows the notice about the cached copy", async () => {
      serve(GONE);
      renderIssue();

      expect(await screen.findByText(/^Deleted in Jira or you lost access\. Last synced .+\. This is the cached copy\.$/)).toBeInTheDocument();
      expect(await title("Checkout: address validation for DACH postcodes")).toBeInTheDocument();
    });

    it("forgets the issue and closes the Issue view from Remove from cache", async () => {
      serve(GONE);
      renderIssue();

      await userEvent.click(await screen.findByRole("button", { name: "Remove from cache" }));

      expect(mocked.issueForget).toHaveBeenCalledWith("10042");
      await waitFor(() => expect(useStore.getState().issueView).toBeNull());
    });

    it("keeps the Issue view open and shows a toast when forgetting fails", async () => {
      serve(GONE);
      mocked.issueForget.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      renderIssue();

      await userEvent.click(await screen.findByRole("button", { name: "Remove from cache" }));

      await waitFor(() => expect(shownToasts().map((t) => t.message)).toContain("Could not remove it from the cache: Disk full"));
      expect(useStore.getState().issueView).not.toBeNull();
    });

    it("offers Remove bookmark in the notice for a pinned issue", async () => {
      serve(GONE);
      mocked.pinsList.mockResolvedValue(pins([pinItem({ id: 6 })]));
      renderIssue();

      await userEvent.click(await screen.findByText("Remove bookmark"));

      expect(mocked.pinRemove).toHaveBeenCalledWith(6);
    });

    it("shows no notice for a live issue", async () => {
      renderIssue();

      await title("Checkout: address validation for DACH postcodes");
      expect(screen.queryByText(/Deleted in Jira/)).not.toBeInTheDocument();
    });
  });

  describe("unread changes", () => {
    const SINCE = { label: "Since you last looked", text: "Moved to Review." };
    const UNREAD = issueDetail({ since: SINCE, unread: true });

    afterEach(() => {
      vi.useRealTimers();
    });

    it("shows the banner with Mark as read, which marks the issue read", async () => {
      serve(UNREAD);
      renderIssue();

      expect(await screen.findByRole("status")).toHaveTextContent("Since you last looked: Moved to Review.");
      await userEvent.click(within(screen.getByRole("status")).getByRole("button", { name: "Mark as read" }));

      expect(mocked.issuesMarkSeen).toHaveBeenCalledWith(["10042"]);
    });

    it("shows an error toast when marking read fails", async () => {
      serve(UNREAD);
      mocked.issuesMarkSeen.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      renderIssue();

      await userEvent.click(within(await screen.findByRole("status")).getByRole("button", { name: "Mark as read" }));

      await waitFor(() => expect(shownToasts().map((t) => t.message)).toContain("Could not mark it read: Disk full"));
    });

    it("shows no banner for an issue without unread changes", async () => {
      renderIssue();

      await title("Checkout: address validation for DACH postcodes");
      expect(screen.queryByRole("status")).not.toBeInTheDocument();
    });

    describe("the header toggle", () => {
      it("reads Mark as read on an unread issue and marks it read", async () => {
        serve(issueDetail({ unread: true }));
        renderIssue();

        await userEvent.click(await screen.findByRole("button", { name: "Mark as read" }));

        expect(mocked.issuesMarkSeen).toHaveBeenCalledWith(["10042"]);
      });

      it("reads Mark as unread on a read issue and marks it unread", async () => {
        renderIssue();

        await userEvent.click(await screen.findByRole("button", { name: "Mark as unread" }));

        expect(mocked.issueMarkUnread).toHaveBeenCalledWith("10042");
        expect(screen.queryByRole("button", { name: "Mark as read" })).not.toBeInTheDocument();
      });

      it("shows an error toast when marking unread fails", async () => {
        mocked.issueMarkUnread.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
        renderIssue();

        await userEvent.click(await screen.findByRole("button", { name: "Mark as unread" }));

        await waitFor(() => expect(shownToasts().map((t) => t.message)).toContain("Could not mark it unread: Disk full"));
      });
    });

    describe("marking unread while the issue is open", () => {
      async function markUnreadAndRefresh(client: ReturnType<typeof renderIssue>["client"]) {
        await userEvent.click(await screen.findByRole("button", { name: "Mark as unread" }));
        serve(issueDetail({ unread: true }), EPIC);
        await act(() => client.invalidateQueries({ queryKey: issueKey("10042") }));
        await screen.findByRole("button", { name: "Mark as read" });
      }

      it("keeps the issue unread instead of marking it read after the delay", async () => {
        vi.useFakeTimers({ shouldAdvanceTime: true });
        const { client } = renderIssue();

        await markUnreadAndRefresh(client);
        await vi.advanceTimersByTimeAsync(5000);

        expect(mocked.issuesMarkSeen).not.toHaveBeenCalled();
      });

      it("keeps the issue unread when an activity item is marked unread", async () => {
        vi.useFakeTimers({ shouldAdvanceTime: true });
        mocked.issueActivity.mockResolvedValue([commentItem()]);
        const { client } = renderIssue();

        await userEvent.click(await screen.findByRole("button", { name: "Mark unread from here" }));
        serve(issueDetail({ unread: true }), EPIC);
        await act(() => client.invalidateQueries({ queryKey: issueKey("10042") }));
        await screen.findByRole("button", { name: "Mark as read" });
        await vi.advanceTimersByTimeAsync(5000);

        expect(mocked.issuesMarkSeen).not.toHaveBeenCalled();
      });

      it("marks the issue read as usual once another issue was shown in between", async () => {
        vi.useFakeTimers({ shouldAdvanceTime: true });
        const { client, rerender } = renderIssue();
        await markUnreadAndRefresh(client);
        const show = (id: string) =>
          rerender(
            <QueryClientProvider client={client}>
              <IssueView id={id} origin={ORIGIN} />
            </QueryClientProvider>,
          );

        show("10001");
        await title("Checkout");
        await vi.advanceTimersByTimeAsync(3000);
        show("10042");
        await vi.advanceTimersByTimeAsync(2500);

        expect(mocked.issuesMarkSeen).toHaveBeenCalledWith(["10042"]);
      });
    });

    async function openUnseen() {
      vi.useFakeTimers();
      serve(UNREAD);
      const view = renderIssue();
      await vi.waitFor(() => expect(screen.getByRole("status")).toBeInTheDocument());
      await act(() => vi.advanceTimersByTimeAsync(0));
      return view;
    }

    it("marks the issue read once it has been open for the default two seconds", async () => {
      await openUnseen();

      await vi.advanceTimersByTimeAsync(1500);
      expect(mocked.issuesMarkSeen).not.toHaveBeenCalled();
      await vi.advanceTimersByTimeAsync(700);

      expect(mocked.issuesMarkSeen).toHaveBeenCalledWith(["10042"]);
    });

    it("marks an unread issue read after the delay even without a banner", async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      serve(issueDetail({ unread: true, since: null }));
      renderIssue();
      await screen.findByRole("button", { name: "Mark as read" });

      await vi.advanceTimersByTimeAsync(2500);

      expect(mocked.issuesMarkSeen).toHaveBeenCalledWith(["10042"]);
    });

    it("marks the issue read at once when the delay in the settings is 0", async () => {
      mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ seenAfterSeconds: 0 }) }));

      await openUnseen();
      await vi.advanceTimersByTimeAsync(50);

      expect(mocked.issuesMarkSeen).toHaveBeenCalledWith(["10042"]);
    });

    it("does not mark the issue read when the view is left before the delay", async () => {
      const { unmount } = await openUnseen();

      await vi.advanceTimersByTimeAsync(1000);
      unmount();
      await vi.advanceTimersByTimeAsync(5000);

      expect(mocked.issuesMarkSeen).not.toHaveBeenCalled();
    });

    it("never marks a read issue", async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      renderIssue();
      await title("Checkout: address validation for DACH postcodes");

      await vi.advanceTimersByTimeAsync(5000);

      expect(mocked.issuesMarkSeen).not.toHaveBeenCalled();
    });
  });

  describe("field grid", () => {
    it("shows status, assignee, epic, release, priority and sprint", async () => {
      serve(issueDetail({ sprint: "Sprint 24" }));
      renderIssue();

      await title("Checkout: address validation for DACH postcodes");
      expect(screen.getByText("In Progress")).toBeInTheDocument();
      expect(screen.getByText("Alex Morgan")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Checkout" })).toBeInTheDocument();
      expect(screen.getByText("2.4.0")).toBeInTheDocument();
      expect(screen.getByText("High")).toBeInTheDocument();
      expect(screen.getByText("Sprint 24")).toBeInTheDocument();
    });

    it("shows None for the fields an issue does not have", async () => {
      serve(issueDetail({ epic: null, assignees: [], releases: [], priority: null, sprint: null }));
      renderIssue();

      await title("Checkout: address validation for DACH postcodes");
      expect(screen.getAllByText("None")).toHaveLength(5);
    });

    it("shows the reporter with an avatar and name after the assignee", async () => {
      serve(issueDetail({ reporter: SAM }));
      renderIssue();

      await title("Checkout: address validation for DACH postcodes");
      const reporter = screen.getByText("Reporter", { selector: "dt" });
      expect(reporter.nextElementSibling).toHaveTextContent("Sam Lee");
      expect(within(reporter.nextElementSibling as HTMLElement).getByRole("img", { name: "Sam Lee" })).toBeInTheDocument();
      const labels = screen.getAllByText(/^(Status|Assignee|Reporter|Epic|Release|Priority|Sprint)$/, { selector: "dt" }).map((t) => t.textContent);
      expect(labels.indexOf("Reporter")).toBe(labels.indexOf("Assignee") + 1);
    });

    it("shows None as the reporter when the issue has none", async () => {
      serve(issueDetail({ reporter: null }));
      renderIssue();

      await title("Checkout: address validation for DACH postcodes");
      expect(screen.getByText("Reporter", { selector: "dt" }).nextElementSibling).toHaveTextContent("None");
    });

    it("shows the custom fields, a person with an avatar", async () => {
      serve(
        issueDetail({
          reporter: null,
          custom: [
            { id: "customfield_10071", name: "Reviewer", value: { kind: "person", value: SAM }, html: null },
            { id: "customfield_10072", name: "Story points", value: { kind: "text", value: "5" }, html: null },
            { id: "customfield_10073", name: "Client", value: null, html: null },
          ],
        }),
      );
      renderIssue();

      await title("Checkout: address validation for DACH postcodes");
      expect(screen.getByText("Reviewer")).toBeInTheDocument();
      expect(screen.getByText("Sam Lee")).toBeInTheDocument();
      expect(screen.getByRole("img", { name: "Sam Lee" })).toBeInTheDocument();
      expect(screen.getByText("Story points")).toBeInTheDocument();
      expect(screen.getByText("5")).toBeInTheDocument();
      expect(screen.getByText("Client")).toBeInTheDocument();
    });

    it("shows a rich text custom field as a section after the description, not in the grid", async () => {
      serve(
        issueDetail({
          custom: [{ id: "customfield_10080", name: "Acceptance criteria", value: null, html: "<p>Postcodes <strong>validate</strong> on blur.</p><script>alert(1)</script>" }],
        }),
      );
      renderIssue();

      await title("Checkout: address validation for DACH postcodes");
      const section = screen.getByRole("region", { name: "Acceptance criteria" });
      expect(within(section).getByRole("heading", { name: "Acceptance criteria" })).toBeInTheDocument();
      expect(section).toHaveTextContent("Postcodes validate on blur.");
      expect(screen.queryByText(/alert/)).not.toBeInTheDocument();
      expect(screen.getByRole("region", { name: "Description" }).compareDocumentPosition(section) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
      expect(screen.getAllByText("Acceptance criteria")).toHaveLength(1);
    });

    it.each(["", "   ", "<p> </p>"])("shows no section for a rich text custom field whose html is %j", async (html) => {
      serve(issueDetail({ custom: [{ id: "customfield_10080", name: "Acceptance criteria", value: null, html }] }));
      renderIssue();

      await title("Checkout: address validation for DACH postcodes");
      expect(screen.queryByRole("region", { name: "Acceptance criteria" })).not.toBeInTheDocument();
    });

    it("leaves out Epic and Sprint for an epic", async () => {
      renderIssue("10001");

      await title("Checkout");
      expect(screen.queryByText("Sprint")).not.toBeInTheDocument();
      expect(screen.getAllByText("Epic")).toHaveLength(1);
      expect(screen.getByText("Release")).toBeInTheDocument();
    });

    it("opens the epic when its chip is clicked", async () => {
      renderIssue();

      await userEvent.click(await screen.findByRole("button", { name: "Checkout" }));

      expect(stack()).toEqual(["10042", "10001"]);
    });
  });

  describe("links", () => {
    it("opens a linked issue", async () => {
      mocked.issueRelated.mockResolvedValue(related({ links: [{ relation: "blocks", issue: relatedIssue() }] }));
      renderIssue();

      const links = within(await screen.findByRole("region", { name: "Links" }));
      expect(links.getByText("blocks")).toBeInTheDocument();
      await userEvent.click(links.getByRole("button", { name: /NW-1051/ }));

      expect(stack()).toEqual(["10042", "10051"]);
    });

    it("shows a linked issue the cache does not hold as disabled", async () => {
      mocked.issueRelated.mockResolvedValue(related({ links: [{ relation: "is blocked by", issue: relatedIssue({ id: null }) }] }));
      renderIssue();

      expect(await within(await screen.findByRole("region", { name: "Links" })).findByRole("button", { name: /NW-1051/ })).toBeDisabled();
    });

    it("has no Links section without links", async () => {
      renderIssue();

      await title("Checkout: address validation for DACH postcodes");
      await waitFor(() => expect(mocked.issueRelated).toHaveBeenCalled());
      expect(screen.queryByRole("region", { name: "Links" })).not.toBeInTheDocument();
    });
  });

  describe("adding links", () => {
    const allowChanges = (disabledChanges: Capability[] = []) =>
      mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: true, disabledChanges }) }));

    it("ends the meta line with a Link issue and an Add web link chip while changes to Jira are on", async () => {
      allowChanges();
      renderIssue();

      expect(await screen.findByRole("button", { name: "Link issue" })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Add web link" })).toBeInTheDocument();
    });

    it("shows no chips while changes to Jira are off", async () => {
      renderIssue();
      await title("Checkout: address validation for DACH postcodes");
      await waitFor(() => expect(mocked.getSettings).toHaveBeenCalled());

      expect(screen.queryByRole("button", { name: "Link issue" })).not.toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Add web link" })).not.toBeInTheDocument();
    });

    it.each([
      ["linkIssues", "Link issue", "Add web link"],
      ["addWebLink", "Add web link", "Link issue"],
    ] as const)("hides only the chip of a capability that is switched off (%s)", async (off, hidden, kept) => {
      allowChanges([off]);
      renderIssue();

      expect(await screen.findByRole("button", { name: kept })).toBeInTheDocument();
      expect(screen.queryByRole("button", { name: hidden })).not.toBeInTheDocument();
    });

    it("opens the issue key form with its field focused when Link issue is clicked", async () => {
      allowChanges();
      renderIssue();

      await userEvent.click(await screen.findByRole("button", { name: "Link issue" }));

      const field = await screen.findByRole("textbox", { name: "Issue key" });
      expect(field).toHaveAttribute("placeholder", "NW-1042");
      await waitFor(() => expect(field).toHaveFocus());
      expect(screen.getByRole("region", { name: "Links" })).toBeInTheDocument();
    });

    it("opens the web link form with its address field focused when Add web link is clicked", async () => {
      allowChanges();
      renderIssue();

      await userEvent.click(await screen.findByRole("button", { name: "Add web link" }));

      await waitFor(() => expect(screen.getByRole("textbox", { name: "Link address" })).toHaveFocus());
      expect(screen.getByRole("region", { name: "Web links" })).toBeInTheDocument();
    });

    it("keeps only one form open when the other chip is clicked", async () => {
      allowChanges();
      renderIssue();
      await userEvent.click(await screen.findByRole("button", { name: "Link issue" }));
      await screen.findByRole("textbox", { name: "Issue key" });

      await userEvent.click(screen.getByRole("button", { name: "Add web link" }));

      await screen.findByRole("textbox", { name: "Link address" });
      await waitFor(() => expect(screen.queryByRole("textbox", { name: "Issue key" })).not.toBeInTheDocument());
    });

    it("closes the form again on Cancel", async () => {
      allowChanges();
      renderIssue();
      await userEvent.click(await screen.findByRole("button", { name: "Link issue" }));
      await screen.findByRole("textbox", { name: "Issue key" });

      await userEvent.click(screen.getByRole("button", { name: "Cancel" }));

      await waitFor(() => expect(screen.queryByRole("textbox", { name: "Issue key" })).not.toBeInTheDocument());
    });
  });

  describe("children", () => {
    const children = {
      open: [relatedIssue({ id: "10051", key: "NW-1051" }), relatedIssue({ id: "10052", key: "NW-1052", summary: "Saved addresses" })],
      done: [
        relatedIssue({ id: "10053", key: "NW-1053", summary: "Cart totals", style: "done" }),
        relatedIssue({ id: "10054", key: "NW-1054", summary: "Payment methods", style: "done" }),
      ],
    };

    it("lists an epic's open Child issues and keeps the done ones behind a toggle", async () => {
      mocked.issueRelated.mockResolvedValue(related({ children }));
      renderIssue("10001");

      const section = within(await screen.findByRole("region", { name: "Child issues" }));
      expect(section.getByRole("button", { name: /NW-1051/ })).toBeInTheDocument();
      expect(section.getByRole("button", { name: /NW-1052/ })).toBeInTheDocument();
      expect(section.queryByRole("button", { name: /NW-1053/ })).not.toBeInTheDocument();
    });

    it("shows and hides the done children from the toggle", async () => {
      mocked.issueRelated.mockResolvedValue(related({ children }));
      renderIssue("10001");
      const section = within(await screen.findByRole("region", { name: "Child issues" }));

      await userEvent.click(section.getByRole("button", { name: "Show 2 done" }));

      expect(section.getByRole("button", { name: /NW-1053/ })).toBeInTheDocument();
      expect(section.getByRole("button", { name: /NW-1054/ })).toBeInTheDocument();

      await userEvent.click(section.getByRole("button", { name: "Hide 2 done" }));

      expect(section.queryByRole("button", { name: /NW-1053/ })).not.toBeInTheDocument();
    });

    it("has no done toggle when every child is open", async () => {
      mocked.issueRelated.mockResolvedValue(related({ children: { open: children.open, done: [] } }));
      renderIssue("10001");

      await screen.findByRole("region", { name: "Child issues" });
      expect(screen.queryByRole("button", { name: /done$/ })).not.toBeInTheDocument();
    });

    it("opens a child issue", async () => {
      mocked.issueRelated.mockResolvedValue(related({ children }));
      renderIssue("10001");

      await userEvent.click(await screen.findByRole("button", { name: /NW-1052/ }));

      expect(stack()).toEqual(["10001", "10052"]);
    });

    it("copies a child issue's key without opening it", async () => {
      mocked.issueRelated.mockResolvedValue(related({ children }));
      renderIssue("10001");
      const row = await screen.findByRole("button", { name: /NW-1052/ });

      await userEvent.click(within(row).getByText("NW-1052"));

      expect(clipboardWrites()).toHaveBeenCalledWith("NW-1052");
      expect(stack()).toEqual(["10001"]);
    });

    it("narrows the origin view to the epic and closes the Issue view from Open as list view", async () => {
      mocked.issueRelated.mockResolvedValue(related({ children }));
      renderIssue("10001");

      await userEvent.click(await screen.findByRole("button", { name: "Open as list view" }));

      expect(useStore.getState().narrowings[narrowingKey(11, 101)]).toMatchObject({ epic: "10001" });
      expect(useStore.getState().issueView).toBeNull();
    });

    it("calls the children of a task Subtasks and offers no list view", async () => {
      mocked.issueRelated.mockResolvedValue(related({ children }));
      renderIssue("10042");

      expect(await screen.findByRole("region", { name: "Subtasks" })).toBeInTheDocument();
      expect(screen.queryByRole("region", { name: "Child issues" })).not.toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Open as list view" })).not.toBeInTheDocument();
    });

    it("has no section when there are no children", async () => {
      renderIssue("10001");

      await title("Checkout");
      await waitFor(() => expect(mocked.issueRelated).toHaveBeenCalled());
      expect(screen.queryByRole("region", { name: "Child issues" })).not.toBeInTheDocument();
      expect(screen.queryByRole("region", { name: "Subtasks" })).not.toBeInTheDocument();
    });
  });

  describe("issue keys", () => {
    const press = (id: string) => act(async () => void (await getPageCommand(id)?.run()));

    beforeEach(() => {
      installCommands("main");
    });

    it("M marks an unread issue read", async () => {
      serve(issueDetail({ unread: true }));
      renderIssue("10042");
      await title("Checkout: address validation for DACH postcodes");

      await press("issue.markSeen");

      expect(mocked.issuesMarkSeen).toHaveBeenCalledWith(["10042"]);
      expect(mocked.issueMarkUnread).not.toHaveBeenCalled();
    });

    it("M marks a read issue unread", async () => {
      renderIssue("10042");
      await title("Checkout: address validation for DACH postcodes");

      await press("issue.markSeen");

      expect(mocked.issueMarkUnread).toHaveBeenCalledWith("10042");
      expect(mocked.issuesMarkSeen).not.toHaveBeenCalled();
    });

    it("I assigns the open issue to me or unassigns it while changes to Jira are on", async () => {
      mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: true }) }));
      renderIssue("10042");
      await screen.findByRole("button", { name: "Change the status of NW-1042" });

      await press("issue.toggleMine");

      expect(mocked.issueToggleMine).toHaveBeenCalledWith("10042");
    });

    it.each([true, false])("offers no Assign to me or Unassign button, with changes to Jira on: %s", async (allowJiraChanges) => {
      mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges }) }));
      renderIssue("10042");
      await title("Checkout: address validation for DACH postcodes");
      if (allowJiraChanges) await screen.findByRole("button", { name: "Change the status of NW-1042" });

      expect(screen.queryByRole("button", { name: /Assign NW-1042|Unassign NW-1042/ })).not.toBeInTheDocument();
    });

    it("D asks Jira for the open issue's moves while changes to Jira are on", async () => {
      mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: true }) }));
      renderIssue("10042");
      await screen.findByRole("button", { name: "Change the status of NW-1042" });

      await press("issue.changeStatus");

      expect(mocked.issueTransitions).toHaveBeenCalledWith("10042");
    });

    it("D explains that changes to Jira are off instead of opening the status menu", async () => {
      renderIssue("10042");
      await title("Checkout: address validation for DACH postcodes");

      await press("issue.changeStatus");

      expect(shownToasts().map((t) => [t.kind, t.message])).toEqual([["info", "Changes to Jira are off. Turn them on in Settings → Connection."]]);
      expect(mocked.issueTransitions).not.toHaveBeenCalled();
    });

    it("A asks Rust for the open issue's team while changes to Jira are on", async () => {
      mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: true }) }));
      renderIssue("10042");
      await screen.findByRole("button", { name: "Change the status of NW-1042" });

      await press("issue.assignTo");

      expect(mocked.issueAssignees).toHaveBeenCalledWith("10042");
    });

    it("A explains that changes to Jira are off instead of opening the assignee menu", async () => {
      renderIssue("10042");
      await title("Checkout: address validation for DACH postcodes");

      await press("issue.assignTo");

      expect(shownToasts().map((t) => [t.kind, t.message])).toEqual([["info", "Changes to Jira are off. Turn them on in Settings → Connection."]]);
      expect(mocked.issueAssignees).not.toHaveBeenCalled();
    });

    it("shows the assignee as a Change the assignee button while changes to Jira are on", async () => {
      mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: true }) }));
      renderIssue("10042");

      expect(await screen.findByRole("button", { name: "Change the assignee of NW-1042" })).toBeInTheDocument();
    });

    it("shows the plain assignee while changes to Jira are off", async () => {
      renderIssue("10042");
      await title("Checkout: address validation for DACH postcodes");

      expect(screen.queryByRole("button", { name: "Change the assignee of NW-1042" })).not.toBeInTheDocument();
    });

    it("shows the status as a Change the status button while changes to Jira are on", async () => {
      mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: true }) }));
      renderIssue("10042");

      expect(await screen.findByRole("button", { name: "Change the status of NW-1042" })).toBeInTheDocument();
    });

    it("I explains that changes to Jira are off instead of changing the open issue", async () => {
      renderIssue("10042");
      await title("Checkout: address validation for DACH postcodes");

      await press("issue.toggleMine");

      expect(shownToasts().map((t) => [t.kind, t.message])).toEqual([["info", "Changes to Jira are off. Turn them on in Settings → Connection."]]);
      expect(mocked.issueToggleMine).not.toHaveBeenCalled();
    });

    const allowChanges = (disabledChanges: Capability[] = []) =>
      mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: true, disabledChanges }) }));
    const infoToasts = () => shownToasts().map((t) => [t.kind, t.message]);
    const WRITES_OFF = ["info", "Changes to Jira are off. Turn them on in Settings → Connection."];

    it.each([
      ["c", false, "issue.comment"],
      ["l", false, "issue.linkIssue"],
      ["L", true, "issue.addWebLink"],
    ])("resolves %s (shift: %s) to %s", async (key, shiftKey, id) => {
      renderIssue("10042");
      await title("Checkout: address validation for DACH postcodes");

      const command = keyCommand(key, shiftKey);

      expect(command?.id).toBe(id);
    });

    it("C focuses the comment box", async () => {
      allowChanges();
      renderIssue("10042");
      const box = await screen.findByRole("textbox", { name: "Add a comment" });

      await press("issue.comment");

      expect(box).toHaveFocus();
      expect(infoToasts()).toEqual([]);
    });

    it("C explains that changes to Jira are off when there is no comment box", async () => {
      renderIssue("10042");
      await title("Checkout: address validation for DACH postcodes");

      await press("issue.comment");

      expect(infoToasts()).toEqual([WRITES_OFF]);
    });

    it("L opens the issue key form for the shown issue with its field focused", async () => {
      allowChanges();
      renderIssue("10042");
      await screen.findByRole("button", { name: "Link issue" });

      await press("issue.linkIssue");

      const field = await screen.findByRole("textbox", { name: "Issue key" });
      await waitFor(() => expect(field).toHaveFocus());
      expect(useStore.getState().issueForm).toEqual({ issueId: "10042", kind: "issueLink" });
    });

    it("⇧L opens the web link form for the shown issue with its field focused", async () => {
      allowChanges();
      renderIssue("10042");
      await screen.findByRole("button", { name: "Add web link" });

      await press("issue.addWebLink");

      const field = await screen.findByRole("textbox", { name: "Link address" });
      await waitFor(() => expect(field).toHaveFocus());
      expect(useStore.getState().issueForm).toEqual({ issueId: "10042", kind: "webLink" });
    });

    it.each([
      ["L", "issue.linkIssue", "linkIssues", "Link issue"],
      ["⇧L", "issue.addWebLink", "addWebLink", "Add web link"],
    ] as const)("%s explains that changes to Jira are off when %s is switched off, instead of opening a form", async (_key, id, off, chip) => {
      allowChanges([off]);
      renderIssue("10042");
      await screen.findByRole("button", { name: chip === "Link issue" ? "Add web link" : "Link issue" });

      await press(id);

      expect(infoToasts()).toEqual([WRITES_OFF]);
      expect(useStore.getState().issueForm).toBeNull();
    });

    it("L explains that changes to Jira are off while they are off", async () => {
      renderIssue("10042");
      await title("Checkout: address validation for DACH postcodes");

      await press("issue.linkIssue");

      expect(infoToasts()).toEqual([WRITES_OFF]);
      expect(useStore.getState().issueForm).toBeNull();
    });

    it("shows an error toast when M cannot mark the issue read", async () => {
      serve(issueDetail({ unread: true }));
      mocked.issuesMarkSeen.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      renderIssue("10042");
      await title("Checkout: address validation for DACH postcodes");

      await press("issue.markSeen");

      await waitFor(() => expect(shownToasts().map((t) => t.message)).toContain("Could not mark it read: Disk full"));
    });

    it("shows an error toast when M cannot mark the issue unread", async () => {
      mocked.issueMarkUnread.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      renderIssue("10042");
      await title("Checkout: address validation for DACH postcodes");

      await press("issue.markSeen");

      await waitFor(() => expect(shownToasts().map((t) => t.message)).toContain("Could not mark it unread: Disk full"));
    });

    it.each([
      ["↩", "Enter"],
      ["Space", " "],
    ])("leaves %s to the page, which has no command for it", async (_name, key) => {
      renderIssue("10042");
      await title("Checkout: address validation for DACH postcodes");

      const command = keyCommand(key);

      expect(command).toBeNull();
    });

    it("still resolves M to its command, so the page really has the issue keys", async () => {
      renderIssue("10042");
      await title("Checkout: address validation for DACH postcodes");

      const command = keyCommand("m");

      expect(command?.id).toBe("issue.markSeen");
    });

    it.each([
      ["d", "issue.changeStatus"],
      ["i", "issue.toggleMine"],
    ])("resolves %s to %s", async (key, id) => {
      renderIssue("10042");
      await title("Checkout: address validation for DACH postcodes");

      const command = keyCommand(key);

      expect(command?.id).toBe(id);
    });
  });

  describe("opening links in a new tab", () => {
    const children = { open: [relatedIssue({ id: "10052", key: "NW-1052", summary: "Saved addresses" })], done: [] };
    const link = { relation: "blocks", issue: relatedIssue() };

    beforeEach(() => {
      mocked.navTabNew.mockResolvedValue(tabbedNav([tab(1, ORIGIN), tab(5, ORIGIN)], 1));
    });

    it.each([
      ["a linked issue", "10042", async () => within(await screen.findByRole("region", { name: "Links" })).getByRole("button", { name: /NW-1051/ }), "10051"],
      ["a child issue", "10001", async () => screen.findByRole("button", { name: /NW-1052/ }), "10052"],
      ["the epic chip", "10042", async () => screen.findByRole("button", { name: "Checkout" }), "10001"],
    ] as const)("opens %s in a tab behind the shown one on ⌘-click and keeps the Issue view as it was", async (_name, id, find, opened) => {
      mocked.issueRelated.mockResolvedValue(related({ links: [link], children }));
      renderIssue(id);

      await metaClick(await find());

      await waitFor(() => expect(useStore.getState().parkedIssueViews).toEqual({ 5: { origin: ORIGIN, stack: [opened] } }));
      expect(mocked.navTabNew).toHaveBeenCalledWith(11, 101, false);
      expect(mocked.navTabActivate).not.toHaveBeenCalled();
      expect(stack()).toEqual([id]);
    });

    it("shows the new tab on ⇧⌘-click of a linked issue", async () => {
      mocked.issueRelated.mockResolvedValue(related({ links: [link] }));
      renderIssue();

      await metaShiftClick(within(await screen.findByRole("region", { name: "Links" })).getByRole("button", { name: /NW-1051/ }));

      await waitFor(() => expect(mocked.navTabActivate).toHaveBeenCalledWith(5));
      expect(stack()).toEqual(["10042"]);
    });

    it("opens the epic's issues as a list view in a tab behind the shown one on ⌘-click of Open as list view", async () => {
      mocked.issueRelated.mockResolvedValue(related({ children }));
      renderIssue("10001");

      await metaClick(await screen.findByRole("button", { name: "Open as list view" }));

      expect(mocked.navTabNew).toHaveBeenCalledWith(11, 101, false);
      expect(useStore.getState().narrowings[narrowingKey(11, 101)]).toMatchObject({ epic: "10001" });
      expect(stack()).toEqual(["10001"]);
    });

    it("shows the list view tab on ⇧⌘-click of Open as list view", async () => {
      mocked.issueRelated.mockResolvedValue(related({ children }));
      renderIssue("10001");

      await metaShiftClick(await screen.findByRole("button", { name: "Open as list view" }));

      expect(mocked.navTabNew).toHaveBeenCalledWith(11, 101, true);
      expect(stack()).toEqual(["10001"]);
    });

    it.each([
      ["Space", "Website relaunch", null],
      ["view", "List", 101],
    ] as const)("opens the %s crumb in a tab behind the shown one on ⌘-click and in a shown tab on ⇧⌘-click", async (_name, crumb, viewId) => {
      renderIssue();
      const button = await within(screen.getByRole("navigation", { name: "Breadcrumb" })).findByRole("button", { name: crumb });

      await metaClick(button);
      await metaShiftClick(button);

      expect(mocked.navTabNew.mock.calls).toEqual([
        [11, viewId, false],
        [11, viewId, true],
      ]);
      expect(mocked.navGo).not.toHaveBeenCalled();
      expect(stack()).toEqual(["10042"]);
    });
  });

  describe("renaming the title", () => {
    const heading = () => screen.getByRole("heading", { level: 1, name: "Checkout: address validation for DACH postcodes" });
    const box = () => screen.getByRole("textbox", { name: "Title of NW-1042" });
    const escape = () => keyCommand("Escape", false, document.activeElement);

    beforeEach(() => {
      emulateContentEditable();
      installCommands("main");
      mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: true }) }));
    });

    it("F2 makes the title editable", async () => {
      renderIssue("10042");
      await title("Checkout: address validation for DACH postcodes");

      await waitFor(async () => {
        await act(async () => void (await getPageCommand("issue.rename")?.run()));
        expect(box()).toBeInTheDocument();
      });
    });

    it("F2 only explains that changes are off while they are", async () => {
      mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: false }) }));
      renderIssue("10042");
      await title("Checkout: address validation for DACH postcodes");
      await waitFor(() => expect(mocked.getSettings).toHaveBeenCalled());

      await act(async () => void (await getPageCommand("issue.rename")?.run()));

      await waitFor(() => expect(shownToasts().map((t) => t.message)).toContain("Changes to Jira are off. Turn them on in Settings → Connection."));
      expect(screen.queryByRole("textbox", { name: /Title of NW-/ })).not.toBeInTheDocument();
    });

    it("Escape cancels the edit without leaving the Issue view", async () => {
      renderIssue("10042");
      await title("Checkout: address validation for DACH postcodes");
      await waitFor(() => {
        fireEvent.doubleClick(heading());
        expect(box()).toBeInTheDocument();
      });

      expect(escape()).toBeNull();
      fireEvent.keyDown(box(), { key: "Escape" });

      expect(heading()).toBeInTheDocument();
      expect(stack()).toEqual(["10042"]);
      expect(escape()?.id).toBe("issue.back");
    });
  });
});
