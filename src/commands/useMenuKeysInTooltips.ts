import { useEffect } from "react";
import { setMenuKeys } from "@burrow/ui";
import { useMenuKeys } from "../queries/settings";

/** Hands the app menu's keys to Burrow, so a tooltip of a command only the menu runs (`app:settings`) shows its key. */
export function useMenuKeysInTooltips() {
  const { data: menuKeys } = useMenuKeys();
  useEffect(() => {
    if (menuKeys) setMenuKeys(Object.fromEntries(menuKeys.map((key) => [key.command, key.key])));
  }, [menuKeys]);
}
