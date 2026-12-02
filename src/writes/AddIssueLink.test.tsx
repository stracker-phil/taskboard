import { QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { shownToasts } from "@burrow/ui";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type Capability, type IssueLink } from "../api";
import { Links } from "../issue/Related";
import { createQueryClient } from "../queries/queryClient";
import { resetStore, useStore } from "../state/store";
import { relatedIssue } from "../test/issues";
import { behaviour, settings } from "../test/settings";

const mocked = vi.mocked(api, true);

const allowChanges = (on = true, disabledChanges: Capability[] = []) =>
  mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: on, disabledChanges }) }));
const toasts = () => shownToasts().map((t) => [t.kind, t.message]);
const openStoreForm = (issueId = "10042", kind: "issueLink" | "webLink" = "issueLink") => act(() => useStore.getState().openIssueForm(issueId, kind));

const blocks: IssueLink = { relation: "blocks", issue: relatedIssue() };

function renderLinks(links: IssueLink[] = []) {
  render(
    <QueryClientProvider client={createQueryClient()}>
      <Links issueId="10042" issueKey="NW-1042" links={links} onOpen={vi.fn()} />
    </QueryClientProvider>,
  );
}

const keyField = () => screen.findByRole("textbox", { name: "Issue key" });
const submit = () => screen.getByRole("button", { name: "Add" });
const fieldGone = () => waitFor(() => expect(screen.queryByRole("textbox", { name: "Issue key" })).not.toBeInTheDocument());

async function openForm(links: IssueLink[] = []) {
  renderLinks(links);
  openStoreForm();
  return keyField();
}

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  allowChanges();
  mocked.issueAddIssueLink.mockResolvedValue({ done: "Linked NW-1042 to NW-1051", reverse: null });
});

