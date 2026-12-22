import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { ErrorBoundary } from "./ErrorBoundary";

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

describe("ErrorBoundary", () => {
  it("shows its children while nothing throws", () => {
    render(
      <ErrorBoundary>
        <p>All fine</p>
      </ErrorBoundary>,
    );

    expect(screen.getByText("All fine")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  describe("when a child throws", () => {
    function renderBroken() {
      render(
        <ErrorBoundary>
          <Broken />
        </ErrorBoundary>,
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
        <ErrorBoundary>
          <BrokenWithDetails />
        </ErrorBoundary>,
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
});
