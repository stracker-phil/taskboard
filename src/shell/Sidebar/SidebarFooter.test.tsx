import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { setMenuKeys } from "@burrow/ui";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { api } from "../../api";
import { resetStore } from "../../state/store";
import { SidebarFooter } from "./SidebarFooter";

const mocked = vi.mocked(api, true);

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
});

describe("SidebarFooter", () => {
  it("runs the app:settings command from the Settings button", async () => {
    render(<SidebarFooter />);

    await userEvent.click(screen.getByRole("button", { name: "Settings" }));

    expect(mocked.runCommand).toHaveBeenCalledWith("app:settings");
  });

  it("names the menu's key for Settings in the button's tooltip", () => {
    setMenuKeys({ "app:settings": "Mod+," });
    render(<SidebarFooter />);

    expect(screen.getByRole("button", { name: "Settings" })).toHaveAttribute("title", "Settings (⌘,)");
  });

  it("shows no key in the Settings tooltip when the menu has none", () => {
    render(<SidebarFooter />);

    expect(screen.getByRole("button", { name: "Settings" })).toHaveAttribute("title", "Settings");
  });

  it("no longer shows the sync state", () => {
    render(<SidebarFooter />);

    expect(screen.getAllByRole("button")).toHaveLength(1);
  });
});
