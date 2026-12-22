import { createAutosave, type StandingAutosave } from "@burrow/ui";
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

const saves = new Map<string, StandingAutosave<ViewPlace>>();

function autosaveFor(key: string, listId: number, viewId: number): StandingAutosave<ViewPlace> {
  const known = saves.get(key);
  if (known) return known;
  const autosave = createAutosave<ViewPlace>({
    delayMs: SAVE_DELAY_MS,
    maxWaitMs: SAVE_MAX_WAIT_MS,
    save: (place) => api.placeSet(listId, viewId, place),
    onError: (e) => fail(e, "Could not remember where you were"),
  });
  saves.set(key, autosave);
  return autosave;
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
      const place = { ...(get().places[key] ?? EMPTY_PLACE), ...patch };
      set((s) => ({ places: { ...s.places, [key]: place } }));
      const autosave = autosaveFor(key, listId, viewId);
      autosave.change(place);
      // The last scroll arrives here after the window hid, when the autosave has already saved.
      if (document.visibilityState === "hidden") void autosave.flush();
    },
  }),
};
