import { useEffect } from "react";
import { api } from "../api";
import { runBusCommand } from "../state/requests";
import { useStore } from "../state/store";
import { isRecordingTarget, isTextInput, registerCommands, resolveKeydown, setOverrides, type Command } from "./registry";
import { activeScopes, registerScope } from "./scopes";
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

/** Registers the core scopes; safe to call again (tests and re-installs do). */
export function registerCoreScopes() {
  registerScope({ id: "global", parent: null, label: "Every window", isActive: () => true });
  // Settings lists the Taskboard window's keys without running them.
  registerScope({ id: "main", parent: "global", label: "Taskboard window", isActive: () => currentWindow === "main" });
  registerScope({ id: "settings", parent: "global", label: "Settings window", isActive: () => currentWindow === "settings" });
  registerScope({ id: "inbox", parent: "main", label: "Notifications", isActive: () => currentWindow === "main" && useInboxState.getState().open, shadows: true });
}

/** Escape belongs to a field being typed in or an open sheet or popover before it closes the window. */
const escapeIsFree = () => !isTextInput(document.activeElement) && !document.querySelector('[role="dialog"]');

/** The windows' own keys. Settings (⌘,), Quit and Close Window are Rust commands with app menu keys only. The
 *  sidebar key is the menu item's too; the page claims it so it can be rebound, and runs the same bus command. */
const APP_COMMANDS: Command[] = [
  { id: "sidebar.toggle", title: "Toggle sidebar", scope: "main", defaultBinding: "Mod+\\", bus: "view:toggleSidebar", run: () => runBusCommand("view:toggleSidebar", "Could not toggle the sidebar") },
  { id: "bookmarksBar.toggle", title: "Show Bookmarks Bar", scope: "main", defaultBinding: "Mod+Shift+B", bus: "view:toggleBookmarksBar", run: () => runBusCommand("view:toggleBookmarksBar", "Could not move the bookmarks") },
  { id: "space.previous", title: "Previous Space", scope: "main", defaultBinding: "Mod+Alt+ArrowUp", bus: "nav:previousSpace", run: () => runBusCommand("nav:previousSpace", "Could not open the Space") },
  { id: "palette.open", title: "Command palette", scope: "main", defaultBinding: "Mod+K", run: () => useStore.getState().setPaletteOpen(true) },
  { id: "space.next", title: "Next Space", scope: "main", defaultBinding: "Mod+Alt+ArrowDown", bus: "nav:nextSpace", run: () => runBusCommand("nav:nextSpace", "Could not open the Space") },
  { id: "list.previous", title: "Previous List", scope: "main", defaultBinding: "Mod+Alt+[", bus: "nav:previousList", run: () => runBusCommand("nav:previousList", "Could not open the list") },
  { id: "list.next", title: "Next List", scope: "main", defaultBinding: "Mod+Alt+]", bus: "nav:nextList", run: () => runBusCommand("nav:nextList", "Could not open the list") },
  ...VIEW_KEY_COMMANDS,
  ...TAB_KEY_COMMANDS,
  ...PAGE_ACTION_COMMANDS,
  ...ISSUE_KEY_COMMANDS,
  ...ACTIVITY_KEY_COMMANDS,
  ...INBOX_KEY_COMMANDS,
  { id: "settings.close", title: "Close Settings", scope: "settings", defaultBinding: "Escape", when: escapeIsFree, run: () => runBusCommand("window:close", "Could not close the window") },
  { id: "settings.search", title: "Search Settings", scope: "settings", defaultBinding: "Mod+F", run: () => document.querySelector<HTMLInputElement>(".settings-nav-search")?.focus() },
];

/** Every window registers every command, so Settings can list them; a scope keeps a key to its window. */
export function installCommands(windowName: WindowName) {
  currentWindow = windowName;
  registerCoreScopes();
  registerCommands(APP_COMMANDS);
}

/** A context menu takes its own keys. */
const inMenu = (target: EventTarget | null) => target instanceof Element && !!target.closest('[role="menu"]');

/** ↵ and Space activate the focused button, link or checkbox rather than a command. */
function activatesControl(e: KeyboardEvent): boolean {
  if (e.metaKey || e.ctrlKey || e.altKey || e.shiftKey || (e.key !== "Enter" && e.key !== " ")) return false;
  return e.target instanceof Element && !!e.target.closest('button, a[href], input[type="checkbox"], [role="button"], [role="option"]');
}

/** The palette takes every key of the window behind it; a sheet or popover takes the keys without ⌘, ⌃ or ⌥, so a
 *  letter never changes the issue behind it. Escape keeps its own rules. */
function takenByOverlay(c: Command, e: KeyboardEvent): boolean {
  if (c.scope !== "main") return false;
  if (useStore.getState().paletteOpen) return true;
  const plain = !e.metaKey && !e.ctrlKey && !e.altKey && e.key !== "Escape";
  return plain && document.querySelector('[role="dialog"], [role="alertdialog"]') !== null;
}

/** Capture-phase keydown handler for the window. */
function handleKeydown(e: KeyboardEvent) {
  if (e.isComposing || isRecordingTarget(e.target) || activatesControl(e) || inMenu(e.target)) return;
  const c = resolveKeydown(e, activeScopes());
  if (!c || takenByOverlay(c, e)) return;
  e.preventDefault();
  e.stopPropagation();
  // A held key is swallowed rather than passed on, so the native menu key equivalent does not repeat it either.
  if (e.repeat) return;
  void c.run();
}

/** Routes the window's keys to the commands while mounted, with the user's overrides from Rust (`get_keybindings`,
 *  then `keybindings_changed`). */
export function useCommandKeys() {
  useEffect(() => {
    void api.getKeybindings().then(setOverrides, () => {});
    const unlisten = api.listen("keybindings_changed", setOverrides);
    window.addEventListener("keydown", handleKeydown, true);
    return () => {
      void unlisten.then((fn) => fn()).catch(() => {});
      window.removeEventListener("keydown", handleKeydown, true);
    };
  }, []);
}
