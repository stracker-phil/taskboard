import { createContext } from "react";

/** Opens a Settings page or a detail page by its address (`spaces/<projectId>`), for a row that is more than
 *  @burrow/ui's `DrillRow` (a Space's tile and its Move buttons); the Settings window provides it. */
export const OpenSettingsPage = createContext<(page: string) => void>(() => undefined);
