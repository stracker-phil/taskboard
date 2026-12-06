import { type RefObject, type UIEvent, useCallback, useEffect, useLayoutEffect, useState } from "react";
import { useAutosave } from "@burrow/ui";
import { fail } from "../state/requests";
import { narrowingKey } from "../state/slices/narrowing";
import { useStore } from "../state/store";

const SCROLL_SAVE_MS = 150;
const SCROLL_MAX_WAIT_MS = 1000;

interface Scroll {
  listId: number;
  viewId: number;
  scrollTop: number;
}

/** Keeps a view's scroll in its place without writing the store on every scroll event: a moment after the
 *  scrolling stops, at least every second while it goes on, and when the view changes or unmounts. Scrolls back
 *  there once the place has loaded. */
export function useRememberedScroll(listId: number, viewId: number, scrollRef: RefObject<HTMLElement | null>) {
  const key = narrowingKey(listId, viewId);
  const loaded = useStore((s) => key in s.places);

  const { change, flush } = useAutosave<Scroll>({
    delayMs: SCROLL_SAVE_MS,
    maxWaitMs: SCROLL_MAX_WAIT_MS,
    save: (scroll) => {
      useStore.getState().updatePlace(scroll.listId, scroll.viewId, { scrollTop: scroll.scrollTop });
      return Promise.resolve();
    },
    onError: (e) => fail(e, "Could not remember where you were"),
  });
  // `key` makes a view change save the old view's pending scroll at once.
  useEffect(() => () => void flush(), [flush, key]);

  const onScroll = useCallback(
    (e: UIEvent<HTMLElement>) => change({ listId, viewId, scrollTop: e.currentTarget.scrollTop }),
    [change, listId, viewId],
  );

  const [restored, setRestored] = useState(false);
  useLayoutEffect(() => {
    if (!loaded || restored || !scrollRef.current) return;
    scrollRef.current.scrollTop = useStore.getState().places[key]?.scrollTop ?? 0;
    setRestored(true);
  }, [loaded, restored, key, scrollRef]);

  return onScroll;
}
