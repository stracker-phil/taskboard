import { useLayoutEffect } from "react";
import { QueryClientProvider } from "@tanstack/react-query";
import { useCommandKeys } from "./commands";
import { useMenuKeysInTooltips } from "./commands/useMenuKeysInTooltips";
import { AppWindow } from "./components/AppWindow";
import { rememberAppearance, useAppearance } from "@burrow/ui";
import { queryClient } from "./queries/queryClient";
import { useSettings } from "./queries/settings";
import { useShownSpaceAccent } from "./shell/useShownSpaceAccent";
import { CommandPalette } from "./palette/CommandPalette";
import { SpaceSheet } from "./shell/SpaceSheet";
import { usePinExpiry } from "./queries/pins";
import { useEvents } from "./queries/useEvents";
import { MainBody } from "./shell/MainBody";
import { Window } from "./shell/Window";
import { useAppEvents } from "./state/useAppEvents";
import { useStore } from "./state/store";

export default function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <AppWindow>
        <MainWindow />
      </AppWindow>
    </QueryClientProvider>
  );
}

function MainWindow() {
  useAppEvents();
  useCommandKeys();
  useMenuKeysInTooltips();
  useEvents();
  usePinExpiry();
  const { data: settings } = useSettings();
  const spaceAccent = useShownSpaceAccent();
  useAppearance(settings?.appearance, spaceAccent ?? settings?.accent);
  // `useAppearance` remembers the Space's accent it shows; the next window opens in the app's own.
  useLayoutEffect(() => {
    if (settings) rememberAppearance(settings.appearance, settings.accent);
  }, [settings, spaceAccent]);
  const sidebarHidden = useStore((s) => s.sidebarHidden);
  return (
    <>
      <Window sidebarHidden={sidebarHidden}>
        <MainBody />
      </Window>
      <CommandPalette />
      <SpaceSheet />
    </>
  );
}
