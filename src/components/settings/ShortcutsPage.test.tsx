import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClientProvider } from "@tanstack/react-query";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ConfirmHost, registerPageCommands, resetPageCommands, shownToasts } from "@burrow/ui";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { api, type MenuShortcut } from "../../api";
import { installCommands } from "../../commands";
import type { Command } from "../../commands/registry";
import { createQueryClient } from "../../queries/queryClient";
import { resetStore } from "../../state/store";
import { ShortcutsPage, shortcutRows } from "./ShortcutsPage";

const mocked = vi.mocked(api, true);

const command = (id: string, title: string, scope: string, defaultBinding?: string, extra: Partial<Command> = {}): Command => ({
  id,
  title,
  scope,
  defaultBinding,
  run: () => {},
  ...extra,
});

const menuShortcut = (menu: string, label: string, command: string, key: string): MenuShortcut => ({ menu, label, command, defaultKey: key, key });

const menuKeys: MenuShortcut[] = [
  menuShortcut("File", "Refresh", "sync:refresh", "Mod+R"),
  menuShortcut("Taskboard (Debug)", "Quit Taskboard", "app:quit", "Mod+Q"),
  menuShortcut("View", "Toggle Sidebar", "view:toggleSidebar", "Mod+\\"),
  menuShortcut("Go", "Search…", "page:search.open", "Mod+K"),
];

const commands = [
  command("search.open", "Open Search", "main", "Mod+K"),
  command("sidebar.toggle", "Toggle Sidebar", "main", "Mod+\\"),
  command("issue.copy", "Copy Link", "main"),
  command("issue.next", "Next Issue", "issues", "J"),
  command("inbox.next", "Next Notification", "inbox"),
  command("settings.close", "Close Settings", "settings", "Escape"),
];

async function renderPage() {
  render(
    <QueryClientProvider client={createQueryClient()}>
      <ShortcutsPage />
      <ConfirmHost />
    </QueryClientProvider>,
  );
  await screen.findByText("Open Search");
  await screen.findByText("Refresh");
}

const field = (title: string) => screen.getByRole("button", { name: `Record shortcut for ${title}` });

async function record(title: string, keys: string) {
  await userEvent.click(field(title));
  await userEvent.keyboard(keys);
}

let unregister: () => void = () => {};

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  mocked.getKeybindings.mockResolvedValue({});
  mocked.menuKeys.mockResolvedValue(menuKeys);
  unregister();
  unregister = registerPageCommands(commands);
});

afterEach(() => {
  unregister();
  resetPageCommands();
});

