import { act, render, renderHook, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { installPageKeys, isMenuOpen, MenuHost, openMenu, registerPageCommands, setUsageRecorder, shownToasts, useOverlay } from "@burrow/ui";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type LaunchEvent } from "../api";
import { installCommands } from "../commands";
import { usePageAction } from "../commands/pageActions";
import { emitEvent } from "../test/apiMock";
import { nav } from "../test/nav";
import { view } from "../test/views";
import { narrowingKey } from "./slices/narrowing";
import { resetStore, useStore } from "./store";
import { useAppEvents } from "./useAppEvents";

const mocked = vi.mocked(api, true);

async function mountEvents() {
  const view = renderHook(() => useAppEvents());
  await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith("page_command", expect.any(Function)));
  return view;
}

const pageCommand = (id: string) => act(() => emitEvent(api, "page_command", id));

beforeEach(() => {
  vi.clearAllMocks();
  setUsageRecorder((event) => api.usageRecord(event));
  resetStore();
});

afterEach(() => setUsageRecorder(null));

const origin = { listId: 3, viewId: 7 };
const key = narrowingKey(origin.listId, origin.viewId);

const launch = (event: LaunchEvent) => act(async () => emitEvent(api, "launch", event));

describe("useAppEvents launch events", () => {
  beforeEach(async () => {
    mocked.navCurrent.mockResolvedValue(nav(origin));
  });

  it("asks Rust for the held launch events once the launch listener is registered", async () => {
    const order: string[] = [];
    mocked.listen.mockImplementationOnce(async (event) => {
      order.push(`listen ${event}`);
      return () => {};
    });
    mocked.launchListen.mockImplementationOnce(async () => void order.push("launchListen"));

    await mountEvents();
    await waitFor(() => expect(mocked.launchListen).toHaveBeenCalled());

    expect(order).toEqual(["listen launch", "launchListen"]);
  });

  it("selects the issue in its view with the peek closed and opens the Issue view over that origin", async () => {
    await mountEvents();

    await launch({ type: "openIssue", id: "DEMO-12", origin });

    await waitFor(() => expect(useStore.getState().issueView).toEqual({ origin, stack: ["DEMO-12"] }));
    expect(useStore.getState().places[key]).toMatchObject({ selectedId: "DEMO-12", peekOpen: false });
  });

  it("handles every launch event Rust emits, not only the first", async () => {
    await mountEvents();

    await launch({ type: "openIssue", id: "DEMO-5", origin });
    await waitFor(() => expect(useStore.getState().issueView?.stack).toEqual(["DEMO-5"]));
    await launch({ type: "search", text: "invoice" });

    await waitFor(() => expect(useStore.getState().paletteText).toBe("invoice"));
  });

  it("finishes opening an issue before it handles the event that follows", async () => {
    let release: (place: null) => void = () => {};
    mocked.placeGet.mockReturnValue(new Promise((resolve) => (release = resolve)));
    await mountEvents();

    await launch({ type: "openIssue", id: "DEMO-12", origin });
    await launch({ type: "search", text: "contact form" });
    await act(async () => {});

    expect(useStore.getState().paletteOpen).toBe(false);
    expect(useStore.getState().issueView).toBeNull();

    await act(async () => release(null));

    await waitFor(() => expect(useStore.getState().paletteOpen).toBe(true));
    expect(useStore.getState().issueView?.stack).toEqual(["DEMO-12"]);
  });

  it("shows a toast when a launch request fails and still handles the events after it", async () => {
    mocked.navCurrent.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
    await mountEvents();

    await launch({ type: "onlyMine", on: true });
    await launch({ type: "search", text: "contact form" });

    await waitFor(() => expect(shownToasts()).toMatchObject([{ kind: "error", message: "Launch request failed: Disk full" }]));
    await waitFor(() => expect(useStore.getState().paletteText).toBe("contact form"));
  });

  it("ignores a launch event that arrives after the hook unmounted", async () => {
    const view = await mountEvents();

    view.unmount();
    await launch({ type: "search", text: "contact form" });

    expect(useStore.getState().paletteOpen).toBe(false);
  });

  describe("onlyMine", () => {
    it.each([
      { on: true, before: false, after: true },
      { on: false, before: true, after: false },
      { on: true, before: true, after: true },
    ])("sets the current view's Me chip to $after when on is $on and it was $before", async ({ on, before, after }) => {
      useStore.getState().setNarrowing(key, { me: before });
      await mountEvents();

      await launch({ type: "onlyMine", on });

      await waitFor(() => expect(useStore.getState().narrowings[key].me).toBe(after));
    });

    it.each([
      { before: false, after: true },
      { before: true, after: false },
    ])("flips the Me chip from $before to $after when on is null", async ({ before, after }) => {
      useStore.getState().setNarrowing(key, { me: before });
      await mountEvents();

      await launch({ type: "onlyMine", on: null });

      await waitFor(() => expect(useStore.getState().narrowings[key].me).toBe(after));
    });

    it("turns the Me chip on when on is null and the view has no draft and did not save it", async () => {
      mocked.viewsOf.mockResolvedValue([view({ id: origin.viewId, listId: origin.listId, onlyMine: false })]);
      await mountEvents();

      await launch({ type: "onlyMine", on: null });

      await waitFor(() => expect(useStore.getState().narrowings[key].me).toBe(true));
    });

    it("drafts Me off when on is null and the view saved it on", async () => {
      mocked.viewsOf.mockResolvedValue([view({ id: origin.viewId, listId: origin.listId, onlyMine: true })]);
      await mountEvents();

      await launch({ type: "onlyMine", on: null });

      await waitFor(() => expect(useStore.getState().narrowings[key].me).toBe(false));
    });

    it("saves nothing to the view, only drafts", async () => {
      await mountEvents();

      await launch({ type: "onlyMine", on: true });

      await waitFor(() => expect(useStore.getState().narrowings[key].me).toBe(true));
      expect(mocked.viewSetOnlyMine).not.toHaveBeenCalled();
    });

    it("changes nothing when navigation has no location", async () => {
      mocked.navCurrent.mockResolvedValue(nav(null));
      await mountEvents();

      await launch({ type: "onlyMine", on: true });
      await waitFor(() => expect(mocked.navCurrent).toHaveBeenCalled());
      await act(async () => {});

      expect(useStore.getState().narrowings).toEqual({});
    });
  });

  it("opens the palette with the text of a search event", async () => {
    await mountEvents();

    await launch({ type: "search", text: "contact form" });

    await waitFor(() => expect(useStore.getState().paletteOpen).toBe(true));
    expect(useStore.getState().paletteText).toBe("contact form");
  });

  it("shows an error event as a toast", async () => {
    await mountEvents();

    await launch({ type: "error", message: "No such issue DEMO-404" });

    await waitFor(() => expect(shownToasts()).toMatchObject([{ kind: "error", message: "No such issue DEMO-404" }]));
  });
});

