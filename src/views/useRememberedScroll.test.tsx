import { useRef } from "react";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { narrowingKey } from "../state/slices/narrowing";
import { EMPTY_PLACE } from "../state/slices/places";
import { resetStore, useStore } from "../state/store";
import { restoreDocumentVisibility, setDocumentVisibility } from "../test/visibility";
import { useRememberedScroll } from "./useRememberedScroll";

const mocked = vi.mocked(api, true);

function Scroller({ listId, viewId }: { listId: number; viewId: number }) {
  const ref = useRef<HTMLDivElement>(null);
  const onScroll = useRememberedScroll(listId, viewId, ref);
  return <div ref={ref} onScroll={onScroll} role="region" aria-label="Rows" />;
}

const OLD = narrowingKey(11, 101);
const NEW = narrowingKey(11, 102);
const stored = (key: string) => useStore.getState().places[key]?.scrollTop;

const scrollTo = (top: number) => {
  const rows = screen.getByRole("region", { name: "Rows" });
  rows.scrollTop = top;
  fireEvent.scroll(rows);
};
const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));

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

describe("useRememberedScroll", () => {
  it("stores the scroll position 150ms after scrolling stops", async () => {
    render(<Scroller listId={11} viewId={101} />);

    scrollTo(480);
    await pass(149);
    expect(stored(OLD)).toBeUndefined();

    await pass(1);
    expect(stored(OLD)).toBe(480);
  });

  it("stores the scroll position within 1s of steady scrolling", async () => {
    render(<Scroller listId={11} viewId={101} />);

    for (let i = 1; i <= 9; i++) {
      scrollTo(i * 100);
      await pass(100);
    }
    expect(stored(OLD)).toBeUndefined();

    scrollTo(1000);
    await pass(100);
    expect(stored(OLD)).toBe(1000);
  });

  it("stores a pending scroll under the old view when the view changes", async () => {
    const { rerender } = render(<Scroller listId={11} viewId={101} />);

    scrollTo(400);
    rerender(<Scroller listId={11} viewId={102} />);
    await pass(0);

    expect(stored(OLD)).toBe(400);
    expect(stored(NEW)).toBeUndefined();

    await pass(1000);
    expect(stored(NEW)).toBeUndefined();
  });

  it("stores a pending scroll when the view unmounts", async () => {
    const { unmount } = render(<Scroller listId={11} viewId={101} />);

    scrollTo(250);
    unmount();
    await pass(0);

    expect(stored(OLD)).toBe(250);
  });

  it("saves a scroll made just before the window hides without waiting for a timer", async () => {
    render(<Scroller listId={11} viewId={103} />);

    scrollTo(360);
    act(() => setDocumentVisibility("hidden"));
    await pass(0);

    expect(mocked.placeSet).toHaveBeenCalledWith(11, 103, { ...EMPTY_PLACE, scrollTop: 360 });
  });

  it("scrolls back to the saved position once the place has loaded", async () => {
    render(<Scroller listId={11} viewId={101} />);
    const rows = screen.getByRole("region", { name: "Rows" });
    expect(rows.scrollTop).toBe(0);

    await act(async () => {
      useStore.setState({ places: { [OLD]: { ...EMPTY_PLACE, scrollTop: 320 } } });
    });

    expect(rows.scrollTop).toBe(320);
  });
});
