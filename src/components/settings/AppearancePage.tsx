import { api, type Accent } from "../../api";
import { useSettings } from "../../queries/settings";
import { attempt } from "../../state/requests";
import { AccentRow, AppearanceRow, Group } from "@burrow/ui";

/** Light, dark or following macOS, and the accent color, for every Taskboard window. */
export function AppearancePage() {
  const { data: settings } = useSettings();
  return (
    <Group>
      <AppearanceRow
        anchor="mode"
        description="Automatic follows macOS."
        value={settings?.appearance ?? null}
        onChange={(appearance) => void attempt(api.appearanceSet(appearance), "Could not change the appearance")}
      />
      <AccentRow
        anchor="accent"
        description="Selection, links and focus. A Space can choose its own."
        value={settings?.accent ?? null}
        onChange={(accent) => void attempt(api.accentSet(accent as Accent), "Could not change the accent color")}
      />
    </Group>
  );
}
