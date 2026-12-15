import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MenuHost, Modal, openMenu, registerPageCommands, runPageCommand, setUsageRecorder, shownToasts, useOverlay } from "@burrow/ui";
import type { ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { installCommands, useCommandKeys } from ".";
import { onIssueKeys, type IssueKeyHandlers } from "./issueKeys";
import { usePageAction } from "./pageActions";
import { resetStore, useStore } from "../state/store";

const mocked = vi.mocked(api, true);

function Keys() {
  useCommandKeys();
  return null;
}

let release: (() => void) | null = null;

function takeIssueKeys() {
  const handlers = { move: vi.fn(), togglePeek: vi.fn(), open: vi.fn(), hasSelection: () => true, peekOpen: () => false };
  release = onIssueKeys(handlers as unknown as IssueKeyHandlers);
  return handlers;
}

function Overlay({ kind }: { kind: "sheet" | "popover" }) {
  useOverlay(kind);
  return null;
}

async function renderKeys(overlay: ReactNode = null) {
  render(
    <>
      <Keys />
      <input type="checkbox" aria-label="Pick NW-1001" />
      {overlay}
    </>,
  );
  await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith("keybindings_changed", expect.any(Function)));
}

beforeEach(() => {
  vi.clearAllMocks();
  setUsageRecorder((event) => api.usageRecord(event));
  installCommands("main");
});

afterEach(() => {
  setUsageRecorder(null);
  release?.();
  release = null;
});

function OfferSave({ onSave }: { onSave: () => void }) {
  usePageAction("view.save", onSave);
  return null;
}

function takeRowKeys() {
  const handlers = { move: vi.fn(), toggleMine: vi.fn(), copyUrl: vi.fn(), hasSelection: () => true, peekOpen: () => false };
  release = onIssueKeys(handlers as unknown as IssueKeyHandlers);
  return handlers;
}

function takePeekKeys() {
  const handlers = { closePeek: vi.fn(), hasSelection: () => true, peekOpen: () => true };
  release = onIssueKeys(handlers as unknown as IssueKeyHandlers);
  return handlers;
}

describe("keys behind an overlay", () => {
  beforeEach(() => resetStore());

  afterEach(() => {
    resetStore();
  });

  it.each([
    ["sheet", <Overlay key="s" kind="sheet" />],
    ["popover", <Overlay key="p" kind="popover" />],
    ["dialog", <Modal key="d" onClose={() => {}} label="Rename"><button type="button">OK</button></Modal>],
    ["alert dialog", <Modal key="a" role="alertdialog" onClose={() => {}} label="Delete"><button type="button">OK</button></Modal>],
  ])("a plain key does nothing to the row behind an open %s and keeps its default", async (_name, overlay) => {
    const handlers = takeRowKeys();
    await renderKeys(overlay);

    const unhandled = fireEvent.keyDown(document.body, { key: "i" });
    fireEvent.keyDown(document.body, { key: "j" });

    expect(unhandled).toBe(true);
    expect(handlers.toggleMine).not.toHaveBeenCalled();
    expect(handlers.move).not.toHaveBeenCalled();
  });

  it("a ⌘ key still runs while a dialog is open", async () => {
    const handlers = takeRowKeys();
    await renderKeys(<Modal onClose={() => {}} label="Rename"><button type="button">OK</button></Modal>);

    const unhandled = fireEvent.keyDown(document.body, { key: "c", metaKey: true, shiftKey: true });

    expect(unhandled).toBe(false);
    expect(handlers.copyUrl).toHaveBeenCalled();
  });

  it.each([
    ["sheet", <Overlay key="s" kind="sheet" />],
    ["popover", <Overlay key="p" kind="popover" />],
  ])("a ⌘ key still runs while a %s is open", async (_name, overlay) => {
    const handlers = takeRowKeys();
    await renderKeys(overlay);

    const unhandled = fireEvent.keyDown(document.body, { key: "c", metaKey: true, shiftKey: true });

    expect(unhandled).toBe(false);
    expect(handlers.copyUrl).toHaveBeenCalled();
  });

  it("a plain key runs the row's command when no overlay is open", async () => {
    const handlers = takeRowKeys();
    await renderKeys();

    const unhandled = fireEvent.keyDown(document.body, { key: "i" });

    expect(unhandled).toBe(false);
    expect(handlers.toggleMine).toHaveBeenCalled();
  });

  it("a key pressed while an input method is composing text runs no command", async () => {
    const handlers = takeRowKeys();
    await renderKeys();

    const unhandled = fireEvent.keyDown(document.body, { key: "i", isComposing: true });

    expect(unhandled).toBe(true);
    expect(handlers.toggleMine).not.toHaveBeenCalled();
  });

  it("⌘S saves the view when the palette is closed", async () => {
    const onSave = vi.fn();
    render(
      <>
        <Keys />
        <OfferSave onSave={onSave} />
      </>,
    );
    await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith("keybindings_changed", expect.any(Function)));

    fireEvent.keyDown(document.body, { key: "s", metaKey: true });

    expect(onSave).toHaveBeenCalled();
  });

  it("⌘S does not save the view while the command palette is open", async () => {
    const onSave = vi.fn();
    render(
      <>
        <Keys />
        <OfferSave onSave={onSave} />
      </>,
    );
    await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith("keybindings_changed", expect.any(Function)));
    act(() => useStore.getState().setPaletteOpen(true));

    fireEvent.keyDown(document.body, { key: "s", metaKey: true });

    expect(onSave).not.toHaveBeenCalled();
  });
});

