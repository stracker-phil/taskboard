import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClientProvider } from "@tanstack/react-query";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { createQueryClient } from "../queries/queryClient";
import { resetStore, useStore } from "../state/store";
import { connectionView } from "../test/jira";
import { metaClick, metaShiftClick } from "../test/modifierClick";
import { nav, tab, tabbedNav } from "../test/nav";
import { JiraHtml } from "./JiraHtml";

const mocked = vi.mocked(api, true);

const IMAGE_HTML = '<p>See <img data-attachment-id="501" alt="Checkout screenshot" width="640" height="360"></p>';
const IMAGE_URL = "inline-image://localhost/issue-7/501";

function renderHtml(html: string) {
  render(
    <QueryClientProvider client={createQueryClient()}>
      <JiraHtml html={html} issueId="issue-7" />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  mocked.connectionGet.mockResolvedValue(connectionView({ siteUrl: "https://example.atlassian.net/" }));
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("JiraHtml", () => {
  it("renders the sanitized markup without its scripts", () => {
    renderHtml('<p>Hello <strong>team</strong></p><script>alert(1)</script>');

    expect(screen.getByText("team").tagName).toBe("STRONG");
    expect(document.querySelector("script")).toBeNull();
  });

  it("opens a clicked link in the browser instead of navigating", async () => {
    renderHtml('<p><a href="https://example.com/spec">Spec</a></p>');

    const event = new MouseEvent("click", { bubbles: true, cancelable: true });
    screen.getByRole("link", { name: "Spec" }).dispatchEvent(event);

    expect(event.defaultPrevented).toBe(true);
    await vi.waitFor(() => expect(mocked.openUrl).toHaveBeenCalledWith("https://example.com/spec"));
  });

  it("opens a relative link on the Jira site once the connection is known", async () => {
    renderHtml('<a href="/browse/NW-1">NW-1</a>');

    await vi.waitFor(() => expect(screen.getByRole("link", { name: "NW-1" })).toHaveAttribute("href", "https://example.atlassian.net/browse/NW-1"));
    await userEvent.click(screen.getByRole("link", { name: "NW-1" }));

    await vi.waitFor(() => expect(mocked.openUrl).toHaveBeenCalledWith("https://example.atlassian.net/browse/NW-1"));
  });

  describe("a link to an issue Taskboard holds", () => {
    const HREF = "https://example.atlassian.net/browse/NW-42";
    const LINK = `<p><a href="${HREF}">NW-42</a></p>`;

    beforeEach(() => {
      resetStore();
      mocked.issueAtLink.mockResolvedValue("10042");
      mocked.navCurrent.mockResolvedValue(nav({ listId: 11, viewId: 101 }));
    });

    it("asks the core about the clicked address", async () => {
      renderHtml(LINK);

      await userEvent.click(screen.getByRole("link", { name: "NW-42" }));

      expect(mocked.issueAtLink).toHaveBeenCalledWith(HREF);
    });

    it("opens it on top of the shown issue, keeping that one below, and not in the browser", async () => {
      useStore.getState().openIssue("10001", { listId: 11, viewId: 101 });
      renderHtml(LINK);

      await userEvent.click(screen.getByRole("link", { name: "NW-42" }));

      await vi.waitFor(() => expect(useStore.getState().issueView?.stack).toEqual(["10001", "10042"]));
      expect(mocked.openUrl).not.toHaveBeenCalled();
    });

    it("opens the Issue view over the current view when none is open", async () => {
      renderHtml(LINK);
      await vi.waitFor(() => expect(mocked.navCurrent).toHaveBeenCalled());
      await userEvent.click(screen.getByRole("link", { name: "NW-42" }));

      await vi.waitFor(() => expect(useStore.getState().issueView).toEqual({ origin: { listId: 11, viewId: 101 }, stack: ["10042"] }));
      expect(mocked.openUrl).not.toHaveBeenCalled();
    });

    it.each([
      ["⌘-click", metaClick, false],
      ["⇧⌘-click", metaShiftClick, true],
    ])("opens it in a new tab at the shown issue's origin on %s, the tab shown only for ⇧⌘", async (_name, click, shown) => {
      const origin = { listId: 12, viewId: 102 };
      mocked.navTabNew.mockResolvedValue(tabbedNav([tab(1, origin), tab(5, origin)], 1));
      useStore.getState().openIssue("10001", origin);
      renderHtml(LINK);

      await click(screen.getByRole("link", { name: "NW-42" }));

      await vi.waitFor(() => expect(useStore.getState().parkedIssueViews).toEqual({ 5: { origin, stack: ["10042"] } }));
      expect(mocked.navTabNew).toHaveBeenCalledWith(12, 102, false);
      expect(mocked.navTabActivate).toHaveBeenCalledTimes(shown ? 1 : 0);
      expect(useStore.getState().issueView?.stack).toEqual(["10001"]);
    });

    it("opens the address in the browser when the core finds no such issue", async () => {
      mocked.issueAtLink.mockResolvedValue(null);
      renderHtml(LINK);

      await userEvent.click(screen.getByRole("link", { name: "NW-42" }));

      await vi.waitFor(() => expect(mocked.openUrl).toHaveBeenCalledWith(HREF));
      expect(useStore.getState().issueView).toBeNull();
    });
  });

  it("does nothing when a link without an address is clicked", async () => {
    renderHtml('<a href="javascript:alert(1)">Bad</a>');

    await userEvent.click(screen.getByText("Bad"));

    expect(mocked.openUrl).not.toHaveBeenCalled();
  });

  it("does nothing when plain text is clicked", async () => {
    renderHtml('<p>Just text <a href="https://example.com/x">link</a></p>');

    await userEvent.click(screen.getByText("Just text", { exact: false }));

    expect(mocked.openUrl).not.toHaveBeenCalled();
  });

  describe("code blocks", () => {
    it.each([
      ["alone", "<pre>npm run build</pre>"],
      ["next to an inline image", `${IMAGE_HTML}<pre>npm run build</pre>`],
    ])("scroll sideways as a scroller when the HTML holds one %s", (_case, html) => {
      renderHtml(html);

      const pre = screen.getByText("npm run build");
      expect(pre.tagName).toBe("PRE");
      expect(pre).toHaveClass("scroller");
    });
  });

  describe("tables", () => {
    const TABLE = (cell: string) =>
      `<table><thead><tr><th>Region</th><th>Owner</th></tr></thead><tbody><tr><td>${cell}</td><td>Ada</td></tr></tbody></table>`;

    it("renders a table inside a box that scrolls sideways, with its header and body cells intact", () => {
      renderHtml(TABLE("North"));

      const table = screen.getByRole("table");
      expect(table.parentElement).toHaveClass("scroller--x");
      expect(screen.getByRole("columnheader", { name: "Region" })).toBeInTheDocument();
      expect(screen.getByRole("columnheader", { name: "Owner" })).toBeInTheDocument();
      expect(screen.getByRole("cell", { name: "North" })).toBeInTheDocument();
      expect(screen.getByRole("cell", { name: "Ada" })).toBeInTheDocument();
    });

    it("wraps each of two tables in its own scroll box", () => {
      renderHtml(`${TABLE("North")}<p>Between</p>${TABLE("South")}`);

      const tables = screen.getAllByRole("table");
      expect(tables).toHaveLength(2);
      for (const table of tables) expect(table.parentElement).toHaveClass("scroller--x");
      expect(tables[0].parentElement).not.toBe(tables[1].parentElement);
      expect(tables[0]).toHaveTextContent("North");
      expect(tables[1]).toHaveTextContent("South");
    });
  });

  describe("inline images", () => {
    it("points the image at the app scheme for the issue and attachment, named by its alt text", () => {
      renderHtml(IMAGE_HTML);

      expect(screen.getByAltText("Checkout screenshot")).toHaveAttribute("src", IMAGE_URL);
    });

    it("keeps the image busy and its button disabled until the image has loaded", () => {
      renderHtml(IMAGE_HTML);

      expect(screen.getByAltText("Checkout screenshot")).toHaveAttribute("aria-busy", "true");
      expect(screen.getByRole("button")).toBeDisabled();
    });

    it("enables the image button once the image has loaded", () => {
      renderHtml(IMAGE_HTML);

      fireEvent.load(screen.getByAltText("Checkout screenshot"));

      expect(screen.getByRole("button", { name: "Checkout screenshot" })).toBeEnabled();
      expect(screen.getByAltText("Checkout screenshot")).not.toHaveAttribute("aria-busy");
    });

    it("falls back to a chip when the image fails to load", () => {
      renderHtml(IMAGE_HTML);

      fireEvent.error(screen.getByAltText("Checkout screenshot"));

      expect(screen.getByText("Attachment · Checkout screenshot")).toBeInTheDocument();
      expect(screen.queryByAltText("Checkout screenshot")).toBeNull();
    });

    it("opens Quick Look for the attachment when the loaded image is clicked", async () => {
      renderHtml(IMAGE_HTML);
      fireEvent.load(screen.getByAltText("Checkout screenshot"));

      await userEvent.click(screen.getByRole("button", { name: "Checkout screenshot" }));

      expect(mocked.attachmentPreview).toHaveBeenCalledWith("issue-7", "501");
    });

    describe("lazy loading", () => {
      let report: (isIntersecting: boolean) => void;

      beforeEach(() => {
        class FakeObserver {
          constructor(callback: (entries: { isIntersecting: boolean }[]) => void) {
            report = (isIntersecting) => callback([{ isIntersecting }]);
          }
          observe() {}
          disconnect() {}
        }
        vi.stubGlobal("IntersectionObserver", FakeObserver);
      });

      it("holds the place with a busy box and loads the image only once it has scrolled into view", () => {
        renderHtml(IMAGE_HTML);

        act(() => report(false));
        expect(screen.getByRole("img", { name: "Checkout screenshot" })).toHaveAttribute("aria-busy", "true");
        expect(screen.queryByRole("button")).toBeNull();

        act(() => report(true));

        expect(screen.getByAltText("Checkout screenshot")).toHaveAttribute("src", IMAGE_URL);
      });
    });
  });
});
