import { setUsageRecorder, shownToasts } from "@burrow/ui";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { fail } from "./requests";

const mocked = vi.mocked(api, true);

beforeEach(() => {
  vi.clearAllMocks();
  setUsageRecorder((event) => api.usageRecord(event));
});

afterEach(() => setUsageRecorder(null));

describe("fail", () => {
  it.each(["io", "offline", "auth", "not_found"])("records the %s kind of the error it shows", (kind) => {
    fail({ kind, message: "Disk full", code: null }, "Could not save");

    expect(mocked.usageRecord).toHaveBeenCalledWith({ event: "error", kind });
  });

  it("shows the failure with its reason and keeps the reason out of the usage log", () => {
    fail({ kind: "io", message: "Disk full", code: null }, "Could not save");

    expect(shownToasts()).toMatchObject([{ kind: "error", message: expect.stringContaining("Disk full") }]);
    expect(JSON.stringify(mocked.usageRecord.mock.calls)).not.toContain("Disk full");
  });
});
