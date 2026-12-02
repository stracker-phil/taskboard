import { useRef, useState } from "react";
import { Sidebar as SidebarShell, useHeightGlide } from "@burrow/ui";
import { useModes } from "../../queries/modes";
import { Search } from "lucide-react";
import { api, type SpaceNode } from "../../api";
import { SpacePopover } from "../../components/SpaceEditor";
import { useNav, useNavGo, useSetExpanded, useSidebar } from "../../queries/sidebar";
import { usePageAction } from "../../commands/pageActions";
import { useShortcuts } from "../../commands/useShortcuts";
import { attempt } from "../../state/requests";
import { useStore } from "../../state/store";
import { NEW_LIST_NAME } from "./FilterListTree";
import { findLevel, spaceOf } from "../levels";
import { HomeRows } from "./HomeRows";
import { SidebarFooter } from "./SidebarFooter";
import { SpacesSection } from "./SpacesSection";

/** The main window's sidebar on Burrow's shell: Search fixed on top, Home and the Spaces tree scrolling, the footer. */
export function Sidebar() {
  const { data: tree } = useSidebar();
  const { data: nav } = useNav();
  const open = useNavGo();
  const setExpanded = useSetExpanded();
  const setPaletteOpen = useStore((s) => s.setPaletteOpen);
  const [renamingId, setRenamingId] = useState<number | null>(null);
  const { bookmarksBar } = useModes();
  const rowsRef = useRef<HTMLDivElement>(null);
  const { key, title } = useShortcuts();
  // The Home rows shrink or grow when the bookmarks move to the bar or back.
  useHeightGlide(rowsRef, bookmarksBar);
  // The Space menu's "Client label…" popover opens from here.
  const [editingClient, setEditingClient] = useState<SpaceNode | null>(null);

  const currentId = nav?.location?.listId ?? null;
  const activeSpace = tree && currentId !== null ? spaceOf(findLevel(tree, currentId)) : null;

  const homeOf = (kind: string) => tree?.home.find((node) => node.kind === kind);
  const goTo = (listId: number | undefined) => (listId === undefined ? null : () => void open(listId));
  usePageAction("go.everything", goTo(tree?.everything.id));
  usePageAction("go.pinned", goTo(homeOf("pinned")?.id));
  usePageAction("go.viewed", goTo(homeOf("viewed")?.id));
  // In the current Space (opened and named in place) or, outside any, under Everything.
  const newList = async () => {
    const parent = activeSpace?.listId ?? tree?.everything.id;
    if (parent === undefined) return;
    const id = await attempt(api.listCreate(parent, NEW_LIST_NAME, null), "Could not create the filter list");
    if (id === null) return;
    if (activeSpace && nav && !nav.expanded.includes(activeSpace.listId)) void setExpanded([...nav.expanded, activeSpace.listId]);
    await open(id);
    if (activeSpace) setRenamingId(id);
  };
  usePageAction("list.new", tree ? () => void newList() : null);

  const search = (
    <button type="button" className="sb-search" title={title("Search", "palette.open")} onClick={() => setPaletteOpen(true)}>
      <Search size={15} strokeWidth={2} aria-hidden="true" />
      <span className="sb-search__label">Search</span>
      {key("palette.open") && <kbd className="sb-kbd">{key("palette.open")}</kbd>}
    </button>
  );

  return (
    <SidebarShell header={search} footer={<SidebarFooter />}>
      <div ref={rowsRef} className="sb-rows">
        {tree && (
          <HomeRows
            rows={bookmarksBar ? [tree.everything, ...tree.home.filter((node) => node.kind !== "pinned")] : [tree.everything, ...tree.home, ...tree.pinnedLists]}
            activeId={currentId}
            open={(id) => void open(id)}
          />
        )}
        {tree && nav && (
          <SpacesSection
            spaces={tree.spaces}
            nav={nav}
            activeSpace={activeSpace}
            open={open}
            setExpanded={(ids) => void setExpanded(ids)}
            renamingId={renamingId}
            setRenamingId={setRenamingId}
            onEditClient={setEditingClient}
          />
        )}
      </div>
      {editingClient && <SpacePopover space={editingClient} onClose={() => setEditingClient(null)} />}
    </SidebarShell>
  );
}
