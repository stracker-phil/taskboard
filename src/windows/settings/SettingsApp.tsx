import { useCallback, useEffect, useState } from "react";
import { QueryClientProvider, type QueryClient } from "@tanstack/react-query";
import { api } from "../../api";
import { useCommandKeys } from "../../commands";
import { SettingsWindow, type SettingsRequest } from "../../components/settings/SettingsWindow";
import { ConfirmHost, MenuHost, TooltipHost, trackWindowFocus, useAppearance } from "@burrow/ui";
import { Toasts } from "../../components/Toasts";
import { useErrorToasts } from "../../lib/useErrorToasts";
import { queryClient as defaultClient } from "../../queries/queryClient";
import { useSettings } from "../../queries/settings";
import { useEvents } from "../../queries/useEvents";

/** The page or row Rust opened the window at (`?page=`); later ones arrive as `open_settings`. */
function initialRequest(): SettingsRequest {
  return { id: new URLSearchParams(window.location.search).get("page") ?? undefined };
}

/** Shows the pages and rows Rust asks for. */
function useOpenSettings(open: (id: string) => void) {
  useEffect(() => {
    const unlisten = api.listen("open_settings", open);
    return () => void unlisten.then((fn) => fn()).catch(() => {});
  }, [open]);
}

function SettingsRoot() {
  const [request, setRequest] = useState(initialRequest);
  const open = useCallback((id: string) => setRequest({ id }), []);
  useOpenSettings(open);
  useCommandKeys();
  useEvents();
  const { data: settings } = useSettings();
  useAppearance(settings?.appearance, settings?.accent);
  useErrorToasts();
  useEffect(trackWindowFocus, []);

  return (
    <>
      <SettingsWindow request={request} onOpen={open} />
      <Toasts />
      <TooltipHost />
      <MenuHost />
      <ConfirmHost />
    </>
  );
}

/** The Settings window's page; tests pass a fresh query client. */
export function SettingsApp({ client = defaultClient }: { client?: QueryClient }) {
  return (
    <QueryClientProvider client={client}>
      <SettingsRoot />
    </QueryClientProvider>
  );
}
