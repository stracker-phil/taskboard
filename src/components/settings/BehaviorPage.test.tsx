import { QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { shownToasts } from "@burrow/ui";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { api, type Behaviour, type PinDuration } from "../../api";
import { createQueryClient } from "../../queries/queryClient";
import { resetStore } from "../../state/store";
import { behaviour, settings } from "../../test/settings";
import { BehaviorPage } from "./BehaviorPage";

const mocked = vi.mocked(api, true);

async function renderPage(current: Behaviour = behaviour()) {
  mocked.getSettings.mockResolvedValue(settings({ behaviour: current }));
  render(
    <QueryClientProvider client={createQueryClient()}>
      <BehaviorPage />
    </QueryClientProvider>,
  );
  return screen.findByLabelText("Count an issue as read after");
}

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  mocked.getSettings.mockResolvedValue(settings());
  mocked.behaviourSet.mockImplementation(async (b) => settings({ behaviour: b }));
});

describe("BehaviorPage", () => {
  describe("Behavior", () => {
    it("shows the seconds before an issue counts as read", async () => {
      const field = await renderPage(behaviour({ seenAfterSeconds: 4 }));

      expect(field).toHaveValue(4);
      expect(screen.getByText("seconds")).toBeInTheDocument();
    });

    it("sends the new delay with the current pin default when it is committed", async () => {
      const field = await renderPage(behaviour({ pinDefault: "week" }));

      await userEvent.clear(field);
      await userEvent.type(field, "5{Enter}");

      expect(mocked.behaviourSet).toHaveBeenCalledWith(behaviour({ seenAfterSeconds: 5, pinDefault: "week" }));
    });

    it("commits on blur but not on Enter while an input method is composing text", async () => {
      const field = await renderPage();
      await userEvent.clear(field);
      await userEvent.type(field, "5");

      fireEvent.keyDown(field, { key: "Enter", isComposing: true });
      expect(mocked.behaviourSet).not.toHaveBeenCalled();

      await userEvent.tab();
      expect(mocked.behaviourSet).toHaveBeenCalledWith(behaviour({ seenAfterSeconds: 5 }));
    });

    it("accepts 0 to count an issue as read at once", async () => {
      const field = await renderPage();

      await userEvent.clear(field);
      await userEvent.type(field, "0{Enter}");

      expect(mocked.behaviourSet).toHaveBeenCalledWith(behaviour({ seenAfterSeconds: 0 }));
    });

    it.each(["11", "-1", "1.5"])("does not send %s and keeps it in the field with the allowed range under it", async (typed) => {
      const field = await renderPage();

      await userEvent.clear(field);
      await userEvent.type(field, `${typed}{Enter}`);

      expect(mocked.behaviourSet).not.toHaveBeenCalled();
      expect(field).toHaveValue(Number(typed));
      expect(screen.getByRole("alert")).toHaveTextContent("Enter a whole number from 0 to 10.");
    });

    it("restores the saved delay and drops the message on Escape", async () => {
      const field = await renderPage();
      await userEvent.clear(field);
      await userEvent.type(field, "11{Enter}");

      await userEvent.keyboard("{Escape}");

      expect(field).toHaveValue(2);
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
      expect(mocked.behaviourSet).not.toHaveBeenCalled();
    });

    it("offers Today, 2 days, 1 week and Until removed with the saved one pressed", async () => {
      await renderPage(behaviour({ pinDefault: "week" }));

      const group = screen.getByRole("radiogroup", { name: "Bookmark for" });
      expect(within(group).getAllByRole("radio").map((b) => b.textContent)).toEqual(["Today", "2 days", "1 week", "Until removed"]);
      expect(within(group).getByRole("radio", { checked: true })).toHaveTextContent("1 week");
    });

    it.each<[string, PinDuration]>([
      ["Today", "today"],
      ["2 days", "twoDays"],
      ["1 week", "week"],
    ])("sends %s as the pin default together with the current delay", async (label, pinDefault) => {
      await renderPage(behaviour({ seenAfterSeconds: 7 }));

      await userEvent.click(within(screen.getByRole("radiogroup", { name: "Bookmark for" })).getByRole("radio", { name: label }));

      expect(mocked.behaviourSet).toHaveBeenCalledWith(behaviour({ seenAfterSeconds: 7, pinDefault }));
    });

    it("describes the delay as counting in the preview or the Issue view", async () => {
      await renderPage();

      expect(screen.getByText("How long it stays open in the preview or the Issue view; 0 marks it at once.")).toBeInTheDocument();
    });

    it("offers Preview and Full view with the saved one pressed", async () => {
      await renderPage(behaviour({ openIssuesIn: "full" }));

      const group = screen.getByRole("radiogroup", { name: "Open issues in" });
      expect(within(group).getAllByRole("radio").map((b) => b.textContent)).toEqual(["Preview", "Full view"]);
      expect(within(group).getByRole("radio", { checked: true })).toHaveTextContent("Full view");
    });

    it("sends the chosen way to open issues together with the current delay and pin default", async () => {
      await renderPage(behaviour({ seenAfterSeconds: 7, pinDefault: "week" }));

      await userEvent.click(within(screen.getByRole("radiogroup", { name: "Open issues in" })).getByRole("radio", { name: "Full view" }));

      expect(mocked.behaviourSet).toHaveBeenCalledWith(behaviour({ seenAfterSeconds: 7, pinDefault: "week", openIssuesIn: "full" }));
    });

    it("shows an error toast when the setting cannot be saved", async () => {
      mocked.behaviourSet.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      await renderPage();

      await userEvent.click(within(screen.getByRole("radiogroup", { name: "Bookmark for" })).getByRole("radio", { name: "Today" }));

      await waitFor(() => expect(shownToasts().map((t) => t.message)).toContain("Could not save the setting: Disk full"));
    });
  });
});
