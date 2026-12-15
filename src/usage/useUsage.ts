import { useEffect, useRef } from "react";
import { useOverlays, type Overlay } from "@burrow/ui";
import { recordUsage } from "./usage";

/** Records the kind of page shown (`issue`, `list/board`), each time it changes; null records nothing. */
export function useRecordedView(route: string | null) {
  useEffect(() => {
    if (route) recordUsage({ event: "view", route });
  }, [route]);
}

/** Records each sheet and popover (menus too) opening and closing; tooltips and toasts don't count. */
export function useRecordedOverlays() {
  const overlays = useOverlays();
  const before = useRef<readonly Overlay[]>([]);
  useEffect(() => {
    const shown = overlays.filter((o) => o.kind !== "float");
    for (const o of shown) if (!before.current.includes(o)) recordUsage({ event: "overlay", kind: o.kind, action: "open" });
    for (const o of before.current) if (!shown.includes(o)) recordUsage({ event: "overlay", kind: o.kind, action: "close" });
    before.current = shown;
  }, [overlays]);
}