describe("ShortcutsPage", () => {
  describe("grouping", () => {
    it("titles a group for each scope in use, in the order main, issues, inbox, settings, then the menu", async () => {
      await renderPage();

      expect(screen.getAllByRole("region").map((region) => region.getAttribute("aria-label"))).toEqual([
        "In the Taskboard window",
        "In issue lists and the Issue view",
        "In the notifications inbox",
        "In the Settings window",
        "In the menu",
      ]);
    });

    it("lists each command in the group of its scope", async () => {
      await renderPage();

      const issues = screen.getByRole("region", { name: "In issue lists and the Issue view" });
      expect(within(issues).getByRole("button", { name: "Record shortcut for Next Issue" })).toHaveTextContent("J");
      expect(within(issues).queryByText("Open Search")).not.toBeInTheDocument();
    });

    it("leaves out a scope without commands", async () => {
      unregister();
      unregister = registerPageCommands(commands.filter((c) => c.scope !== "inbox"));
      await renderPage();

      expect(screen.queryByRole("region", { name: "In the notifications inbox" })).not.toBeInTheDocument();
    });

    it("gives a command that stands in for another no row of its own", async () => {
      unregister();
      unregister = registerPageCommands([...commands, command("issue.copy.alt", "Copy Link Alternative", "main", undefined, { fallbackFor: "issue.copy" })]);
      await renderPage();

      expect(screen.queryByText("Copy Link Alternative")).not.toBeInTheDocument();
    });

    it("shows a saved override instead of the default", async () => {
      mocked.getKeybindings.mockResolvedValue({ "search.open": "Mod+Shift+P" });
      await renderPage();

      expect(await screen.findByRole("button", { name: "Record shortcut for Open Search" })).toHaveTextContent("⇧⌘P");
    });
  });

  describe("the menu's fixed keys", () => {
    it.each([
      ["Refresh", "⌘R"],
      ["Quit Taskboard", "⌘Q"],
    ])("lists %s as the key caps %s without a recorder", async (title, key) => {
      await renderPage();

      const menu = screen.getByRole("region", { name: "In the menu" });
      const row = within(menu).getByText(title).closest("[data-anchor]") as HTMLElement;
      expect(within(row).getByRole("img", { name: key })).toBeInTheDocument();
      expect(within(row).queryByRole("button")).not.toBeInTheDocument();
    });

    it.each([
      ["a page item", "Search…"],
      ["a bus command a page command runs", "Toggle Sidebar"],
    ])("leaves out %s", async (_kind, title) => {
      await renderPage();

      const menu = screen.getByRole("region", { name: "In the menu" });
      expect(within(menu).queryByText(title)).not.toBeInTheDocument();
    });
  });

  describe("shortcutRows", () => {
    it("names every command by its id and every listed menu key by its title", () => {
      const rows = shortcutRows(commands, menuKeys);

      expect(rows).toContainEqual({ id: "search.open", title: "Open Search" });
      expect(rows).toContainEqual({ id: "menu-key:sync:refresh", title: "Refresh" });
      expect(rows).not.toContainEqual({ id: "menu-key:view:toggleSidebar", title: "Toggle Sidebar" });
    });

    it("takes the menu rows from the keys it is given", () => {
      const rows = shortcutRows(commands, []);

      expect(rows).toContainEqual({ id: "search.open", title: "Open Search" });
      expect(rows.filter((row) => row.id.startsWith("menu-key:"))).toEqual([]);
    });
  });

  describe("resting the menu's keys while recording", () => {
    it("rests them when a recorder starts recording", async () => {
      await renderPage();

      await userEvent.click(field("Copy Link"));

      expect(mocked.pauseMenuKeys).toHaveBeenLastCalledWith(true);
    });

    it("gives them back when recording is cancelled with Escape", async () => {
      await renderPage();
      await userEvent.click(field("Copy Link"));

      await userEvent.keyboard("{Escape}");

      expect(mocked.pauseMenuKeys).toHaveBeenLastCalledWith(false);
    });

    it("gives them back when a key is recorded", async () => {
      await renderPage();

      await record("Copy Link", "{Meta>}{Shift>}l{/Shift}{/Meta}");

      expect(mocked.pauseMenuKeys).toHaveBeenLastCalledWith(false);
    });
  });

  describe("saving", () => {
    it("sets a recorded key on the command", async () => {
      await renderPage();

      await record("Copy Link", "{Meta>}{Shift>}l{/Shift}{/Meta}");

      expect(mocked.keybindingEdit).toHaveBeenCalledWith({ action: "set", command: "issue.copy", binding: "Mod+Shift+L", takenFrom: [] });
    });

    it("clears the command's key when the shortcut is removed", async () => {
      await renderPage();

      await userEvent.click(screen.getByRole("button", { name: "Remove shortcut for Open Search" }));

      expect(mocked.keybindingEdit).toHaveBeenCalledWith({ action: "clear", command: "search.open" });
    });

    it("resets the command when its default key is recorded", async () => {
      mocked.getKeybindings.mockResolvedValue({ "search.open": "Mod+J" });
      await renderPage();
      await screen.findByText("⌘J");

      await record("Open Search", "{Meta>}k{/Meta}");

      expect(mocked.keybindingEdit).toHaveBeenCalledWith({ action: "reset", command: "search.open", takenFrom: [] });
    });

    it("shows a toast when the edit cannot be saved", async () => {
      mocked.keybindingEdit.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      await renderPage();

      await record("Copy Link", "{Meta>}l{/Meta}");

      await waitFor(() => expect(shownToasts()).toMatchObject([{ kind: "error", message: "Could not save the shortcut: Disk full" }]));
    });
  });

  describe("taking a key another command holds", () => {
    it("asks first and, after Reassign, takes the key from its holder", async () => {
      await renderPage();

      await record("Copy Link", "{Meta>}k{/Meta}");

      const sheet = await screen.findByRole("alertdialog");
      expect(within(sheet).getByRole("heading")).toHaveTextContent("⌘K is used by “Open Search”");
      expect(mocked.keybindingEdit).not.toHaveBeenCalled();

      await userEvent.click(within(sheet).getByRole("button", { name: "Reassign" }));

      expect(mocked.keybindingEdit).toHaveBeenCalledWith({ action: "set", command: "issue.copy", binding: "Mod+K", takenFrom: ["search.open"] });
    });

    it("asks before a Reset takes the default back from its holder", async () => {
      mocked.getKeybindings.mockResolvedValue({ "sidebar.toggle": "Mod+J", "issue.copy": "Mod+\\" });
      await renderPage();

      await userEvent.click(await screen.findByRole("button", { name: "Reset Toggle Sidebar" }));
      await userEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Reassign" }));

      expect(mocked.keybindingEdit).toHaveBeenCalledWith({ action: "reset", command: "sidebar.toggle", takenFrom: ["issue.copy"] });
    });

    it.each([
      ["a parent scope", "Next Issue", "{Meta>}k{/Meta}", "⌘K is used by “Open Search”"],
      ["a child scope", "Copy Link", "j", "J is used by “Next Issue”"],
    ])("asks about a key held in %s", async (_scope, title, keys, question) => {
      await renderPage();

      await record(title, keys);

      expect(await screen.findByRole("alertdialog")).toHaveTextContent(question);
    });

    it("saves at once a key a sibling scope holds", async () => {
      await renderPage();

      await record("Next Notification", "j");

      expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
      expect(mocked.keybindingEdit).toHaveBeenCalledWith({ action: "set", command: "inbox.next", binding: "J", takenFrom: [] });
    });

    it("saves nothing when Cancel is chosen", async () => {
      await renderPage();
      await record("Copy Link", "{Meta>}k{/Meta}");

      await userEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Cancel" }));

      expect(mocked.keybindingEdit).not.toHaveBeenCalled();
      expect(field("Open Search")).toHaveTextContent("⌘K");
      expect(field("Copy Link")).toHaveTextContent("None");
    });
  });

  describe("taking a key that belongs to the menu", () => {
    it("refuses a key of a command only the menu has, on the row, and saves nothing", async () => {
      await renderPage();

      await record("Copy Link", "{Meta>}r{/Meta}");

      expect(await screen.findByText("⌘R belongs to Refresh in the menu.")).toBeInTheDocument();
      expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
      expect(mocked.keybindingEdit).not.toHaveBeenCalled();
    });

    it.each([
      ["a page item", "{Meta>}k{/Meta}", "Mod+K", "⌘K is used by “Open Search”", "search.open"],
      ["a bus twin's item", "{Meta>}\\{/Meta}", "Mod+\\", "⌘\\ is used by “Toggle Sidebar”", "sidebar.toggle"],
    ])("asks to reassign a key that %s shares with its page command", async (_kind, keys, binding, question, holder) => {
      await renderPage();

      await record("Copy Link", keys);
      const sheet = await screen.findByRole("alertdialog");
      expect(sheet).toHaveTextContent(question);
      await userEvent.click(within(sheet).getByRole("button", { name: "Reassign" }));

      expect(mocked.keybindingEdit).toHaveBeenCalledWith({ action: "set", command: "issue.copy", binding, takenFrom: [holder] });
      expect(screen.queryByText(/in the menu\./)).not.toBeInTheDocument();
    });

    it.each([
      ["a page item", "search.open", "Copy Link", "issue.copy", "{Meta>}k{/Meta}", "Mod+K"],
      ["a bus twin's item", "sidebar.toggle", "Copy Link", "issue.copy", "{Meta>}\\{/Meta}", "Mod+\\"],
      ["a bus twin's item", "sidebar.toggle", "Next Issue", "issue.next", "{Meta>}\\{/Meta}", "Mod+\\"],
    ])("saves the old key %s still shows once %s was rebound, recorded on %s", async (_kind, rebound, title, id, keys, binding) => {
      mocked.getKeybindings.mockResolvedValue({ [rebound]: "Mod+J" });
      await renderPage();
      await screen.findByText("⌘J");

      await record(title, keys);

      expect(mocked.keybindingEdit).toHaveBeenCalledWith({ action: "set", command: id, binding, takenFrom: [] });
      expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
      expect(screen.queryByText(/in the menu\./)).not.toBeInTheDocument();
    });

    it("lets a command take back its own default that the menu holds too", async () => {
      mocked.getKeybindings.mockResolvedValue({ "sidebar.toggle": "Mod+J" });
      await renderPage();

      await userEvent.click(await screen.findByRole("button", { name: "Reset Toggle Sidebar" }));

      expect(screen.queryByText(/belongs to Toggle Sidebar in the menu/)).not.toBeInTheDocument();
      expect(mocked.keybindingEdit).toHaveBeenCalledWith({ action: "reset", command: "sidebar.toggle", takenFrom: [] });
    });
  });

  describe("conflicts", () => {
    it("names both commands that share a key in an alert", async () => {
      mocked.getKeybindings.mockResolvedValue({ "issue.copy": "Mod+K" });
      await renderPage();

      expect(await screen.findByRole("alert")).toHaveTextContent("⌘K is used by both “Open Search” and “Copy Link”.");
    });

    it("shows no alert while every key is unique", async () => {
      await renderPage();

      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    });

    it("shows no alert and no row for the Back fallback with Taskboard's own commands", async () => {
      unregister();
      installCommands("main");
      render(
        <QueryClientProvider client={createQueryClient()}>
          <ShortcutsPage />
        </QueryClientProvider>,
      );
      await screen.findByRole("button", { name: "Record shortcut for Close the preview, drop the picked issues or go back" });

      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
      expect(screen.queryByText("Back from the Issue view")).not.toBeInTheDocument();
    });

    it("shows no alert for a key that sibling scopes share", async () => {
      mocked.getKeybindings.mockResolvedValue({ "inbox.next": "J" });
      await renderPage();
      await screen.findByRole("button", { name: "Reset Next Notification" });

      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    });
  });
});
