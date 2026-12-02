import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { shownToasts } from "@burrow/ui";
import { act } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { Toasts, toast } from "./Toasts";

const mocked = vi.mocked(api, true);

beforeEach(() => {
  vi.clearAllMocks();
});

describe("toast", () => {
  it("shows an error toast and sends its message to the log", () => {
    toast("error", "Could not reach example.com");

    expect(shownToasts()).toMatchObject([{ kind: "error", message: "Could not reach example.com" }]);
    expect(mocked.logError).toHaveBeenCalledWith("Could not reach example.com");
  });

  it.each(["success", "info"] as const)("shows a %s toast without logging it", (kind) => {
    toast(kind, "Saved the filter");

    expect(shownToasts()).toMatchObject([{ kind, message: "Saved the filter" }]);
    expect(mocked.logError).not.toHaveBeenCalled();
  });

  it("still shows an error toast when writing the log fails", () => {
    mocked.logError.mockRejectedValue({ kind: "io", message: "Disk full", code: null });

    toast("error", "Request failed");

    expect(shownToasts()).toMatchObject([{ kind: "error", message: "Request failed" }]);
  });

  it("passes the action on, and running it from the rendered toast calls it", async () => {
    const run = vi.fn();
    render(<Toasts />);

    act(() => {
      toast("success", "Moved to Done", { label: "Change back to To Do", run });
    });
    await userEvent.click(screen.getByRole("button", { name: "Change back to To Do" }));

    expect(run).toHaveBeenCalled();
  });
});
