import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../../test/apiMock")).createApiMock() }));

import { api, type FieldChoiceRow } from "../../../api";
import { createQueryClient } from "../../../queries/queryClient";
import { resetStore } from "../../../state/store";
import { fieldChoice } from "../../../test/spaces";
import { Toasts } from "@burrow/ui";
import { CustomFieldsPage } from "./CustomFieldsPage";

const mocked = vi.mocked(api, true);

const REVIEWER = fieldChoice();
const POINTS = fieldChoice({ id: "customfield_10072", name: "Story points", kind: "number", inList: true });
const SPRINT = fieldChoice({ id: "customfield_10073", name: "Release train", kind: "option", inDetail: true });

async function renderPage(rows: FieldChoiceRow[]) {
  mocked.fieldChoices.mockResolvedValue(rows);
  render(
    <QueryClientProvider client={createQueryClient()}>
      <CustomFieldsPage />
      <Toasts />
    </QueryClientProvider>,
  );
  if (rows.length === 0) await screen.findByText("Custom fields appear after the first sync.");
  else await screen.findByRole("searchbox", { name: "Search fields by name or id" });
}

const rowNames = () => screen.getAllByRole("rowheader").map((h) => h.textContent);

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
});

describe("CustomFieldsPage", () => {
  it("says custom fields appear after the first sync when there are none", async () => {
    await renderPage([]);

    expect(await screen.findByText("Custom fields appear after the first sync.")).toBeInTheDocument();
    expect(screen.queryByRole("searchbox", { name: "Search fields by name or id" })).not.toBeInTheDocument();
  });

  it("shows each field with its Jira type and a box per place, ticked as the app has it", async () => {
    await renderPage([REVIEWER, POINTS, SPRINT]);

    expect(await screen.findByRole("checkbox", { name: "Reviewer in the list" })).not.toBeChecked();
    expect(rowNames()).toEqual(["Revieweruser", "Story pointsnumber", "Release trainoption"]);
    expect(screen.getByRole("checkbox", { name: "Reviewer in the list" })).not.toBeChecked();
    expect(screen.getByRole("checkbox", { name: "Reviewer in the Issue view" })).not.toBeChecked();
    expect(screen.getByRole("checkbox", { name: "Story points in the list" })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: "Story points in the Issue view" })).not.toBeChecked();
    expect(screen.getByRole("checkbox", { name: "Release train in the Issue view" })).toBeChecked();
  });

  it.each([
    ["the list is unticked", "Story points in the list", false, false],
    ["the Issue view is ticked", "Story points in the Issue view", true, true],
  ])("when %s, it sends both places and shows the rows Rust returns", async (_case, name, inList, inDetail) => {
    mocked.fieldChoiceSet.mockResolvedValue([REVIEWER, { ...POINTS, inList, inDetail }]);
    await renderPage([REVIEWER, POINTS]);

    await userEvent.click(await screen.findByRole("checkbox", { name }));

    expect(mocked.fieldChoiceSet).toHaveBeenCalledWith("customfield_10072", inList, inDetail);
    await waitFor(() => expect(screen.getByRole<HTMLInputElement>("checkbox", { name }).checked).toBe(name.endsWith("view")));
  });

  it("keeps the rows in their order after a box is ticked", async () => {
    mocked.fieldChoiceSet.mockResolvedValue([REVIEWER, { ...POINTS, inDetail: true }, SPRINT]);
    await renderPage([REVIEWER, POINTS, SPRINT]);
    const toggle = await screen.findByRole("checkbox", { name: "Story points in the Issue view" });
    const before = rowNames();

    await userEvent.click(toggle);

    await waitFor(() => expect(screen.getByRole("checkbox", { name: "Story points in the Issue view" })).toBeChecked());
    expect(rowNames()).toEqual(before);
  });

  it("shows an error toast and leaves the box when the change fails", async () => {
    mocked.fieldChoiceSet.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
    await renderPage([REVIEWER]);

    await userEvent.click(await screen.findByRole("checkbox", { name: "Reviewer in the list" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("Could not change the custom field: Disk full");
    expect(screen.getByRole("checkbox", { name: "Reviewer in the list" })).not.toBeChecked();
  });

  it("shows a Field ID column with each field's Jira id", async () => {
    await renderPage([REVIEWER, POINTS]);

    expect((await screen.findAllByRole("columnheader")).map((h) => h.textContent)).toEqual(["Field", "Field ID", "List", "Detail"]);
    expect(await screen.findByRole("cell", { name: "customfield_10071" })).toBeInTheDocument();
    expect(screen.getByRole("cell", { name: "customfield_10072" })).toBeInTheDocument();
  });

  describe("search", () => {
    it("narrows the rows to the fields whose name contains the text, ignoring case", async () => {
      await renderPage([REVIEWER, POINTS, SPRINT]);
      await screen.findByRole("checkbox", { name: "Reviewer in the list" });

      await userEvent.type(screen.getByRole("searchbox", { name: "Search fields by name or id" }), "STORY");

      expect(rowNames()).toEqual(["Story pointsnumber"]);
    });

    it("finds a field by its id", async () => {
      await renderPage([REVIEWER, POINTS, SPRINT]);
      await screen.findByRole("checkbox", { name: "Reviewer in the list" });

      await userEvent.type(screen.getByRole("searchbox", { name: "Search fields by name or id" }), "10071");

      expect(rowNames()).toEqual(["Revieweruser"]);
    });

    it("still saves the right field from the narrowed rows", async () => {
      mocked.fieldChoiceSet.mockResolvedValue([REVIEWER, POINTS, SPRINT]);
      await renderPage([REVIEWER, POINTS, SPRINT]);
      await userEvent.type(await screen.findByRole("searchbox", { name: "Search fields by name or id" }), "release");

      await userEvent.click(screen.getByRole("checkbox", { name: "Release train in the list" }));

      expect(mocked.fieldChoiceSet).toHaveBeenCalledWith("customfield_10073", true, true);
    });

    it("says no field matches when nothing does", async () => {
      await renderPage([REVIEWER, POINTS]);

      await userEvent.type(await screen.findByRole("searchbox", { name: "Search fields by name or id" }), "zzz");

      expect(screen.getByText("No field matches “zzz”.")).toBeInTheDocument();
      expect(screen.queryByRole("table")).not.toBeInTheDocument();
    });
  });
});
