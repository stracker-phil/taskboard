import { QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { shownToasts } from "@burrow/ui";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { WebLinks } from "../issue/WebLinks";
import { createQueryClient } from "../queries/queryClient";
import { resetStore, useStore } from "../state/store";
import { behaviour, settings } from "../test/settings";
import { webLink } from "../test/webLinks";

const mocked = vi.mocked(api, true);

const allowChanges = (on = true) => mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: on }) }));
const toasts = () => shownToasts().map((t) => [t.kind, t.message]);
const openStoreForm = (issueId = "10042", kind: "issueLink" | "webLink" = "webLink") => act(() => useStore.getState().openIssueForm(issueId, kind));

function renderLinks(variant: "issue" | "peek" = "issue") {
  render(
    <QueryClientProvider client={createQueryClient()}>
      <WebLinks id="10042" variant={variant} />
    </QueryClientProvider>,
  );
}

const address = () => screen.findByRole("textbox", { name: "Link address" });
const submit = () => screen.getByRole("button", { name: "Add Link" });
const addressGone = () => waitFor(() => expect(screen.queryByRole("textbox", { name: "Link address" })).not.toBeInTheDocument());

async function openForm() {
  renderLinks();
  openStoreForm();
  return address();
}

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  allowChanges();
  mocked.issueWebLinks.mockResolvedValue([]);
  mocked.issueSyncWebLinks.mockResolvedValue(false);
  mocked.issueAddWebLink.mockResolvedValue({ done: "Added the link to NW-1042", reverse: null });
});