describe("useAppEvents page_command", () => {
  it("runs the command with that id", async () => {
    const run = vi.fn();
    registerPageCommands([{ id: "test.menu", title: "Menu item", scope: "main", run }]);
    await mountEvents();

    pageCommand("test.menu");

    expect(run).toHaveBeenCalled();
  });

  it("runs the command while its condition allows it", async () => {
    const run = vi.fn();
    registerPageCommands([{ id: "test.menu", title: "Menu item", scope: "main", when: () => true, run }]);
    await mountEvents();

    pageCommand("test.menu");

    expect(run).toHaveBeenCalled();
  });

  it("skips the command while its condition does not allow it", async () => {
    const run = vi.fn();
    registerPageCommands([{ id: "test.menu", title: "Menu item", scope: "main", when: () => false, run }]);
    await mountEvents();

    pageCommand("test.menu");

    expect(run).not.toHaveBeenCalled();
  });

  it("skips a command of a scope that is not showing", async () => {
    const run = vi.fn();
    registerPageCommands([{ id: "test.menu", title: "Menu item", scope: "settings", run }]);
    await mountEvents();

    pageCommand("test.menu");

    expect(run).not.toHaveBeenCalled();
  });

  it("records no command event, because Rust recorded the menu or notification click", async () => {
    installCommands("main");
    const run = vi.fn();
    renderHook(() => usePageAction("view.save", run));
    await mountEvents();

    pageCommand("view.save");

    expect(run).toHaveBeenCalled();
    expect(mocked.usageRecord).not.toHaveBeenCalledWith(expect.objectContaining({ event: "command" }));
  });

  it("closes an open menu when a menu command runs", async () => {
    const run = vi.fn();
    registerPageCommands([{ id: "test.menu", title: "Menu item", scope: "main", run }]);
    render(<MenuHost />);
    act(() => openMenu([{ text: "Archive" }], { x: 20, y: 30 }, "Actions"));
    expect(screen.getByRole("menu")).toBeInTheDocument();
    await mountEvents();

    pageCommand("test.menu");

    expect(run).toHaveBeenCalled();
    expect(isMenuOpen()).toBe(false);
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  });

  it("skips a command of the main window while the command palette is open", async () => {
    const run = vi.fn();
    registerPageCommands([{ id: "test.menu", title: "Menu item", scope: "main", aboveOverlays: true, run }]);
    await mountEvents();
    act(() => useStore.getState().setPaletteOpen(true));

    pageCommand("test.menu");

    expect(run).not.toHaveBeenCalled();
  });

  describe("while a sheet is open", () => {
    beforeEach(() => {
      installCommands("main");
      renderHook(() => useOverlay("sheet"));
    });

    it("runs a ⌘ command, as its key would", async () => {
      const run = vi.fn();
      renderHook(() => usePageAction("view.save", run));
      await mountEvents();

      pageCommand("view.save");

      expect(run).toHaveBeenCalled();
    });

    it("runs a command that has no key, because a menu click is deliberate", async () => {
      const run = vi.fn();
      renderHook(() => usePageAction("toolbar.meOptions", run));
      await mountEvents();

      pageCommand("toolbar.meOptions");

      expect(run).toHaveBeenCalled();
    });

    it("runs a bare-key command, because a menu click is deliberate", async () => {
      const run = vi.fn();
      registerPageCommands([{ id: "test.bare", title: "Bare", scope: "main", defaultBinding: "B", aboveOverlays: false, run }]);
      await mountEvents();

      pageCommand("test.bare");

      expect(run).toHaveBeenCalled();
    });

    it("still skips a command whose condition does not allow it", async () => {
      const run = vi.fn();
      registerPageCommands([{ id: "test.bare", title: "Bare", scope: "main", when: () => false, aboveOverlays: false, run }]);
      await mountEvents();

      pageCommand("test.bare");

      expect(run).not.toHaveBeenCalled();
    });

    describe("when its bare key is pressed", () => {
      let removeKeys: () => void;
      beforeEach(() => {
        removeKeys = installPageKeys();
      });
      afterEach(() => removeKeys());

      it("does not run the command, while the same command runs from the menu", async () => {
        const run = vi.fn();
        registerPageCommands([{ id: "test.bare", title: "Bare", scope: "main", defaultBinding: "B", aboveOverlays: false, run }]);
        await mountEvents();

        await userEvent.keyboard("b");
        expect(run).not.toHaveBeenCalled();

        pageCommand("test.bare");
        expect(run).toHaveBeenCalled();
      });
    });
  });

  describe("while a popover is open", () => {
    beforeEach(() => {
      renderHook(() => useOverlay("popover"));
    });

    it("runs a menu command, because a menu click is deliberate", async () => {
      const run = vi.fn();
      registerPageCommands([{ id: "test.bare", title: "Bare", scope: "main", defaultBinding: "B", aboveOverlays: false, run }]);
      await mountEvents();

      pageCommand("test.bare");

      expect(run).toHaveBeenCalled();
    });
  });

  it("runs a bare-key command from its key while no overlay is open", async () => {
    const run = vi.fn();
    registerPageCommands([{ id: "test.bare", title: "Bare", scope: "main", defaultBinding: "B", aboveOverlays: false, run }]);
    const removeKeys = installPageKeys();
    await mountEvents();

    await userEvent.keyboard("b");
    removeKeys();

    expect(run).toHaveBeenCalled();
  });

  it("ignores an id no command has", async () => {
    await mountEvents();

    expect(() => pageCommand("test.unknown")).not.toThrow();
  });

  it("runs a page action only while a component on screen offers it", async () => {
    installCommands("main");
    const run = vi.fn();
    await mountEvents();

    pageCommand("view.next");
    expect(run).not.toHaveBeenCalled();

    const offered = renderHook(() => usePageAction("view.next", run));
    pageCommand("view.next");
    expect(run).toHaveBeenCalled();

    offered.unmount();
    run.mockClear();
    pageCommand("view.next");
    expect(run).not.toHaveBeenCalled();
  });

  it("stops listening when the window's hook unmounts", async () => {
    const run = vi.fn();
    registerPageCommands([{ id: "test.menu", title: "Menu item", scope: "main", run }]);
    const view = await mountEvents();

    view.unmount();
    await act(async () => {});
    pageCommand("test.menu");

    expect(run).not.toHaveBeenCalled();
  });
});
