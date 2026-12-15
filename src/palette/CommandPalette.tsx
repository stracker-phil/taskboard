import { keepPreviousData, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useMemo, useState, type KeyboardEvent } from "react";
import { api, type IssueHit } from "../api";
import { useNav, useNavGo, useNavOpenIssue, useSidebar } from "../queries/sidebar";
import { openTarget, type OpenTarget, useOpenPlace } from "../shell/openInTab";
import { runBusCommand } from "../state/requests";
import { useStore } from "../state/store";
import { useIssueActions } from "../views/list/useIssueActions";
import { collectCommands, snapshotPage, type PaletteCommand } from "./commands";
import { PaletteFooter, rowOf, type Item } from "./PaletteRows";
import { parsePrefix, PREFIXES, SCOPES, type Prefix } from "./prefixes";
import { Palette, ranked, type PaletteRow, type PaletteRunEvent } from "@burrow/ui";
import { saveSearch } from "./saveSearch";
import { runVia } from "../usage/usage";

/** Without a prefix at most this many commands show, so issues and lists stay in sight. */
const COMMAND_LIMIT = 6;
/** Searches once typing pauses, like the toolbar's text filter. */
const DEBOUNCE_MS = 80;
/** Every searched prefix is its own entry: unused ones go soon. */
const RESULTS_GC_MS = 15_000;
const MENU_COMMANDS_KEY = ["menuCommands"];
const SAVED_SEARCHES_KEY = ["savedSearches"];
const RECENT_SEARCHES_KEY = ["recentSearches"];
const SEARCHES_FAILURE = "Could not load the searches";

/** `value` once it has stopped changing for `DEBOUNCE_MS`. */
function useSettled(value: string): string {
  const [settled, setSettled] = useState(value);
  useEffect(() => {
    const timer = setTimeout(() => setSettled(value), DEBOUNCE_MS);
    return () => clearTimeout(timer);
  }, [value]);
  return settled;
}

interface Section {
  heading: string;
  items: Item[];
}

/** Commands grouped under their menus while nothing is typed, else one list, best match first. */
function commandSections(commands: PaletteCommand[], query: string): Section[] {
  const items = (list: PaletteCommand[]) => list.map((command): Item => ({ kind: "command", command }));
  if (query) return [{ heading: "Commands", items: items(ranked(commands, query, (c) => [c.label, `${c.section} ${c.detail ?? ""}`])) }];
  const sections = new Map<string, PaletteCommand[]>();
  for (const command of commands) sections.set(command.section, [...(sections.get(command.section) ?? []), command]);
  return [...sections].map(([heading, list]) => ({ heading, items: items(list) }));
}

/** ⌘K over a dimmed window (artboard 7): issues, filter lists and commands; `>`, `#` and `/` narrow it to one kind. */
export function CommandPalette() {
  const open = useStore((s) => s.paletteOpen);
  const text = useStore((s) => s.paletteText);
  // A link that opens the palette again with other text starts it afresh.
  return open ? <PaletteSheet key={text} initialText={text} /> : null;
}


