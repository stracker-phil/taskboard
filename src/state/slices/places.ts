import { api, type ViewPlace } from "../../api";
import { fail } from "../requests";
import type { Slice } from "../store";
import { narrowingKey } from "./narrowing";

/** Where the owner left each view: open groups, scroll, the selected row and its peek (closed on leaving the
 *  view, `shell/Window.tsx`). Rust keeps it across restarts (`places.json`); changes save a moment after the last one. */
export interface PlacesSlice {
  /** By `narrowingKey`; a view is here once its saved place has loaded. */
  places: Record<string, ViewPlace>;
  loadPlace: (listId: number, viewId: number) => Promise<void>;
  updatePlace: (listId: number, viewId: number, patch: Partial<ViewPlace>) => void;
}

export const EMPTY_PLACE: ViewPlace = { scrollTop: 0, toggled: {}, collapsedParents: [], selectedId: null, peekOpen: false };

const SAVE_DELAY_MS = 300;
/** Steady changes (a long scroll) still save this often. */
const SAVE_MAX_WAIT_MS = 2000;
type Timer = ReturnType<typeof setTimeout>;
const pending = new Map<string, { pause: Timer; deadline: Timer }>();

/** Saves a moment after the last call; a deadline set by the first unsaved call keeps running. */
function scheduleSave(key: string, save: () => void) {
  const run = () => {
    const timers = pending.get(key);
    clearTimeout(timers?.pause);
    clearTimeout(timers?.deadline);
    pending.delete(key);
    save();
  };
  const timers = pending.get(key);
  clearTimeout(timers?.pause);
  pending.set(key, { pause: setTimeout(run, SAVE_DELAY_MS), deadline: timers?.deadline ?? setTimeout(run, SAVE_MAX_WAIT_MS) });
}

export const placesSlice: Slice<PlacesSlice> = {
  create: (set, get) => ({
    places: {},
    async loadPlace(listId, viewId) {
      const key = narrowingKey(listId, viewId);
      if (key in get().places) return;
      let saved: ViewPlace | null = null;
      try {
        saved = await api.placeGet(listId, viewId);
      } catch (e) {
        fail(e, "Could not restore where you were in this view");
      }
      // A change made while loading wins over the saved place.
      set((s) => (key in s.places ? s : { places: { ...s.places, [key]: saved ?? EMPTY_PLACE } }));
    },
    updatePlace(listId, viewId, patch) {
      const key = narrowingKey(listId, viewId);
      set((s) => ({ places: { ...s.places, [key]: { ...(s.places[key] ?? EMPTY_PLACE), ...patch } } }));
      scheduleSave(key, () => {
        const place = get().places[key];
        if (place) void api.placeSet(listId, viewId, place).catch((e: unknown) => fail(e, "Could not remember where you were"));
      });
    },
  }),
};
