import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { registerPageCommands, runPageCommand } from "@burrow/ui";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { AppWindow } from "./AppWindow";

const mocked = vi.mocked(api, true);

function Broken(): never {
  throw new Error("Board exploded");
}

let consoleError: ReturnType<typeof vi.spyOn>;

beforeEach(() => {
  vi.clearAllMocks();
  consoleError = vi.spyOn(console, "error").mockImplementation(() => {});
});

afterEach(() => {
  consoleError.mockRestore();
});

describe("AppWindow", () => {
  it("shows its page while nothing throws", () => {
    render(
      <AppWindow>
        <p>All fine</p>
      </AppWindow>,
    );

    expect(screen.getByText("All fine")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  describe("when the page crashes", () => {
    function renderBroken() {
      render(
        <AppWindow>
          <Broken />
        </AppWindow>,
      );
    }

    it("shows the crash screen with the error message and a way to try again", () => {
      renderBroken();

      expect(screen.getByRole("alert")).toHaveTextContent("Something went wrong");
      expect(screen.getByRole("alert")).toHaveTextContent("Board exploded");
      expect(screen.getByRole("button", { name: "Try again" })).toBeInTheDocument();
    });

    it("logs a UI crash with its component stack and without the error message", () => {
      renderBroken();

      expect(mocked.logError).toHaveBeenCalledWith(expect.stringMatching(/^UI crash\n[\s\S]*\bBroken\b/));
      expect(JSON.stringify(mocked.logError.mock.calls)).not.toContain("Board exploded");
    });

    it("keeps every line of a multi-line error message out of the log", () => {
      function BrokenWithDetails(): never {
        throw new Error(
          "Cannot draw the card\nDraft the launch plan\nReviewed by Sam Example\n  at the north office\nalex.morgan@example.com\n@sam",
        );
      }

      render(
        <AppWindow>
          <BrokenWithDetails />
        </AppWindow>,
      );

      expect(mocked.logError).toHaveBeenCalledWith(expect.stringContaining("BrokenWithDetails"));
      expect(JSON.stringify(mocked.logError.mock.calls)).not.toMatch(/Cannot draw|launch plan|Sam Example|north office|alex\.morgan@example\.com|@sam/);
    });

    it("opens the log folder from the crash screen", async () => {
      renderBroken();

      await userEvent.click(screen.getByRole("button", { name: "Open Log Folder" }));

      expect(mocked.openLogFolder).toHaveBeenCalled();
    });
  });

  describe("errors outside rendering", () => {
    it.each([
      [
        "throws",
        () => {
          throw new Error("Disk full");
        },
      ],
      ["returns a rejected promise", () => Promise.reject(new Error("Disk full"))],
    ])("shows an error toast for a page command that %s", async (_how, run) => {
      render(<AppWindow>Page</AppWindow>);
      registerPageCommands([{ id: "test.boom", title: "Boom", scope: "main", run }]);

      act(() => void runPageCommand("test.boom"));

      expect(await screen.findByText("Disk full")).toBeInTheDocument();
    });

    it("shows an error toast for a rejected promise nothing caught", async () => {
      render(<AppWindow>Page</AppWindow>);

      act(() => {
        window.dispatchEvent(Object.assign(new Event("unhandledrejection"), { reason: { kind: "io", message: "Network down", code: null } }));
      });

      expect(await screen.findByText("Network down")).toBeInTheDocument();
    });
  });
});