describe("Link issue", () => {
  describe("the Links section", () => {
    it("is hidden when there are no links and the form is closed", async () => {
      renderLinks();
      await waitFor(() => expect(mocked.getSettings).toHaveBeenCalled());

      expect(screen.queryByRole("region", { name: "Links" })).not.toBeInTheDocument();
    });

    it("shows only the form when there are no links and the form is open", async () => {
      renderLinks();
      openStoreForm();

      expect(await keyField()).toBeInTheDocument();
      expect(screen.getByRole("region", { name: "Links" })).toBeInTheDocument();
      expect(screen.queryByText("blocks")).not.toBeInTheDocument();
    });

    it.each([
      ["changes to Jira are off", () => allowChanges(false)],
      ["linking issues is switched off", () => allowChanges(true, ["linkIssues"])],
    ])("stays hidden without links while the form is open when %s", async (_name, setup) => {
      setup();
      renderLinks();
      openStoreForm();
      await waitFor(() => expect(mocked.getSettings).toHaveBeenCalled());

      expect(screen.queryByRole("region", { name: "Links" })).not.toBeInTheDocument();
      expect(screen.queryByRole("textbox", { name: "Issue key" })).not.toBeInTheDocument();
    });

    it("lists the links without a form while the form is closed", async () => {
      renderLinks([blocks]);

      expect(await screen.findByText("NW-1051")).toBeInTheDocument();
      expect(screen.getByText("blocks")).toBeInTheDocument();
      expect(screen.queryByRole("textbox", { name: "Issue key" })).not.toBeInTheDocument();
    });

    it("shows the form under the links when it is open", async () => {
      await openForm([blocks]);

      expect(screen.getByText("NW-1051")).toBeInTheDocument();
    });

    it("lists the links without the form when changes to Jira are off", async () => {
      allowChanges(false);
      renderLinks([blocks]);
      openStoreForm();
      await waitFor(() => expect(mocked.getSettings).toHaveBeenCalled());

      expect(screen.getByText("NW-1051")).toBeInTheDocument();
      expect(screen.queryByRole("textbox", { name: "Issue key" })).not.toBeInTheDocument();
    });
  });

  describe("form", () => {
    it("opens from the store with the key field focused, the issue's own key as placeholder and Add disabled", async () => {
      const field = await openForm();

      await waitFor(() => expect(field).toHaveFocus());
      expect(field).toHaveAttribute("placeholder", "NW-1042");
      expect(screen.getByText("relates to")).toBeInTheDocument();
      expect(submit()).toBeDisabled();
    });

    it.each([
      ["another issue", "10099", "issueLink"],
      ["the web link form", "10042", "webLink"],
    ] as const)("stays closed when the store has opened %s", async (_name, issueId, kind) => {
      renderLinks([blocks]);
      openStoreForm(issueId, kind);
      await screen.findByText("NW-1051");

      expect(screen.queryByRole("textbox", { name: "Issue key" })).not.toBeInTheDocument();
    });

    it("keeps Add disabled for whitespace and enables it once a key is typed", async () => {
      const field = await openForm();

      await userEvent.type(field, "   ");
      expect(submit()).toBeDisabled();

      await userEvent.type(field, "NW-1051");
      expect(submit()).toBeEnabled();
    });

    it("keeps typed keys from reaching the page's shortcuts", async () => {
      const page = vi.fn();
      const field = await openForm();
      document.addEventListener("keydown", page);

      await userEvent.type(field, "j");

      document.removeEventListener("keydown", page);
      expect(page).not.toHaveBeenCalled();
    });
  });

  describe("adding", () => {
    it("sends the trimmed key on Enter, confirms, and closes the form", async () => {
      const field = await openForm();

      await userEvent.type(field, "  NW-1051  {Enter}");

      expect(mocked.issueAddIssueLink).toHaveBeenCalledWith("10042", "NW-1051");
      await waitFor(() => expect(toasts()).toEqual([["success", "Linked NW-1042 to NW-1051"]]));
      await fieldGone();
      expect(useStore.getState().issueForm).toBeNull();
    });

    it("sends the key when the Add button is clicked", async () => {
      const field = await openForm();

      await userEvent.type(field, "NW-1060");
      await userEvent.click(submit());

      expect(mocked.issueAddIssueLink).toHaveBeenCalledWith("10042", "NW-1060");
    });

    it("shows Linking… and a disabled field while the request is in flight", async () => {
      let finish: (v: { done: string; reverse: null }) => void = () => {};
      mocked.issueAddIssueLink.mockReturnValue(new Promise((resolve) => (finish = resolve)));
      const field = await openForm();

      await userEvent.type(field, "NW-1051{Enter}");

      expect(await screen.findByRole("button", { name: "Linking…" })).toBeDisabled();
      expect(field).toBeDisabled();
      finish({ done: "Linked NW-1042 to NW-1051", reverse: null });
      await fieldGone();
    });

    it("starts with an empty field when opened again after adding", async () => {
      const field = await openForm([blocks]);
      await userEvent.type(field, "NW-1051{Enter}");
      await fieldGone();

      openStoreForm();

      expect(await keyField()).toHaveValue("");
    });

    it("does not send when Enter is pressed with an empty key", async () => {
      const field = await openForm();

      await userEvent.type(field, "{Enter}");

      expect(mocked.issueAddIssueLink).not.toHaveBeenCalled();
    });

    it("keeps the form open with the typed key and shows an error toast when Jira refuses", async () => {
      mocked.issueAddIssueLink.mockRejectedValue({ kind: "auth", message: "No permission to link", code: null });
      const field = await openForm();

      await userEvent.type(field, "NW-1051{Enter}");

      await waitFor(() => expect(toasts()).toEqual([["error", "Could not link the issues: No permission to link"]]));
      expect(screen.getByRole("textbox", { name: "Issue key" })).toHaveValue("NW-1051");
      expect(field).toBeEnabled();
      expect(submit()).toBeEnabled();
      expect(useStore.getState().issueForm).toEqual({ issueId: "10042", kind: "issueLink" });
    });
  });

  describe("closing", () => {
    it.each([
      ["Escape", async () => userEvent.keyboard("{Escape}")],
      ["Cancel", async () => userEvent.click(screen.getByRole("button", { name: "Cancel" }))],
    ])("closes and clears the key without calling the API on %s", async (_name, close) => {
      const field = await openForm([blocks]);
      await userEvent.type(field, "NW-1051");

      await close();

      await fieldGone();
      expect(useStore.getState().issueForm).toBeNull();
      expect(mocked.issueAddIssueLink).not.toHaveBeenCalled();
      expect(toasts()).toEqual([]);
      openStoreForm();
      expect(await keyField()).toHaveValue("");
    });
  });
});
