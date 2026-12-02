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

    it("sends the crash with its message to the log", () => {
      renderBroken();

      expect(mocked.logError).toHaveBeenCalledWith(expect.stringContaining("Board exploded"));
    });

    it("opens the log folder from the crash screen", async () => {
      renderBroken();

      await userEvent.click(screen.getByRole("button", { name: "Open Log Folder" }));

      expect(mocked.openLogFolder).toHaveBeenCalled();
    });
  });
});
