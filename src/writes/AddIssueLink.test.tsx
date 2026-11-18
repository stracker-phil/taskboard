import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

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
const toasts = () => useStore.getState().toasts.map((t) => [t.kind, t.message]);

const blocks: IssueLink = { relation: "blocks", issue: relatedIssue() };

function renderLinks(links: IssueLink[] = []) {
  render(
    <QueryClientProvider client={createQueryClient()}>
      <Links issueId="10042" links={links} onOpen={vi.fn()} />
    </QueryClientProvider>,
  );
}

const linkButton = () => screen.findByRole("button", { name: "Link issue" });
const keyField = () => screen.findByRole("textbox", { name: "Issue key" });
const submit = () => screen.getByRole("button", { name: "Add" });
const fieldGone = () => waitFor(() => expect(screen.queryByRole("textbox", { name: "Issue key" })).not.toBeInTheDocument());

async function openForm() {
  renderLinks();
  await userEvent.click(await linkButton());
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
    it("is hidden when there are no links and changes to Jira are off", async () => {
      allowChanges(false);
      renderLinks();
      await waitFor(() => expect(mocked.getSettings).toHaveBeenCalled());

      expect(screen.queryByRole("region", { name: "Links" })).not.toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Link issue" })).not.toBeInTheDocument();
    });

    it("is hidden when there are no links and linking issues is switched off", async () => {
      allowChanges(true, ["linkIssues"]);
      renderLinks();
      await waitFor(() => expect(mocked.getSettings).toHaveBeenCalled());

      expect(screen.queryByRole("region", { name: "Links" })).not.toBeInTheDocument();
    });

    it("shows only the Link issue button when there are no links and linking is allowed", async () => {
      renderLinks();

      expect(await linkButton()).toBeInTheDocument();
      expect(screen.getByRole("region", { name: "Links" })).toBeInTheDocument();
      expect(screen.queryByText("blocks")).not.toBeInTheDocument();
    });

    it("shows the links followed by the Link issue button when linking is allowed", async () => {
      renderLinks([blocks]);

      expect(await linkButton()).toBeInTheDocument();
      expect(screen.getByText("blocks")).toBeInTheDocument();
      expect(screen.getByText("NW-1051")).toBeInTheDocument();
    });

    it("lists the links without the button when changes to Jira are off", async () => {
      allowChanges(false);
      renderLinks([blocks]);
      await waitFor(() => expect(mocked.getSettings).toHaveBeenCalled());

      expect(screen.getByText("NW-1051")).toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Link issue" })).not.toBeInTheDocument();
    });
  });

  describe("form", () => {
    it("opens with the key field focused, the relation shown and Add disabled", async () => {
      const field = await openForm();

      expect(screen.getByRole("button", { name: "Link issue" })).toHaveAttribute("aria-expanded", "true");
      await waitFor(() => expect(field).toHaveFocus());
      expect(field).toHaveAttribute("placeholder", "NW-123");
      expect(screen.getByText("relates to")).toBeInTheDocument();
      expect(submit()).toBeDisabled();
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
      expect(screen.getByRole("button", { name: "Link issue" })).toHaveAttribute("aria-expanded", "false");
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
      const field = await openForm();
      await userEvent.type(field, "NW-1051{Enter}");
      await fieldGone();

      await userEvent.click(screen.getByRole("button", { name: "Link issue" }));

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
    });
  });

  describe("closing", () => {
    it.each([
      ["Escape", async () => userEvent.keyboard("{Escape}")],
      ["Cancel", async () => userEvent.click(screen.getByRole("button", { name: "Cancel" }))],
    ])("closes and clears the key without calling the API on %s", async (_name, close) => {
      const field = await openForm();
      await userEvent.type(field, "NW-1051");

      await close();

      await fieldGone();
      expect(mocked.issueAddIssueLink).not.toHaveBeenCalled();
      expect(toasts()).toEqual([]);
      await userEvent.click(screen.getByRole("button", { name: "Link issue" }));
      expect(await keyField()).toHaveValue("");
    });
  });
});