function PaletteSheet({ initialText }: { initialText: string }) {
  const close = useStore((s) => s.setPaletteOpen);
  const updatePlace = useStore((s) => s.updatePlace);
  const loadPlace = useStore((s) => s.loadPlace);
  const showIssue = useStore((s) => s.openIssue);
  const [text, setText] = useState(initialText);
  // Before the palette is on screen, while the page still has the focus it had.
  const [page] = useState(snapshotPage);
  const { data: tree } = useSidebar();
  const { data: nav } = useNav();
  const client = useQueryClient();
  const go = useNavGo();
  const openAt = useNavOpenIssue();
  const actions = useIssueActions();
  const openPlace = useOpenPlace();

  const { prefix, query } = parsePrefix(text);
  const mode = prefix?.mode ?? null;
  const settledText = useSettled(text);
  const settled = parsePrefix(settledText);
  const scope = searchScope(settled.prefix);
  const { data: results, isFetching, isPlaceholderData, isError } = useQuery({
    queryKey: ["palette", scope, settled.query],
    queryFn: () => api.paletteQuery(settled.query, scope),
    enabled: searches(settled.prefix, settled.query),
    placeholderData: keepPreviousData,
    gcTime: RESULTS_GC_MS,
    // Asked per keystroke: a failure keeps the last rows and holds back Return, not a toast per letter.
    meta: { quiet: true },
  });
  // The previous text's results show until this text's arrive; Return waits for them, and after a failure for
  // the next text.
  const loading = searches(prefix, query) && (settledText !== text || isFetching || isPlaceholderData || isError);
  const { data: menu } = useQuery({ queryKey: MENU_COMMANDS_KEY, queryFn: api.menuCommands, meta: { failure: "Could not load the menu commands" } });
  const commands = useMemo(() => collectCommands(menu ?? [], page), [menu, page]);
  // Lists change elsewhere (⌘S, the sidebar), so every opening asks again; the empty palette waits for both
  // answers and shows its sections at once, so "Narrow to" never moves down under the pointer.
  const savedQuery = useQuery({ queryKey: SAVED_SEARCHES_KEY, queryFn: api.savedSearches, refetchOnMount: "always", meta: { failure: SEARCHES_FAILURE } });
  const recentQuery = useQuery({ queryKey: RECENT_SEARCHES_KEY, queryFn: api.recentSearches, refetchOnMount: "always", meta: { failure: SEARCHES_FAILURE } });
  const searchesShown = savedQuery.isFetchedAfterMount && recentQuery.isFetchedAfterMount;
  const saved = savedQuery.data ?? [];
  const recent = recentQuery.data ?? [];

  const issues = (mode === null || mode === "issues") && query ? (results?.issues ?? []) : [];
  const lists = (mode === null || mode === "lists") && (query || mode === "lists") ? (results?.lists ?? []) : [];
  const views = (mode === null || mode === "lists") && query ? (results?.views ?? []) : [];
  // ⌘↩ and ⌘C act on the highlighted issue, elsewhere on the one highlighted last, else on the first.
  const [highlightedIssueId, setHighlightedIssueId] = useState<string | null>(null);
  const targetIssue = issues.find((hit) => hit.id === highlightedIssueId) ?? issues.at(0);

  const own: PaletteCommand[] = [];
  const openInJira = actions.openInJira;
  if (targetIssue && openInJira) own.push({ id: "jira", label: `Open ${targetIssue.key} in Jira`, section: "Issue", shortcut: "⌘↩", run: () => openInJira(targetIssue.key) });
  const canSave = query !== "" && (mode === null || mode === "issues");
  const save = () => void saveSearch(query, tree, nav, (id) => go(id));
  if (canSave) own.push({ id: "save", label: `Save “${query}” as a filter list`, section: "List", shortcut: "⌘S", run: save });

  const sections: Section[] = [];
  const add = (heading: string, items: Item[]) => {
    if (items.length > 0) sections.push({ heading, items });
  };
  if (mode === "commands") sections.push(...commandSections(commands, query));
  else if (mode === null && !query) {
    if (searchesShown) {
      add("Recent Searches", recent.map((text): Item => ({ kind: "recent", text })));
      add("Saved Searches", saved.map((search): Item => ({ kind: "saved", saved: search })));
      add("Narrow to", PREFIXES.map((p): Item => ({ kind: "prefix", prefix: p })));
    }
  } else {
    add("Issues", issues.map((hit): Item => ({ kind: "issue", hit })));
    add(mode === "lists" ? "Lists" : "Filter lists", [...lists.map((hit): Item => ({ kind: "list", hit })), ...views.map((hit): Item => ({ kind: "view", hit }))]);
    const found = mode === null ? ranked(commands, query, (c) => [c.label, `${c.section} ${c.detail ?? ""}`]).slice(0, COMMAND_LIMIT) : [];
    add("Commands", [...own, ...found].map((command): Item => ({ kind: "command", command })));
  }
  const rowSections = sections.map((section) => ({
    caption: section.heading,
    rows: section.items.map((item) => ({ item, row: rowOf(item, tree, mode !== "commands" || query !== "") })),
  }));
  const itemOf = new Map(rowSections.flatMap((section) => section.rows.map(({ item, row }) => [row.id, item] as const)));
  const activeItem = (row: PaletteRow | null) => (row ? itemOf.get(row.id) : undefined);
  const issueFor = (item: Item | undefined) => (item?.kind === "issue" ? item.hit : targetIssue);
  const onHighlight = (row: PaletteRow | null) => {
    const item = activeItem(row);
    if (item?.kind === "issue") setHighlightedIssueId(item.hit.id);
  };
  const shown = sections.flatMap((section) => section.items);
  const shownOf = (...kinds: Item["kind"][]) => shown.filter((item) => kinds.includes(item.kind)).length;
  const counts = [plural(shownOf("issue"), "issue"), plural(shownOf("list", "view"), "list"), plural(shownOf("command"), "command")].filter(Boolean).join(" · ");

  const dismiss = () => close(false);
  const toJira = (hit: IssueHit | undefined) => {
    if (!hit || !openInJira) return;
    dismiss();
    openInJira(hit.key);
  };

  /** In the full Issue view, over its Space's last view (where the row stays selected). */
  const openIssue = async (hit: IssueHit) => {
    const space = tree?.spaces.find((s) => s.projectId === hit.projectId);
    dismiss();
    if (!space) return;
    const location = await openAt(space.listId, hit.id);
    if (!location) return;
    await loadPlace(location.listId, location.viewId);
    updatePlace(location.listId, location.viewId, { selectedId: hit.id, peekOpen: false });
    showIssue(hit.id, { listId: location.listId, viewId: location.viewId });
  };
  // A search that led to an issue or a list is worth offering again.
  const remember = () => {
    if (query && mode !== "commands") void api.searchRemember(query).then((list) => client.setQueryData(RECENT_SEARCHES_KEY, list), () => {});
  };
  // A list, a view or a saved search opens where the click says (ADR 0050); an issue's ⌘ means Jira.
  const run = async (item: Item, target: OpenTarget) => {
    if (item.kind === "prefix") return setText(item.prefix.char);
    if (item.kind === "recent") return setText(item.text);
    if (item.kind === "issue" || item.kind === "list" || item.kind === "view") remember();
    if (item.kind === "issue") return openIssue(item.hit);
    dismiss();
    if (item.kind === "list") return openPlace(item.hit.id, null, target);
    if (item.kind === "view") return openPlace(item.hit.list.id, item.hit.viewId, target);
    if (item.kind === "saved") return openPlace(item.saved.listId, null, target);
    return runVia("palette", item.command.run);
  };

  const onRun = (row: PaletteRow, event: PaletteRunEvent) => {
    const item = itemOf.get(row.id);
    if (!item) return;
    if (event.metaKey && item.kind === "issue") return toJira(item.hit);
    if (event.altKey && item.kind === "saved") return setText(item.saved.text);
    void run(item, openTarget(event));
  };

  const onKeyDown = (e: KeyboardEvent<HTMLElement>, row: PaletteRow | null) => {
    const item = activeItem(row);
    const issue = issueFor(item);
    const mod = e.metaKey || e.ctrlKey;
    const key = e.key.toLowerCase();
    const claim = () => {
      e.preventDefault();
      e.stopPropagation();
    };
    if (e.key === "Enter" && e.altKey && item?.kind === "saved") {
      claim();
      setText(item.saved.text);
    } else if (e.key === "Backspace" && mod && text === "" && item?.kind === "recent") {
      claim();
      void api.searchForget(item.text).then((list) => client.setQueryData(RECENT_SEARCHES_KEY, list), () => {});
    } else if (e.key === "Enter" && mod) {
      claim();
      if (!loading) toJira(issue);
    } else if (mod && key === "c" && issue && (window.getSelection()?.isCollapsed ?? true) && isCaretOnly(e.target)) {
      claim();
      actions.copyKey(issue.key);
    } else if (mod && key === "s" && canSave) {
      claim();
      dismiss();
      save();
    } else if (mod && key === "r") {
      claim();
      dismiss();
      runBusCommand("sync:refresh", "Could not refresh");
    }
  };

  return (
    <Palette
      query={text}
      sections={rowSections.map(({ caption, rows }) => ({ caption, rows: rows.map(({ row }) => row) }))}
      loading={loading}
      onQueryChange={setText}
      onRun={onRun}
      onClose={dismiss}
      onKeyDown={onKeyDown}
      onHighlight={onHighlight}
      aside={counts || undefined}
      texts={{
        placeholder: prefix?.placeholder ?? "Search issues, lists and commands",
        // A bare prefix has nothing to find yet: say what it searches.
        empty: prefix && !query ? prefix.placeholder : "No results",
      }}
      footer={(row) => {
        const item = activeItem(row);
        return <PaletteFooter prefix={prefix} onPick={setText} active={item} issue={issueFor(item)} />;
      }}
    />
  );
}

const plural = (count: number, word: string) => (count > 0 ? `${count} ${word}${count === 1 ? "" : "s"}` : "");

const searchScope = (prefix: Prefix | null) => (prefix && prefix.mode !== "commands" ? SCOPES[prefix.mode] : "all");

/** Whether the text asks Rust for results: commands never do, and an empty query does only under the lists prefix. */
const searches = (prefix: Prefix | null, query: string) => prefix?.mode !== "commands" && (query !== "" || searchScope(prefix) === "lists");

/** ⌘C copies the issue key only while the field has no selected text to copy. */
function isCaretOnly(target: EventTarget) {
  return !(target instanceof HTMLInputElement) || target.selectionStart === target.selectionEnd;
}
