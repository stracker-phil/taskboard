import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { shownToasts } from "@burrow/ui";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { api, type ViewPlace } from "../../api";
import { restoreDocumentVisibility, setDocumentVisibility } from "../../test/visibility";
import { resetStore, useStore } from "../store";
import { EMPTY_PLACE } from "./places";

const mocked = vi.mocked(api, true);

const SAVED: ViewPlace = { scrollTop: 320, toggled: { "status:done": true }, collapsedParents: [], selectedId: "10042", peekOpen: true };
const KEY = "11:101";
const place = () => useStore.getState().places[KEY];
const toasts = () => shownToasts().map((t) => [t.kind, t.message]);

beforeEach(() => {
  vi.clearAllMocks();
  vi.useFakeTimers();
  resetStore();
});

afterEach(async () => {
  await vi.runOnlyPendingTimersAsync();
  vi.useRealTimers();
  restoreDocumentVisibility();
});

describe("loadPlace", () => {
  it("stores the place Rust saved for the view", async () => {
    mocked.placeGet.mockResolvedValue(SAVED);

    await useStore.getState().loadPlace(11, 101);

    expect(mocked.placeGet).toHaveBeenCalledWith(11, 101);
    expect(place()).toEqual(SAVED);
  });

  it("starts from the empty place when Rust has none", async () => {
    mocked.placeGet.mockResolvedValue(null);

    await useStore.getState().loadPlace(11, 101);

    expect(place()).toEqual(EMPTY_PLACE);
  });

  it("keeps the places of different views apart", async () => {
    mocked.placeGet.mockImplementation(async (_list, viewId) => (viewId === 101 ? SAVED : null));

    await useStore.getState().loadPlace(11, 101);
    await useStore.getState().loadPlace(11, 102);

    expect(useStore.getState().places).toEqual({ "11:101": SAVED, "11:102": EMPTY_PLACE });
  });

  it("asks Rust once however often the view is loaded", async () => {
    mocked.placeGet.mockResolvedValue(SAVED);

    await useStore.getState().loadPlace(11, 101);
    await useStore.getState().loadPlace(11, 101);

    expect(mocked.placeGet).toHaveBeenCalledTimes(1);
  });

  it("keeps a change made while the place was loading", async () => {
    let finish: (saved: ViewPlace) => void = () => {};
    mocked.placeGet.mockReturnValue(new Promise<ViewPlace>((resolve) => (finish = resolve)));

    const loading = useStore.getState().loadPlace(11, 101);
    useStore.getState().updatePlace(11, 101, { scrollTop: 50 });
    finish(SAVED);
    await loading;

    expect(place()).toEqual({ ...EMPTY_PLACE, scrollTop: 50 });
  });

  it("leaves the view's narrowing alone", async () => {
    mocked.placeGet.mockResolvedValue(SAVED);
    useStore.getState().setNarrowing(KEY, { me: true, text: "login", epic: "10001" });

    await useStore.getState().loadPlace(11, 101);

    expect(useStore.getState().narrowings[KEY]).toMatchObject({ me: true, text: "login", epic: "10001" });
  });

  it("creates no narrowing for a view that had none", async () => {
    mocked.placeGet.mockResolvedValue(SAVED);

    await useStore.getState().loadPlace(11, 101);

    expect(useStore.getState().narrowings).toEqual({});
  });

  it("shows a toast and starts from the empty place when the load fails", async () => {
    mocked.placeGet.mockRejectedValue({ kind: "io", message: "places.json is unreadable", code: null });

    await useStore.getState().loadPlace(11, 101);

    expect(toasts()).toEqual([["error", "Could not restore where you were in this view: places.json is unreadable"]]);
    expect(place()).toEqual(EMPTY_PLACE);
  });
});