describe("keys in a text field", () => {
  async function renderField() {
    render(
      <>
        <Keys />
        <input aria-label="Title" />
      </>,
    );
    await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith("keybindings_changed", expect.any(Function)));
    const field = screen.getByRole("textbox", { name: "Title" });
    field.focus();
    return field;
  }

  it("a bare-key command does not run and leaves the key to the field", async () => {
    const handlers = takeRowKeys();
    const field = await renderField();

    const unhandled = fireEvent.keyDown(field, { key: "i" });

    expect(unhandled).toBe(true);
    expect(handlers.toggleMine).not.toHaveBeenCalled();
  });

  it("the same bare-key command runs on the page", async () => {
    const handlers = takeRowKeys();
    await renderField();

    fireEvent.keyDown(document.body, { key: "i" });

    expect(handlers.toggleMine).toHaveBeenCalled();
  });

  it("a ⌘ command still runs", async () => {
    const handlers = takeRowKeys();
    const field = await renderField();

    const unhandled = fireEvent.keyDown(field, { key: "c", code: "KeyC", metaKey: true, shiftKey: true });

    expect(unhandled).toBe(false);
    expect(handlers.copyUrl).toHaveBeenCalled();
  });
});

describe("Escape with a menu open", () => {
  beforeEach(() => resetStore());

  const openSortMenu = async () => {
    act(() => openMenu([{ text: "Sort by date", run: vi.fn() }], { x: 10, y: 10 }, "Sort"));
    await screen.findByRole("menu");
  };

  it("closes only the menu and leaves the preview open, a second Escape closes the preview", async () => {
    const handlers = takePeekKeys();
    await renderKeys(<MenuHost />);
    await openSortMenu();

    await userEvent.keyboard("{Escape}");

    await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
    expect(handlers.closePeek).not.toHaveBeenCalled();
    await userEvent.keyboard("{Escape}");
    expect(handlers.closePeek).toHaveBeenCalled();
  });

  it("closes only the menu and does not leave the Issue view", async () => {
    useStore.getState().openIssue("10042", { listId: 11, viewId: 101 });
    await renderKeys(<MenuHost />);
    await openSortMenu();

    await userEvent.keyboard("{Escape}");

    await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
    expect(useStore.getState().issueView).not.toBeNull();
    await userEvent.keyboard("{Escape}");
    expect(useStore.getState().issueView).toBeNull();
  });
});

describe("Escape in a text field", () => {
  it("leaves the preview open and the key to the field", async () => {
    const handlers = takePeekKeys();
    render(
      <>
        <Keys />
        <input aria-label="Title" />
      </>,
    );
    await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith("keybindings_changed", expect.any(Function)));
    const field = screen.getByRole("textbox", { name: "Title" });
    field.focus();

    const unhandled = fireEvent.keyDown(field, { key: "Escape" });

    expect(unhandled).toBe(true);
    expect(handlers.closePeek).not.toHaveBeenCalled();
  });
});

