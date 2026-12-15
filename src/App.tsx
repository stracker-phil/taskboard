import { useEffect } from "react";
import { QueryClientProvider } from "@tanstack/react-query";
import { useCommandKeys } from "./commands";
import { useMenuKeysInTooltips } from "./commands/useMenuKeysInTooltips";
import { ConfirmHost, MenuHost, TooltipHost, trackWindowFocus, useAppearance } from "@burrow/ui";
import { Toasts } from "./components/Toasts";
import { useErrorToasts } from "./lib/useErrorToasts";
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
import { useRecordedOverlays } from "./usage/useUsage";

export default function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <MainWindow />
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
  useErrorToasts();
  useEffect(trackWindowFocus, []);
  useRecordedOverlays();
  const sidebarHidden = useStore((s) => s.sidebarHidden);
  return (
    <>
      <Window sidebarHidden={sidebarHidden}>
        <MainBody />
      </Window>
      <CommandPalette />
      <SpaceSheet />
      <TooltipHost />
      <ConfirmHost />
      <MenuHost />
      <Toasts />
    </>
  );
}