describe("updatePlace", () => {
  it("merges the patch into the place at once", async () => {
    mocked.placeGet.mockResolvedValue(SAVED);
    await useStore.getState().loadPlace(11, 101);

    useStore.getState().updatePlace(11, 101, { selectedId: "10043" });

    expect(place()).toEqual({ ...SAVED, selectedId: "10043" });
  });

  it("starts from the empty place for a view that was never loaded", () => {
    useStore.getState().updatePlace(11, 101, { peekOpen: true });

    expect(place()).toEqual({ ...EMPTY_PLACE, peekOpen: true });
  });

  it("saves nothing until 300ms have passed without a change", async () => {
    useStore.getState().updatePlace(11, 101, { scrollTop: 10 });

    await vi.advanceTimersByTimeAsync(299);

    expect(mocked.placeSet).not.toHaveBeenCalled();
  });

  it("saves the merged place to Rust once after a burst of changes", async () => {
    const update = useStore.getState().updatePlace;
    update(11, 101, { scrollTop: 10 });
    await vi.advanceTimersByTimeAsync(200);
    update(11, 101, { scrollTop: 20 });
    await vi.advanceTimersByTimeAsync(200);
    update(11, 101, { selectedId: "10042" });
    await vi.advanceTimersByTimeAsync(300);

    expect(mocked.placeSet).toHaveBeenCalledTimes(1);
    expect(mocked.placeSet).toHaveBeenCalledWith(11, 101, { ...EMPTY_PLACE, scrollTop: 20, selectedId: "10042" });
  });

  it("saves the latest place within 2s of the first unsaved change while changes keep coming", async () => {
    const update = useStore.getState().updatePlace;
    for (let i = 1; i <= 9; i++) {
      update(11, 101, { scrollTop: i * 10 });
      await vi.advanceTimersByTimeAsync(200);
    }
    expect(mocked.placeSet).not.toHaveBeenCalled();

    update(11, 101, { scrollTop: 100 });
    await vi.advanceTimersByTimeAsync(200);

    expect(mocked.placeSet).toHaveBeenCalledWith(11, 101, { ...EMPTY_PLACE, scrollTop: 100 });
  });

  it("saves again after the next quiet period once steady changes were saved", async () => {
    const update = useStore.getState().updatePlace;
    for (let i = 1; i <= 10; i++) {
      update(11, 101, { scrollTop: i * 10 });
      await vi.advanceTimersByTimeAsync(200);
    }
    const saved = { ...EMPTY_PLACE, scrollTop: 999 };

    update(11, 101, { scrollTop: 999 });
    await vi.advanceTimersByTimeAsync(299);
    expect(mocked.placeSet).not.toHaveBeenCalledWith(11, 101, saved);

    await vi.advanceTimersByTimeAsync(1);
    expect(mocked.placeSet).toHaveBeenCalledWith(11, 101, saved);
  });

  it("saves each view's place on its own", async () => {
    useStore.getState().updatePlace(11, 101, { scrollTop: 10 });
    useStore.getState().updatePlace(11, 102, { scrollTop: 20 });

    await vi.advanceTimersByTimeAsync(300);

    expect(mocked.placeSet).toHaveBeenCalledWith(11, 101, { ...EMPTY_PLACE, scrollTop: 10 });
    expect(mocked.placeSet).toHaveBeenCalledWith(11, 102, { ...EMPTY_PLACE, scrollTop: 20 });
  });

  it("saves a waiting place at once when the window hides", async () => {
    useStore.getState().updatePlace(11, 103, { scrollTop: 30 });

    setDocumentVisibility("hidden");
    await vi.advanceTimersByTimeAsync(0);

    expect(mocked.placeSet).toHaveBeenCalledWith(11, 103, { ...EMPTY_PLACE, scrollTop: 30 });
  });

  it("saves a change made while the window is hidden at once", async () => {
    setDocumentVisibility("hidden");

    useStore.getState().updatePlace(11, 104, { scrollTop: 40 });
    await vi.advanceTimersByTimeAsync(0);

    expect(mocked.placeSet).toHaveBeenCalledWith(11, 104, { ...EMPTY_PLACE, scrollTop: 40 });
  });

  it("shows a toast when the save fails", async () => {
    mocked.placeSet.mockRejectedValue({ kind: "io", message: "Disk full", code: null });

    useStore.getState().updatePlace(11, 101, { scrollTop: 10 });
    await vi.advanceTimersByTimeAsync(300);

    expect(toasts()).toEqual([["error", "Could not remember where you were: Disk full"]]);
  });
});
