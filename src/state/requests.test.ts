import { setUsageRecorder, shownToasts } from "@burrow/ui";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { fail, reportUncaught, showError } from "./requests";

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

describe.each([
  ["fail", fail],
  ["showError", showError],
])("%s and the app's log", (_name, report) => {
  it("writes the label and the kind, never the message", () => {
    report({ kind: "io", message: "Disk full", code: null }, "Could not save");

    expect(mocked.logError).toHaveBeenCalledWith("Could not save (io)");
    expect(JSON.stringify(mocked.logError.mock.calls)).not.toContain("Disk full");
  });
});

describe("reportUncaught", () => {
  const offline = { kind: "offline", message: "Jira cannot be reached", code: null };

  it("shows the message in an error toast and logs the kind without it", () => {
    reportUncaught(offline);

    expect(shownToasts()).toMatchObject([{ kind: "error", message: "Jira cannot be reached" }]);
    expect(mocked.logError).toHaveBeenCalledWith("Uncaught error (offline)");
    expect(JSON.stringify(mocked.logError.mock.calls)).not.toContain("Jira cannot be reached");
  });

  it("keeps the toast when the log cannot be written", async () => {
    mocked.logError.mockRejectedValueOnce({ kind: "io", message: "Disk full", code: null });

    reportUncaught(offline);
    await Promise.resolve();

    expect(shownToasts()).toMatchObject([{ kind: "error", message: "Jira cannot be reached" }]);
  });
});
