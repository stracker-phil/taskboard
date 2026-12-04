import { render, screen } from "@testing-library/react";
import { QueryClientProvider } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useBindingLabel } from "@burrow/ui";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type MenuShortcut } from "../api";
import { createQueryClient } from "../queries/queryClient";
import { useMenuKeysInTooltips } from "./useMenuKeysInTooltips";

const mocked = vi.mocked(api, true);

const shortcut = (command: string, key: string | null): MenuShortcut => ({ menu: "App", label: command, command, defaultKey: key, key });

function Probe() {
  useMenuKeysInTooltips();
  return <p>{useBindingLabel("app:settings")}</p>;
}

const renderProbe = () =>
  render(
    <QueryClientProvider client={createQueryClient()}>
      <Probe />
    </QueryClientProvider>,
  );

beforeEach(() => {
  vi.clearAllMocks();
});

describe("useMenuKeysInTooltips", () => {
  it("lets a control show the key the menu gives its command once the keys have loaded", async () => {
    mocked.menuKeys.mockResolvedValue([shortcut("app:settings", "Mod+,")]);

    renderProbe();

    expect(await screen.findByText("⌘,")).toBeInTheDocument();
  });
});
