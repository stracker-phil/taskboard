import { render, renderHook } from "@testing-library/react";
import { useOverlay } from "@burrow/ui";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { useRecordedOverlays, useRecordedView } from "./useUsage";

const mocked = vi.mocked(api, true);

beforeEach(() => {
  vi.clearAllMocks();
});

describe("useRecordedView", () => {
  it("records the route when it is shown", () => {
    renderHook(() => useRecordedView("list/board"));

    expect(mocked.usageRecord).toHaveBeenCalledWith({ event: "view", route: "list/board" });
  });

  it("records again when the route changes, and not for a re-render of the same route", () => {
    const view = renderHook(({ route }) => useRecordedView(route), { initialProps: { route: "list/board" } });

    view.rerender({ route: "list/board" });
    view.rerender({ route: "issue" });

    expect(mocked.usageRecord.mock.calls.map(([event]) => event)).toEqual([
      { event: "view", route: "list/board" },
      { event: "view", route: "issue" },
    ]);
  });

  it("records nothing for a null route", () => {
    renderHook(() => useRecordedView(null));

    expect(mocked.usageRecord).not.toHaveBeenCalled();
  });
});

describe("useRecordedOverlays", () => {
  function Sheet() {
    useOverlay("sheet");
    return null;
  }

  function Page({ open }: { open: boolean }) {
    useRecordedOverlays();
    return open ? <Sheet /> : null;
  }

  it("records a sheet opening and then closing, with its kind", () => {
    const page = render(<Page open={false} />);
    expect(mocked.usageRecord).not.toHaveBeenCalled();

    page.rerender(<Page open />);
    page.rerender(<Page open={false} />);

    expect(mocked.usageRecord.mock.calls.map(([event]) => event)).toEqual([
      { event: "overlay", kind: "sheet", action: "open" },
      { event: "overlay", kind: "sheet", action: "close" },
    ]);
  });
});
