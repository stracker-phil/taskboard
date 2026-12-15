import { useEffect } from "react";
import { focusSettingsSearch, installPageKeys, parseBinding, registerPageCommands, registerPageScope, setBindingOverrides, setPageCommandErrorHandler } from "@burrow/ui";
import { api, toAppError } from "../api";
import { toast } from "../components/Toasts";
import { runBusCommand } from "../state/requests";
import { useStore } from "../state/store";
import { recordCommand } from "../usage/usage";
import type { Command } from "./registry";
import { ISSUE_KEY_COMMANDS } from "./issueKeys";
import { VIEW_KEY_COMMANDS } from "./viewKeys";
import { TAB_KEY_COMMANDS } from "./tabKeys";
import { PAGE_ACTION_COMMANDS } from "./pageActions";
import { ACTIVITY_KEY_COMMANDS } from "./activityKeys";
import { INBOX_KEY_COMMANDS } from "../inbox/inboxKeys";
import { useInboxState } from "../inbox/inboxState";

/** The window this page runs in: the Taskboard window (`main`) or Settings. */
export type WindowName = "main" | "settings";

let currentWindow: WindowName = "main";

const inboxOpen = () => useInboxState.getState().open;

/** Registers the core scopes; safe to call again. Settings lists the Taskboard window's keys without running
 *  them; the open palette takes every key of the window. `issues` and `inbox` never apply at once, so they
 *  may share keys. */
export function registerCoreScopes() {
  registerPageScope({ id: "main", label: "In the Taskboard window", isActive: () => currentWindow === "main" && !useStore.getState().paletteOpen });
  registerPageScope({ id: "issues", parent: "main", label: "In issue lists and the Issue view", isActive: () => !inboxOpen() });
  registerPageScope({ id: "inbox", parent: "main", label: "In the notifications inbox", isActive: inboxOpen });
  registerPageScope({ id: "settings", label: "In the Settings window", isActive: () => currentWindow === "settings" });
}

/** The Rust bus command a page command runs, by command id, which a menu item runs too; the palette lists the
 *  two once, with the page command's key. */
export const BUS_TWINS: Record<string, string> = {};

const busCommand = (id: string, title: string, defaultBinding: string, bus: string, failure: string): Command => {
  BUS_TWINS[id] = bus;
  return { id, title, scope: "main", defaultBinding, run: () => runBusCommand(bus, failure) };
};

/** The windows' own keys. Settings (⌘,), Quit and Close Window are Rust commands with app menu keys only. The
 *  sidebar key is the menu item's too; the page claims it so it can be rebound, and runs the same bus command. */
const APP_COMMANDS: Command[] = [
  busCommand("sidebar.toggle", "Toggle sidebar", "Mod+\\", "view:toggleSidebar", "Could not toggle the sidebar"),
  busCommand("bookmarksBar.toggle", "Show Bookmarks Bar", "Mod+Shift+B", "view:toggleBookmarksBar", "Could not move the bookmarks"),
  busCommand("space.previous", "Previous Space", "Mod+Alt+ArrowUp", "nav:previousSpace", "Could not open the Space"),
  { id: "palette.open", title: "Command palette", scope: "main", defaultBinding: "Mod+K", run: () => useStore.getState().setPaletteOpen(true) },
  busCommand("space.next", "Next Space", "Mod+Alt+ArrowDown", "nav:nextSpace", "Could not open the Space"),
  busCommand("list.previous", "Previous List", "Mod+Alt+[", "nav:previousList", "Could not open the list"),
  busCommand("list.next", "Next List", "Mod+Alt+]", "nav:nextList", "Could not open the list"),
  ...VIEW_KEY_COMMANDS,
  ...TAB_KEY_COMMANDS,
  ...PAGE_ACTION_COMMANDS,
  ...ISSUE_KEY_COMMANDS,
  ...ACTIVITY_KEY_COMMANDS,
  ...INBOX_KEY_COMMANDS,
  { id: "settings.close", title: "Close Settings", scope: "settings", defaultBinding: "Escape", skipInText: true, run: () => runBusCommand("window:close", "Could not close the window") },
  { id: "settings.search", title: "Search Settings", scope: "settings", defaultBinding: "Mod+F", run: () => void focusSettingsSearch() },
];

/** A ⌘, ⌃ or ⌥ key also works above a sheet or popover; a bare key never changes what is behind one, and Escape
 *  is the overlay's own. */
function withOverlayRule(command: Command): Command {
  const chord = command.defaultBinding ? parseBinding(command.defaultBinding) : null;
  return { ...command, aboveOverlays: command.aboveOverlays ?? (!!chord && (chord.mod || chord.ctrl || chord.alt)) };
}

/** Running the command records it in the usage log, with where it came from (`runVia`). */
const recorded = (command: Command): Command => ({
  ...command,
  run: () => {
    recordCommand(command.id);
    return command.run();
  },
});

/** Every window registers every command, so Settings can list them; a scope keeps a key to its window. */
export function installCommands(windowName: WindowName) {
  currentWindow = windowName;
  registerCoreScopes();
  registerPageCommands(APP_COMMANDS.map(withOverlayRule).map(recorded));
}

const reportFailure = (error: unknown) => toast("error", `Unexpected error: ${toAppError(error).message}`);

/** Routes the window's keys to the commands while mounted, with the user's overrides from Rust (`get_keybindings`,
 *  then `keybindings_changed`). */
export function useCommandKeys() {
  useEffect(() => {
    setPageCommandErrorHandler(reportFailure);
    void api.getKeybindings().then(setBindingOverrides, () => {});
    const unlisten = api.listen("keybindings_changed", setBindingOverrides);
    const uninstall = installPageKeys();
    return () => {
      void unlisten.then((fn) => fn()).catch(() => {});
      uninstall();
      setPageCommandErrorHandler(null);
    };
  }, []);
}
