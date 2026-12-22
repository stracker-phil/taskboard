import { useMemo } from "react";
import { QueryClientProvider, type QueryClient } from "@tanstack/react-query";
import { SettingsWindow, useAppearance, useSettingsRoute } from "@burrow/ui";
import { api } from "../../api";
import { useCommandKeys } from "../../commands";
import { AppWindow } from "../../components/AppWindow";
import { settingsPages } from "../../components/settings/pages";
import { queryClient as defaultClient } from "../../queries/queryClient";
import { useMenuKeys, useSettings } from "../../queries/settings";
import { useEvents } from "../../queries/useEvents";

/** `space:<projectId>`, from links made before detail pages, is the Space's detail page. */
const currentAddress = (id: string) => (id.startsWith("space:") ? `spaces/${id.slice("space:".length)}` : id);

const listenForOpen = (open: (id: string) => void) => api.listen("open_settings", (id) => open(currentAddress(id)));

/** The page or row Rust opened the window at. */
function openedAt(): string | undefined {
  const page = new URLSearchParams(window.location.search).get("page");
  return page ? currentAddress(page) : undefined;
}

function SettingsRoot() {
  const { data: menuKeys } = useMenuKeys();
  const pages = useMemo(() => settingsPages(menuKeys ?? []), [menuKeys]);
  const { page, onPageChange, reveal } = useSettingsRoute(pages, { initial: openedAt(), listen: listenForOpen });
  useCommandKeys();
  useEvents();
  const { data: settings } = useSettings();
  useAppearance(settings?.appearance, settings?.accent);
  return <SettingsWindow pages={pages} page={page} onPageChange={onPageChange} reveal={reveal} />;
}

/** The Settings window's page; tests pass a fresh query client. */
export function SettingsApp({ client = defaultClient }: { client?: QueryClient }) {
  return (
    <QueryClientProvider client={client}>
      <AppWindow>
        <SettingsRoot />
      </AppWindow>
    </QueryClientProvider>
  );
}
