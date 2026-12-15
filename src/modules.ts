/**
 * The frontend's install list: the core first, then one line per module. Removing a module is deleting
 * its folder and its line here; the core never imports a module.
 */
import { setUsageRecorder } from "@burrow/ui";
import { api } from "./api";
import { installCommands, type WindowName } from "./commands";

/** Call once per window, before the first render. */
export function installModules(window: WindowName) {
  setUsageRecorder(api.usageRecord);
  installCommands(window);
}