describe("a command that fails", () => {
  const boom = (run: () => void | Promise<void>) => registerPageCommands([{ id: "test.boom", title: "Boom", scope: "main", defaultBinding: "F9", run }]);

  it("shows the error of a command that throws as a toast", async () => {
    boom(() => {
      throw new Error("Disk full");
    });
    await renderKeys();

    fireEvent.keyDown(document.body, { key: "F9" });

    expect(shownToasts()).toMatchObject([{ kind: "error", message: "Unexpected error: Disk full" }]);
  });

  it("shows the error of a command whose promise is rejected as a toast", async () => {
    boom(() => Promise.reject(new Error("Network down")));
    await renderKeys();

    fireEvent.keyDown(document.body, { key: "F9" });

    await waitFor(() => expect(shownToasts()).toMatchObject([{ kind: "error", message: "Unexpected error: Network down" }]));
  });
});

describe("usage log", () => {
  beforeEach(() => resetStore());

  it("records a page command as run by its key", () => {
    runPageCommand("palette.open");

    expect(mocked.usageRecord).toHaveBeenCalledWith({ event: "command", id: "palette.open", via: "key" });
    expect(useStore.getState().paletteOpen).toBe(true);
  });

  it("records a page command pressed on the keyboard", async () => {
    await renderKeys();

    fireEvent.keyDown(document.body, { key: "k", metaKey: true });

    expect(mocked.usageRecord).toHaveBeenCalledWith({ event: "command", id: "palette.open", via: "key" });
  });

  it("records no command for a key the page does not bind", async () => {
    await renderKeys();

    fireEvent.keyDown(document.body, { key: "F12" });

    expect(mocked.usageRecord).not.toHaveBeenCalled();
  });
});

describe("a held key", () => {
  it("does not run the command again and does not reach other listeners", async () => {
    const handlers = takeRowKeys();
    await renderKeys();
    const other = vi.fn();
    document.addEventListener("keydown", other);

    const unhandled = fireEvent.keyDown(document.body, { key: "i", repeat: true });
    document.removeEventListener("keydown", other);

    expect(unhandled).toBe(false);
    expect(handlers.toggleMine).not.toHaveBeenCalled();
    expect(other).not.toHaveBeenCalled();
  });

  it("is still run on the first press", async () => {
    const handlers = takeRowKeys();
    await renderKeys();

    fireEvent.keyDown(document.body, { key: "i" });

    expect(handlers.toggleMine).toHaveBeenCalled();
  });
});

describe("Return on a focused button", () => {
  it("is left to the button and opens no issue", async () => {
    const handlers = takeIssueKeys();
    render(
      <>
        <Keys />
        <button type="button">Rename</button>
      </>,
    );
    await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith("keybindings_changed", expect.any(Function)));
    const button = screen.getByRole("button", { name: "Rename" });

    const unhandled = fireEvent.keyDown(button, { key: "Enter" });

    expect(unhandled).toBe(true);
    expect(handlers.open).not.toHaveBeenCalled();
  });
});

describe("keys on a focused control", () => {
  it.each([
    ["Space", " "],
    ["Enter", "{Enter}"],
  ])("%s on a focused checkbox runs no command", async (_label, key) => {
    const handlers = takeIssueKeys();
    await renderKeys();
    screen.getByRole("checkbox", { name: "Pick NW-1001" }).focus();

    await userEvent.keyboard(key);

    expect(handlers.togglePeek).not.toHaveBeenCalled();
    expect(handlers.open).not.toHaveBeenCalled();
  });

  it("Space ticks the focused checkbox", async () => {
    takeIssueKeys();
    await renderKeys();
    const box = screen.getByRole("checkbox", { name: "Pick NW-1001" });
    box.focus();

    await userEvent.keyboard(" ");

    expect(box).toBeChecked();
  });

  it("Space with no control focused still toggles the preview", async () => {
    const handlers = takeIssueKeys();
    await renderKeys();

    await userEvent.keyboard(" ");

    expect(handlers.togglePeek).toHaveBeenCalled();
  });
});
