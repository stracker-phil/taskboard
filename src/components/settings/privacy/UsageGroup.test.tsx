import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../../test/apiMock")).createApiMock() }));

import { api } from "../../../api";
import { createQueryClient } from "../../../queries/queryClient";
import { resetStore } from "../../../state/store";
import { settings } from "../../../test/settings";
import { UsageGroup } from "./UsageGroup";

const mocked = vi.mocked(api, true);

function renderGroup() {
  render(
    <QueryClientProvider client={createQueryClient()}>
      <UsageGroup />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
});

describe("UsageGroup", () => {
  it("shows recording as on by default", async () => {
    mocked.getSettings.mockResolvedValue(settings());
    renderGroup();

    expect(await screen.findByRole("switch", { name: /Record usage/ })).toBeChecked();
  });

  it("shows recording as off when the setting is off", async () => {
    mocked.getSettings.mockResolvedValue(settings({ privacy: { recordUsage: false } }));
    renderGroup();

    expect(await screen.findByRole("switch", { name: /Record usage/ })).not.toBeChecked();
  });

  it("saves recording off when the switch is turned off", async () => {
    mocked.getSettings.mockResolvedValue(settings());
    renderGroup();

    await userEvent.click(await screen.findByRole("switch", { name: /Record usage/ }));

    expect(mocked.privacySet).toHaveBeenCalledWith({ recordUsage: false });
  });

  it("saves recording on when the switch is turned on", async () => {
    mocked.getSettings.mockResolvedValue(settings({ privacy: { recordUsage: false } }));
    renderGroup();

    await userEvent.click(await screen.findByRole("switch", { name: /Record usage/ }));

    expect(mocked.privacySet).toHaveBeenCalledWith({ recordUsage: true });
  });

  it("runs the usage log command from Show Usage Log", async () => {
    mocked.getSettings.mockResolvedValue(settings());
    renderGroup();

    await userEvent.click(await screen.findByRole("button", { name: "Show Usage Log" }));

    expect(mocked.runCommand).toHaveBeenCalledWith("app:usageLog");
  });
});
