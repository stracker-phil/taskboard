import { useMemo } from "react";
import { bindingOf, chordLabel, usePageCommands, withKey } from "@burrow/ui";

/** The current key of a command (`⇧⌘M`, or "" when it has none) and a tooltip helper that appends it:
 *  `title("Only my issues", "toolbar.me")` → "Only my issues (⇧⌘M)". Both follow Settings → Shortcuts. */
export function useShortcuts() {
  const commands = usePageCommands();
  // New helpers whenever a key changes (the list is replaced then), so memoized users render again.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  return useMemo(() => ({ key: (id: string) => chordLabel(bindingOf(id)), title: (label: string, id: string) => withKey(label, id) }), [commands]);
}
