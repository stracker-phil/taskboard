import { useEffect } from "react";
import { api, type LaunchEvent, type Location } from "../api";
import { runPageCommand, runVia, toast, useLaunchEvents, useListen } from "@burrow/ui";
import { narrowingKey } from "./slices/narrowing";
import { showError } from "./requests";
import { useStore } from "./store";

/** The full Issue view over its origin, with its row selected there, as the palette opens it. */
async function openIssue(id: string, origin: Location) {
  const { loadPlace, updatePlace, openIssue } = useStore.getState();
  await loadPlace(origin.listId, origin.viewId);
  updatePlace(origin.listId, origin.viewId, { selectedId: id, peekOpen: false });
  openIssue(id, origin);
}

/** Sets the current view's Me chip as a draft (ADR 0038), or flips the one it shows when `on` is null. */
async function onlyMine(on: boolean | null) {
  const { location } = await api.navCurrent();
  if (!location) return;
  const key = narrowingKey(location.listId, location.viewId);
  const { narrowings, setNarrowing } = useStore.getState();
  if (on !== null) return setNarrowing(key, { me: on });
  const drafted = narrowings[key]?.me ?? null;
  const shown = drafted ?? (await api.viewsOf(location.listId)).find((v) => v.id === location.viewId)?.onlyMine ?? false;
  setNarrowing(key, { me: !shown });
}

async function handleLaunchEvent(event: LaunchEvent) {
  if (event.type === "error") toast("error", event.message);
  if (event.type === "openIssue") await openIssue(event.id, event.origin);
  if (event.type === "onlyMine") await onlyMine(event.on);
  if (event.type === "search") useStore.getState().setPaletteOpen(true, event.text);
}

const onToggleSidebar = (handler: (payload: unknown) => void) => api.listen("toggle_sidebar", handler);
const onPageCommand = (handler: (id: string) => void) => api.listen("page_command", handler);
const onLaunchError = (e: unknown) => showError(e, "Launch request failed");

/** The main window's state from Rust: loads the window layout, handles launch requests, follows
 *  `toggle_sidebar` (the View menu and the `view:toggleSidebar` bus command) and runs the
 *  page commands of the menus and notification clicks (`page_command`). */
export function useAppEvents() {
  useLaunchEvents<LaunchEvent>({
    listen: (handle) => api.listen("launch", handle),
    ready: api.launchListen,
    handle: handleLaunchEvent,
    onError: onLaunchError,
  });
  useListen(onToggleSidebar, () => useStore.getState().toggleSidebar());
  useListen(onPageCommand, (id) => void runVia(null, () => runPageCommand(id)));
  useEffect(() => void useStore.getState().loadUiState(), []);
}
