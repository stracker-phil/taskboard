import { QueryClientProvider } from "@tanstack/react-query";
import { render, waitFor } from "@testing-library/react";
import { settingsIndexProblems } from "@burrow/ui";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { api, type DiagnosticRow } from "../../api";
import { installCommands } from "../../commands";
import { createQueryClient } from "../../queries/queryClient";
import { resetStore } from "../../state/store";
import { connectionView } from "../../test/jira";
import { SETTINGS_PAGES } from "./pages";

const mocked = vi.mocked(api, true);

const diagnosticRow = (label: string): DiagnosticRow => ({ label, value: "Fine", tone: "info", command: null, commandLabel: null, copyText: null });
const diagnostics = () => ({ groups: ["Jira", "Sync", "This Mac", "Changes Sent to Jira"].map((title) => ({ title, rows: [diagnosticRow(`${title} detail`)] })) });

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  installCommands("settings");
  mocked.connectionGet.mockResolvedValue(connectionView({ tokenKind: "scoped", cloudId: "demo-cloud-1" }));
  mocked.diagnosticsGet.mockResolvedValue(diagnostics());
});

describe("Settings search index", () => {
  it.each(SETTINGS_PAGES.map((page) => [page.title, page] as const))("the %s page shows exactly the rows it lists", async (_title, page) => {
    const { container } = render(
      <QueryClientProvider client={createQueryClient()}>
        <page.component />
      </QueryClientProvider>,
    );

    await waitFor(() => expect(settingsIndexProblems(container, page.rows ?? [])).toEqual([]));
  });
});
