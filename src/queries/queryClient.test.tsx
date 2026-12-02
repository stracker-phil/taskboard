import { QueryClientProvider, useQuery } from "@tanstack/react-query";
import { renderHook, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { shownToasts } from "@burrow/ui";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { resetStore } from "../state/store";
import { useIssue } from "./issues";
import { createQueryClient } from "./queryClient";
import { useSidebar } from "./sidebar";
import { useViewBoard, useViewRows } from "./views";

const mocked = vi.mocked(api, true);
const DISK_FULL = { kind: "db", message: "Disk full", code: null };

function wrapper({ children }: { children: ReactNode }) {
  const client = createQueryClient();
  return <QueryClientProvider client={client}>{children}</QueryClientProvider>;
}

const toasts = () => shownToasts().map((t) => t.message);

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
});

describe("createQueryClient", () => {
  it("shows an error toast with the reason when a view's rows fail to load", async () => {
    mocked.viewRows.mockRejectedValue(DISK_FULL);

    renderHook(() => useViewRows(1, 2), { wrapper });

    await waitFor(() => expect(toasts()).toContain("Could not load this view: Disk full"));
  });

  it("shows an error toast with the reason when a Board view fails to load", async () => {
    mocked.viewBoard.mockRejectedValue(DISK_FULL);

    renderHook(() => useViewBoard(1, 2), { wrapper });

    await waitFor(() => expect(toasts()).toContain("Could not load this view: Disk full"));
  });

  it("shows a generic error toast with the reason when a plain query fails", async () => {
    mocked.filterOptions.mockRejectedValue(DISK_FULL);

    renderHook(() => useQuery({ queryKey: ["plain"], queryFn: () => api.filterOptions(1) }), { wrapper });

    await waitFor(() => expect(toasts()).toContain("Could not load: Disk full"));
  });

  it("shows no toast when a quiet query fails", async () => {
    mocked.filterOptions.mockRejectedValue(DISK_FULL);

    const { result } = renderHook(
      () => useQuery({ queryKey: ["quiet"], queryFn: () => api.filterOptions(1), meta: { quiet: true } }),
      { wrapper },
    );

    await waitFor(() => expect(result.current.isError).toBe(true));
    expect(toasts()).toEqual([]);
  });

  it("shows no toast when an issue fails to load, since the issue view shows it missing itself", async () => {
    mocked.issueGet.mockRejectedValue(DISK_FULL);

    const { result } = renderHook(() => useIssue("10001"), { wrapper });

    await waitFor(() => expect(result.current.isError).toBe(true));
    expect(toasts()).toEqual([]);
  });

  it("shows an error toast with the reason when the sidebar fails to load", async () => {
    mocked.sidebarTree.mockRejectedValue(DISK_FULL);

    renderHook(() => useSidebar(), { wrapper });

    await waitFor(() => expect(toasts()).toContain("Could not load the sidebar: Disk full"));
  });
});
