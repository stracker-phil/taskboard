import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { recordCommand, recordUsage, runVia } from "./usage";

const mocked = vi.mocked(api, true);

beforeEach(() => {
  vi.clearAllMocks();
});

describe("recordCommand", () => {
  it("records a command as run by its key when nothing says otherwise", () => {
    recordCommand("view.next");

    expect(mocked.usageRecord).toHaveBeenCalledWith({ event: "command", id: "view.next", via: "key" });
  });

  it("records the origin of the surrounding runVia", () => {
    runVia("palette", () => recordCommand("view.next"));

    expect(mocked.usageRecord).toHaveBeenCalledWith({ event: "command", id: "view.next", via: "palette" });
  });

  it("records nothing inside runVia(null), where Rust recorded the command already", () => {
    runVia(null, () => recordCommand("view.next"));

    expect(mocked.usageRecord).not.toHaveBeenCalled();
  });

  it("returns to key after a runVia, even when its callback throws", () => {
    expect(() =>
      runVia("palette", () => {
        throw new Error("Boom");
      }),
    ).toThrow("Boom");

    recordCommand("view.next");

    expect(mocked.usageRecord).toHaveBeenCalledWith({ event: "command", id: "view.next", via: "key" });
  });

  it("returns what the callback returns", () => {
    expect(runVia("palette", () => 42)).toBe(42);
  });
});

describe("recordUsage", () => {
  it("hands the event to Rust as given", () => {
    recordUsage({ event: "error", kind: "io" });

    expect(mocked.usageRecord).toHaveBeenCalledWith({ event: "error", kind: "io" });
  });

  it("swallows a rejected record so the page never fails over its log", async () => {
    mocked.usageRecord.mockRejectedValue({ kind: "io", message: "Disk full", code: null });

    expect(() => recordUsage({ event: "view", route: "issue" })).not.toThrow();
    await Promise.resolve();
  });
});
