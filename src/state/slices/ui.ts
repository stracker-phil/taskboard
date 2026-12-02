import { api, type ActivityFilter } from "../../api";
import { fail } from "../requests";
import type { Slice } from "../store";

export interface UiSlice {
  /** The main window's sidebar is hidden (`ui_state.json` `sidebarHidden`). */
  sidebarHidden: boolean;
  /** The Issue view's activity column (`activityWidth`); null is the default. */
  activityWidth: number | null;
  /** What the Issue view's activity column shows (`activityFilter`); every issue opens with it. */
  activityFilter: ActivityFilter;
  loadUiState: () => Promise<void>;
  toggleSidebar: () => void;
  setActivityWidth: (width: number) => void;
  setActivityFilter: (filter: ActivityFilter) => void;
}

/** The window layout only: Rust keeps the stored recent searches whatever this sends for them. */
function saveUiState({ sidebarHidden, activityWidth, activityFilter }: UiSlice) {
  void api.setUiState({ sidebarHidden, activityWidth, activityFilter, recentSearches: [] }).catch((e) => fail(e, "Could not save the window layout"));
}

export const uiSlice: Slice<UiSlice> = {
  create: (set, get) => ({
    sidebarHidden: false,
    activityWidth: null,
    activityFilter: "all",

    async loadUiState() {
      try {
        const ui = await api.getUiState();
        set({ sidebarHidden: ui.sidebarHidden, activityWidth: ui.activityWidth, activityFilter: ui.activityFilter });
      } catch (e) {
        fail(e, "Could not load the window layout");
      }
    },

    toggleSidebar() {
      set({ sidebarHidden: !get().sidebarHidden });
      saveUiState(get());
    },

    setActivityWidth(activityWidth) {
      set({ activityWidth });
      saveUiState(get());
    },

    setActivityFilter(activityFilter) {
      set({ activityFilter });
      saveUiState(get());
    },
  }),
};