describe("Add web link", () => {
  describe("the Web links section", () => {
    it("is hidden in the Issue view when there are no links and the form is closed", async () => {
      renderLinks();
      await waitFor(() => expect(mocked.issueWebLinks).toHaveBeenCalled());
      await waitFor(() => expect(mocked.getSettings).toHaveBeenCalled());

      expect(screen.queryByRole("region", { name: "Web links" })).not.toBeInTheDocument();
    });

    it("shows the form under the heading when there are no links and the form is open", async () => {
      renderLinks();
      openStoreForm();

      expect(await address()).toBeInTheDocument();
      expect(screen.getByRole("region", { name: "Web links" })).toBeInTheDocument();
      expect(screen.getByRole("heading", { name: "Web links" })).toBeInTheDocument();
    });

    it("lists the links without a form while the form is closed", async () => {
      mocked.issueWebLinks.mockResolvedValue([webLink()]);
      renderLinks();

      expect(await screen.findByRole("button", { name: /Postcode guide/ })).toBeInTheDocument();
      expect(screen.queryByRole("textbox", { name: "Link address" })).not.toBeInTheDocument();
    });

    it("shows the form next to existing links when it is open", async () => {
      mocked.issueWebLinks.mockResolvedValue([webLink()]);
      renderLinks();
      openStoreForm();

      expect(await address()).toBeInTheDocument();
      expect(await screen.findByRole("button", { name: /Postcode guide/ })).toBeInTheDocument();
    });

    it("never shows the form in the peek, even when the store has it open", async () => {
      mocked.issueWebLinks.mockResolvedValue([webLink()]);
      renderLinks("peek");
      openStoreForm();

      expect(await screen.findByRole("button", { name: /Postcode guide/ })).toBeInTheDocument();
      expect(screen.queryByRole("textbox", { name: "Link address" })).not.toBeInTheDocument();
    });

    it("stays hidden in the peek without links, even when the store has the form open", async () => {
      renderLinks("peek");
      openStoreForm();
      await waitFor(() => expect(mocked.issueWebLinks).toHaveBeenCalled());

      expect(screen.queryByRole("region", { name: "Web links" })).not.toBeInTheDocument();
    });

    it("stays hidden without links while changes to Jira are off, even when the form is open", async () => {
      allowChanges(false);
      renderLinks();
      openStoreForm();
      await waitFor(() => expect(mocked.getSettings).toHaveBeenCalled());
      await waitFor(() => expect(mocked.issueWebLinks).toHaveBeenCalled());

      expect(screen.queryByRole("region", { name: "Web links" })).not.toBeInTheDocument();
      expect(screen.queryByRole("textbox", { name: "Link address" })).not.toBeInTheDocument();
    });

    it("lists the links without the form while adding links is switched off", async () => {
      mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: true, disabledChanges: ["addWebLink"] }) }));
      mocked.issueWebLinks.mockResolvedValue([webLink()]);
      renderLinks();
      openStoreForm();

      expect(await screen.findByRole("button", { name: /Postcode guide/ })).toBeInTheDocument();
      expect(screen.queryByRole("textbox", { name: "Link address" })).not.toBeInTheDocument();
    });

    it("shows the form while only another kind of change is switched off", async () => {
      mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: true, disabledChanges: ["comment"] }) }));
      renderLinks();
      openStoreForm();

      expect(await address()).toBeInTheDocument();
    });
  });

  describe("form", () => {
    it("opens from the store with the address field focused and a title field", async () => {
      const field = await openForm();

      await waitFor(() => expect(field).toHaveFocus());
      expect(screen.getByRole("textbox", { name: "Link title" })).toBeInTheDocument();
    });

    it.each([
      ["another issue", "10099", "webLink"],
      ["the issue link form", "10042", "issueLink"],
    ] as const)("stays closed when the store has opened %s", async (_name, issueId, kind) => {
      mocked.issueWebLinks.mockResolvedValue([webLink()]);
      renderLinks();
      openStoreForm(issueId, kind);
      await screen.findByRole("button", { name: /Postcode guide/ });

      expect(screen.queryByRole("textbox", { name: "Link address" })).not.toBeInTheDocument();
    });

    it("keeps Add Link disabled until the address has text beyond whitespace", async () => {
      const field = await openForm();
      expect(submit()).toBeDisabled();

      await userEvent.type(field, "   ");
      expect(submit()).toBeDisabled();

      await userEvent.type(field, "https://github.com/example/shop/pull/481");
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
    it("sends the trimmed address with a null title on Enter, confirms, and closes the form", async () => {
      const field = await openForm();

      await userEvent.type(field, "  https://github.com/example/shop/pull/481  {Enter}");

      expect(mocked.issueAddWebLink).toHaveBeenCalledWith("10042", "https://github.com/example/shop/pull/481", null);
      await waitFor(() => expect(toasts()).toEqual([["success", "Added the link to NW-1042"]]));
      await addressGone();
      expect(useStore.getState().issueForm).toBeNull();
    });

    it("sends the trimmed title when one is typed, using the Add Link button", async () => {
      const field = await openForm();

      await userEvent.type(field, "https://docs.example.com/postcodes");
      await userEvent.type(screen.getByRole("textbox", { name: "Link title" }), "  Postcode guide ");
      await userEvent.click(submit());

      expect(mocked.issueAddWebLink).toHaveBeenCalledWith("10042", "https://docs.example.com/postcodes", "Postcode guide");
    });

    it("starts with empty fields when the form is opened again after adding", async () => {
      const field = await openForm();
      await userEvent.type(field, "https://docs.example.com/postcodes{Enter}");
      await addressGone();

      openStoreForm();

      expect(await address()).toHaveValue("");
    });

    it("does not send when Enter is pressed with an empty address", async () => {
      const field = await openForm();

      await userEvent.type(field, "{Enter}");

      expect(mocked.issueAddWebLink).not.toHaveBeenCalled();
    });

    it("keeps the text and the form open and shows an error toast when adding fails", async () => {
      mocked.issueAddWebLink.mockRejectedValue({ kind: "auth", message: "No permission to link", code: null });
      const field = await openForm();

      await userEvent.type(field, "https://docs.example.com/postcodes{Enter}");

      await waitFor(() => expect(toasts()).toEqual([["error", "Could not add the link: No permission to link"]]));
      expect(screen.getByRole("textbox", { name: "Link address" })).toHaveValue("https://docs.example.com/postcodes");
      expect(field).toBeEnabled();
      expect(submit()).toBeEnabled();
      expect(useStore.getState().issueForm).toEqual({ issueId: "10042", kind: "webLink" });
    });
  });

  describe("closing", () => {
    it.each([
      ["Escape", async () => userEvent.keyboard("{Escape}")],
      ["Cancel", async () => userEvent.click(screen.getByRole("button", { name: "Cancel" }))],
    ])("closes without calling the API on %s", async (_name, close) => {
      const field = await openForm();
      await userEvent.type(field, "https://docs.example.com/postcodes");

      await close();

      await addressGone();
      expect(useStore.getState().issueForm).toBeNull();
      expect(mocked.issueAddWebLink).not.toHaveBeenCalled();
      expect(toasts()).toEqual([]);
    });

    it("clears the typed text when closed and opened again", async () => {
      const field = await openForm();
      await userEvent.type(field, "https://docs.example.com/postcodes");
      await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
      await addressGone();

      openStoreForm();

      expect(await address()).toHaveValue("");
    });
  });
});
