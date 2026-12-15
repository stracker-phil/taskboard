import { useCallback, useEffect, useMemo, useState } from "react";
import { QueryClientProvider, type QueryClient } from "@tanstack/react-query";
import { api } from "../../api";
import { useCommandKeys } from "../../commands";
import { SETTINGS_PAGES, settingsPages } from "../../components/settings/pages";
import {
  ConfirmHost,
  MenuHost,
  resolveSettingsTarget,
  SettingsWindow,
  TooltipHost,
  trackWindowFocus,
  useAppearance,
  type SettingsReveal,
} from "@burrow/ui";
import { Toasts } from "../../components/Toasts";
import { useErrorToasts } from "../../lib/useErrorToasts";
import { queryClient as defaultClient } from "../../queries/queryClient";
import { useMenuKeys, useSettings } from "../../queries/settings";
import { useEvents } from "../../queries/useEvents";
import { useRecordedOverlays, useRecordedView } from "../../usage/useUsage";

/** What the window shows: a page id or `<page>/<detail>`, and the row to reveal there (a new object per ask). */
interface Shown {
  page: string;
  reveal?: SettingsReveal;
}

/** The page, detail or row an id names; `space:<projectId>` (links made before detail pages) is the Space's
 *  detail page. */
function shownFor(id: string | undefined): Shown {
  const address = id?.startsWith("space:") ? `spaces/${id.slice("space:".length)}` : id;
  const target = resolveSettingsTarget(SETTINGS_PAGES, address);
  return { page: target?.page ?? "", reveal: target?.row ? { row: target.row } : undefined };
}

/** The page or row Rust opened the window at (`?page=`); later ones arrive as `open_settings`. */
const initialShown = () => shownFor(new URLSearchParams(window.location.search).get("page") ?? undefined);

/** Shows the pages and rows Rust asks for. */
function useOpenSettingsEvents(open: (id: string) => void) {
  useEffect(() => {
    const unlisten = api.listen("open_settings", open);
    return () => void unlisten.then((fn) => fn()).catch(() => {});
  }, [open]);
}

function SettingsRoot() {
  const [shown, setShown] = useState(initialShown);
  const { data: menuKeys } = useMenuKeys();
  const pages = useMemo(() => settingsPages(menuKeys ?? []), [menuKeys]);
  const openId = useCallback((id: string) => setShown(shownFor(id)), []);
  const openPage = useCallback((page: string) => setShown({ page }), []);
  useOpenSettingsEvents(openId);
  useCommandKeys();
  useEvents();
  const { data: settings } = useSettings();
  useAppearance(settings?.appearance, settings?.accent);
  useErrorToasts();
  useEffect(trackWindowFocus, []);
  // The page only: a detail page's part is an id.
  useRecordedView(shown.page && `settings/${shown.page.split("/")[0]}`);
  useRecordedOverlays();

  return (
    <>
      <SettingsWindow pages={pages} page={shown.page} onPageChange={openPage} reveal={shown.reveal} />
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
