import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { rememberedAppearance } from "@burrow/ui";

vi.mock("./api", async (orig) => ({ ...(await orig<object>()), api: (await import("./test/apiMock")).createApiMock() }));

import App from "./App";
import { api, type Accent } from "./api";
import { installCommands } from "./commands";
import { queryClient } from "./queries/queryClient";
import { resetStore } from "./state/store";
import { emitEvent } from "./test/apiMock";
import { nav } from "./test/nav";
import { settings } from "./test/settings";
import { sidebarTree, space } from "./test/spaces";

const mocked = vi.mocked(api, true);

async function renderApp() {
  render(<App />);
  await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith("toggle_sidebar", expect.any(Function)));
}

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  queryClient.clear();
  installCommands("main");
});

describe("App", () => {
  it("shows the sidebar beside the content panel with the Jira placeholder", async () => {
    await renderApp();

    expect(screen.getByRole("complementary", { name: "Sidebar" })).toBeInTheDocument();
    expect(await screen.findByText("Connect Jira in Settings")).toBeInTheDocument();
    expect(screen.getByRole("main")).toContainElement(screen.getByText("Connect Jira in Settings"));
  });

  describe("sidebar", () => {
    it("hides on the toggle_sidebar event and shows again on the next one, saving each state", async () => {
      await renderApp();

      act(() => emitEvent(api, "toggle_sidebar", null));
      expect(screen.queryByRole("complementary", { name: "Sidebar" })).not.toBeInTheDocument();
      expect(mocked.setUiState).toHaveBeenLastCalledWith({ sidebarHidden: true, activityWidth: null, activityFilter: "all", recentSearches: [] });
      expect(await screen.findByText("Connect Jira in Settings")).toBeInTheDocument();

      act(() => emitEvent(api, "toggle_sidebar", null));
      expect(screen.getByRole("complementary", { name: "Sidebar" })).toBeInTheDocument();
      expect(mocked.setUiState).toHaveBeenLastCalledWith({ sidebarHidden: false, activityWidth: null, activityFilter: "all", recentSearches: [] });
    });

    it("starts hidden when the saved layout has the sidebar hidden", async () => {
      mocked.getUiState.mockResolvedValue({ sidebarHidden: true, activityWidth: null, activityFilter: "all", recentSearches: [] });

      await renderApp();

      await waitFor(() => expect(screen.queryByRole("complementary", { name: "Sidebar" })).not.toBeInTheDocument());
      expect(screen.getByRole("main")).toBeInTheDocument();
    });

    it("runs the view:toggleSidebar bus command on ⌘\\", async () => {
      await renderApp();

      await userEvent.keyboard("{Meta>}\\{/Meta}");

      expect(mocked.runCommand).toHaveBeenCalledWith("view:toggleSidebar");
    });
  });

  describe("appearance", () => {
    afterEach(() => {
      delete document.documentElement.dataset.scheme;
      delete document.documentElement.dataset.accent;
    });

    const showSpace = (accent: Accent | null) => {
      mocked.sidebarTree.mockResolvedValue(sidebarTree([space({ accent })]));
      mocked.navCurrent.mockResolvedValue(nav({ listId: 11, viewId: 1 }));
    };

    it("applies the scheme of the Appearance setting", async () => {
      mocked.getSettings.mockResolvedValue(settings({ appearance: "dark" }));

      await renderApp();

      await waitFor(() => expect(document.documentElement).toHaveAttribute("data-scheme", "dark"));
    });

    it("applies the app's accent", async () => {
      mocked.getSettings.mockResolvedValue(settings({ accent: "purple" }));

      await renderApp();

      await waitFor(() => expect(document.documentElement).toHaveAttribute("data-accent", "purple"));
    });

    it("prefers the accent of the shown Space over the app's", async () => {
      mocked.getSettings.mockResolvedValue(settings({ accent: "purple" }));
      showSpace("teal");

      await renderApp();

      await waitFor(() => expect(document.documentElement).toHaveAttribute("data-accent", "teal"));
    });

    it("keeps the app's accent while the shown Space has none", async () => {
      mocked.getSettings.mockResolvedValue(settings({ accent: "purple" }));
      showSpace(null);

      await renderApp();

      await waitFor(() => expect(mocked.navCurrent).toHaveBeenCalled());
      await waitFor(() => expect(document.documentElement).toHaveAttribute("data-accent", "purple"));
    });

    it("remembers the app's accent for the next window while showing a Space's own, also after the setting changes", async () => {
      localStorage.clear();
      mocked.getSettings.mockResolvedValue(settings({ accent: "purple" }));
      showSpace("teal");
      await renderApp();
      await waitFor(() => expect(document.documentElement).toHaveAttribute("data-accent", "teal"));
      expect(rememberedAppearance()?.accent).toBe("purple");

      await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith("settings_changed", expect.any(Function)));
      mocked.getSettings.mockResolvedValue(settings({ accent: "blue" }));
      act(() => emitEvent(api, "settings_changed", settings({ accent: "blue" })));

      await waitFor(() => expect(rememberedAppearance()?.accent).toBe("blue"));
      expect(document.documentElement).toHaveAttribute("data-accent", "teal");
    });
  });

  describe("bookmarks bar", () => {
    it("runs the view:toggleBookmarksBar bus command on ⇧⌘B", async () => {
      await renderApp();

      await userEvent.keyboard("{Meta>}{Shift>}b{/Shift}{/Meta}");

      expect(mocked.runCommand).toHaveBeenCalledWith("view:toggleBookmarksBar");
    });
  });
});
