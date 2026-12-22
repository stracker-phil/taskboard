import { act, render, screen, waitFor } from "@testing-library/react";
import { QueryClientProvider, useQuery } from "@tanstack/react-query";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { useInboxState } from "../inbox/inboxState";
import { useInboxCount, useInboxRows } from "../inbox/queries";
import { ConnectionPage } from "../components/settings/jira/ConnectionPage";
import { ProjectsPage } from "../components/settings/jira/ProjectsPage";
import { SyncPage } from "../components/settings/jira/SyncPage";
import { emitEvent } from "../test/apiMock";
import { BERLIN_DAYS, localDays } from "../test/days";
import { connectionView, PROJECTS, projectCounts, syncOverview } from "../test/jira";
import { row, statusStyle, viewData } from "../test/issues";
import { nav as navAt } from "../test/nav";
import { settings } from "../test/settings";
import { restoreDocumentVisibility, setDocumentVisibility } from "../test/visibility";
import { lumenSpace, sidebarTree, space } from "../test/spaces";
import { useModes } from "./modes";
import { useLocalDays } from "./localDays";
import { createQueryClient } from "./queryClient";
import { useIssue, useIssueActivity } from "./issues";
import { useMenuKeys } from "./settings";
import { useNav, useSpaces } from "./sidebar";
import { useEvents } from "./useEvents";
import { MATCH_COUNT_KEY, useFilterOptions, useStatusStyles, useViewRows } from "./views";

const mocked = vi.mocked(api, true);

function Harness() {
  useEvents();
  return (
    <>
      <ConnectionPage />
      <ProjectsPage />
      <SyncPage />
    </>
  );
}

async function renderHarness() {
  render(
    <QueryClientProvider client={createQueryClient()}>
      <Harness />
    </QueryClientProvider>,
  );
  await screen.findByText("Refresh to load your projects.");
  await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith("local_changed", expect.any(Function)));
}

beforeEach(() => {
  vi.clearAllMocks();
  mocked.connectionGet.mockResolvedValue(connectionView());
  mocked.projectsList.mockResolvedValue([]);
  mocked.scopeGet.mockResolvedValue({ jql: "", isDefault: true });
  mocked.syncOverview.mockResolvedValue(syncOverview());
});

describe("useEvents", () => {
  it("refetches the projects when local_changed arrives", async () => {
    await renderHarness();
    mocked.projectsList.mockResolvedValue(PROJECTS);

    act(() => emitEvent(api, "local_changed", { parts: [] }));

    expect(await screen.findByText("Website relaunch")).toBeInTheDocument();
  });

  it("refetches the projects and the scope when issues_changed arrives", async () => {
    await renderHarness();
    mocked.projectsList.mockResolvedValue(PROJECTS);
    mocked.scopeGet.mockResolvedValue({ jql: "project = NW", isDefault: false });

    act(() => emitEvent(api, "issues_changed", { ids: [], all: true }));

    expect(await screen.findByText("Website relaunch")).toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole("textbox", { name: "Query" })).toHaveValue("project = NW"));
  });

  it("refetches the sync overview when sync_state arrives", async () => {
    await renderHarness();
    await screen.findByText("Not synced yet");
    mocked.syncOverview.mockResolvedValue(syncOverview({ state: { state: "running", job: "full" } }));

    act(() => emitEvent(api, "sync_state", { state: "running", job: "full" }));

    expect(await screen.findByText("Syncing…")).toBeInTheDocument();
  });

  it("refetches the sync overview when issues_changed arrives", async () => {
    await renderHarness();
    await screen.findByText("Not synced yet");
    mocked.syncOverview.mockResolvedValue(syncOverview({ projects: [projectCounts()] }));

    act(() => emitEvent(api, "issues_changed", { ids: [], all: true }));

    expect(await screen.findByText("33 issues · 21 open")).toBeInTheDocument();
  });

  it("refetches the connection when settings_changed arrives", async () => {
    await renderHarness();
    mocked.connectionGet.mockResolvedValue(connectionView({ email: "sam.lee@example.com" }));

    act(() =>
      emitEvent(api, "settings_changed", settings({ connection: connectionView().connection })),
    );

    await waitFor(() => expect(screen.getByLabelText("Email")).toHaveValue("sam.lee@example.com"));
  });

  it("refetches the menu's keys when keybindings_changed arrives", async () => {
    function MenuKeysHarness() {
      useEvents();
      const { data: menuKeys } = useMenuKeys();
      return <p>Menu: {menuKeys?.map((k) => `${k.label} ${k.key}`).join(", ") ?? "loading"}</p>;
    }
    const sidebarKey = { menu: "View", label: "Toggle Sidebar", command: "view:toggleSidebar", defaultKey: "Mod+\\", key: "Mod+\\" };
    mocked.menuKeys.mockResolvedValue([sidebarKey]);
    render(
      <QueryClientProvider client={createQueryClient()}>
        <MenuKeysHarness />
      </QueryClientProvider>,
    );
    await screen.findByText("Menu: Toggle Sidebar Mod+\\");
    await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith("keybindings_changed", expect.any(Function)));
    mocked.menuKeys.mockResolvedValue([{ ...sidebarKey, key: "Mod+J" }]);

    act(() => emitEvent(api, "keybindings_changed", { "sidebar.toggle": "Mod+J" }));

    expect(await screen.findByText("Menu: Toggle Sidebar Mod+J")).toBeInTheDocument();
  });

  describe("view rows and status styles", () => {
    function RowsHarness() {
      useEvents();
      const { data: view } = useViewRows(11, 101);
      const { data: styles } = useStatusStyles("10001");
      return (
        <>
          <p>Rows: {view ? Object.values(view.rows).map((r) => r.key).join(", ") || "none" : "loading"}</p>
          <p>Styles: {styles?.map((s) => `${s.name}=${s.chosen ?? "auto"}`).join(", ") || "none"}</p>
        </>
      );
    }

    async function renderRows() {
      mocked.viewRows.mockResolvedValue(viewData([], [row({ key: "NW-1" })]));
      mocked.statusStylesList.mockResolvedValue([]);
      render(
        <QueryClientProvider client={createQueryClient()}>
          <RowsHarness />
        </QueryClientProvider>,
      );
      await screen.findByText("Rows: NW-1");
      await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith("issues_changed", expect.any(Function)));
    }

    it.each([
      ["local_changed", { parts: ["views"] }],
      ["issues_changed", { ids: ["1"], all: false }],
    ] as const)("refetches the view rows when %s arrives", async (event, payload) => {
      await renderRows();
      mocked.viewRows.mockResolvedValue(viewData([], [row({ key: "NW-1" }), row({ id: "10043", key: "NW-2" })]));

      act(() => emitEvent(api, event, payload as never));

      expect(await screen.findByText("Rows: NW-1, NW-2")).toBeInTheDocument();
    });

    it.each([
      ["local_changed", { parts: ["statuses"] }],
      ["issues_changed", { ids: [], all: true }],
    ] as const)("refetches the status styles when %s arrives", async (event, payload) => {
      await renderRows();
      await screen.findByText("Styles: none");
      mocked.statusStylesList.mockResolvedValue([statusStyle({ chosen: "blocked" })]);

      act(() => emitEvent(api, event, payload as never));

      expect(await screen.findByText("Styles: In Progress=blocked")).toBeInTheDocument();
    });
  });

  describe("which queries an issue event refetches", () => {
    function QueriesHarness() {
      useEvents();
      const { data: view } = useViewRows(11, 101);
      const { data: options } = useFilterOptions(11);
      const { data: first } = useIssue("1");
      const { data: second } = useIssue("2");
      return (
        <p>
          {view && options && first && second ? "Loaded" : "Loading"}: {Object.values(view?.rows ?? {}).map((r) => r.key).join(", ")}
        </p>
      );
    }

    async function renderQueries() {
      mocked.viewRows.mockResolvedValue(viewData([], [row({ key: "NW-1" })]));
      render(
        <QueryClientProvider client={createQueryClient()}>
          <QueriesHarness />
        </QueryClientProvider>,
      );
      await screen.findByText("Loaded: NW-1");
      await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith("issues_changed", expect.any(Function)));
      vi.clearAllMocks();
      mocked.viewRows.mockResolvedValue(viewData([], [row({ key: "NW-1" }), row({ id: "10043", key: "NW-2" })]));
    }

    it("refetches the rows and the named issue, but not the filter options or other issues, when one issue changed", async () => {
      await renderQueries();

      act(() => emitEvent(api, "issues_changed", { ids: ["1"], all: false }));

      expect(await screen.findByText("Loaded: NW-1, NW-2")).toBeInTheDocument();
      await waitFor(() => expect(mocked.issueGet).toHaveBeenCalledWith("1"));
      expect(mocked.filterOptions).not.toHaveBeenCalled();
      expect(mocked.issueGet).not.toHaveBeenCalledWith("2");
    });

    it("refetches the detail and activity of exactly the named issues among many, and the rows", async () => {
      function ManyHarness() {
        useEvents();
        const { data: view } = useViewRows(11, 101);
        const { data: open } = useIssue("20001");
        const { data: other } = useIssue("20002");
        useIssueActivity("20001");
        return (
          <p>
            {view && open && other ? "Loaded" : "Loading"}: {Object.values(view?.rows ?? {}).map((r) => r.key).join(", ")}
          </p>
        );
      }
      mocked.viewRows.mockResolvedValue(viewData([], [row({ key: "NW-1" })]));
      render(
        <QueryClientProvider client={createQueryClient()}>
          <ManyHarness />
        </QueryClientProvider>,
      );
      await screen.findByText("Loaded: NW-1");
      await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith("issues_changed", expect.any(Function)));
      await waitFor(() => expect(mocked.issueActivity).toHaveBeenCalledWith("20001"));
      vi.clearAllMocks();
      mocked.viewRows.mockResolvedValue(viewData([], [row({ key: "NW-1" }), row({ id: "10043", key: "NW-2" })]));
      const ids = [...Array.from({ length: 300 }, (_, i) => String(30000 + i)), "20001"];

      act(() => emitEvent(api, "issues_changed", { ids, all: false }));

      expect(await screen.findByText("Loaded: NW-1, NW-2")).toBeInTheDocument();
      await waitFor(() => expect(mocked.issueGet).toHaveBeenCalledWith("20001"));
      await waitFor(() => expect(mocked.issueActivity).toHaveBeenCalledWith("20001"));
      expect(mocked.issueGet).not.toHaveBeenCalledWith("20002");
    });

    it("refetches only the named issue's detail when issue_details_changed arrives", async () => {
      await renderQueries();

      act(() => emitEvent(api, "issue_details_changed", { ids: ["2"], all: false }));

      await waitFor(() => expect(mocked.issueGet).toHaveBeenCalledWith("2"));
      expect(mocked.issueGet).not.toHaveBeenCalledWith("1");
      expect(mocked.viewRows).not.toHaveBeenCalled();
      expect(mocked.filterOptions).not.toHaveBeenCalled();
    });

    it("refetches the filter options when issues_changed covers all issues", async () => {
      await renderQueries();

      act(() => emitEvent(api, "issues_changed", { ids: [], all: true }));

      await waitFor(() => expect(mocked.filterOptions).toHaveBeenCalled());
      expect(await screen.findByText("Loaded: NW-1, NW-2")).toBeInTheDocument();
    });
  });

  describe("activity-only local changes", () => {
    function ActivityHarness() {
      useEvents();
      const { data: view } = useViewRows(11, 101);
      const { data: spaces } = useSpaces();
      const { data: nav } = useNav();
      return (
        <p>
          Rows: {view ? Object.values(view.rows).map((r) => r.key).join(", ") : "loading"}; spaces: {spaces?.map((s) => s.name).join(", ") ?? "loading"}; nav: {nav ? "loaded" : "loading"}
        </p>
      );
    }

    async function renderActivity() {
      mocked.viewRows.mockResolvedValue(viewData([], [row({ key: "NW-1" })]));
      mocked.sidebarTree.mockResolvedValue(sidebarTree([space()]));
      mocked.navCurrent.mockResolvedValue(navAt(null));
      render(
        <QueryClientProvider client={createQueryClient()}>
          <ActivityHarness />
        </QueryClientProvider>,
      );
      await screen.findByText("Rows: NW-1; spaces: Website relaunch; nav: loaded");
      await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith("local_changed", expect.any(Function)));
      mocked.navCurrent.mockClear();
      mocked.viewRows.mockResolvedValue(viewData([], [row({ key: "NW-1" }), row({ id: "10043", key: "NW-2" })]));
      mocked.sidebarTree.mockResolvedValue(sidebarTree([space(), lumenSpace()]));
    }

    it("refetches the view rows and the sidebar when only activity changed", async () => {
      await renderActivity();

      act(() => emitEvent(api, "local_changed", { parts: ["activity"] }));

      expect(await screen.findByText("Rows: NW-1, NW-2; spaces: Website relaunch, Lumen iOS app; nav: loaded")).toBeInTheDocument();
    });

    it("leaves everything else alone when only activity changed", async () => {
      await renderActivity();

      act(() => emitEvent(api, "local_changed", { parts: ["activity"] }));
      await screen.findByText(/Rows: NW-1, NW-2/);

      expect(mocked.navCurrent).not.toHaveBeenCalled();
    });

    it("refetches everything when activity changed together with other parts", async () => {
      await renderActivity();

      act(() => emitEvent(api, "local_changed", { parts: ["activity", "views"] }));

      await waitFor(() => expect(mocked.navCurrent).toHaveBeenCalled());
    });
  });

  describe("modes", () => {
    function ModesHarness() {
      useEvents();
      const modes = useModes();
      const { data: view } = useViewRows(11, 101);
      return (
        <p>
          Me everywhere: {String(modes.meEverywhere)}; rows: {view ? Object.values(view.rows).map((r) => r.key).join(", ") : "loading"}
        </p>
      );
    }

    async function renderModes() {
      mocked.modesGet.mockResolvedValue({ meEverywhere: false, bookmarksBar: false });
      mocked.viewRows.mockResolvedValue(viewData([], [row({ key: "NW-1" }), row({ id: "10043", key: "NW-2" })]));
      render(
        <QueryClientProvider client={createQueryClient()}>
          <ModesHarness />
        </QueryClientProvider>,
      );
      await screen.findByText("Me everywhere: false; rows: NW-1, NW-2");
      await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith("modes_changed", expect.any(Function)));
    }

    it("refetches the modes and the view rows when modes_changed arrives", async () => {
      await renderModes();
      mocked.modesGet.mockResolvedValue({ meEverywhere: true, bookmarksBar: false });
      mocked.viewRows.mockResolvedValue(viewData([], [row({ key: "NW-1" })]));

      act(() => emitEvent(api, "modes_changed", { meEverywhere: true, bookmarksBar: false }));

      expect(await screen.findByText("Me everywhere: true; rows: NW-1")).toBeInTheDocument();
    });

    it("refetches the view rows when settings_changed arrives", async () => {
      await renderModes();
      mocked.viewRows.mockResolvedValue(viewData([], [row({ key: "NW-2" })]));

      act(() => emitEvent(api, "settings_changed", settings()));

      expect(await screen.findByText("Me everywhere: false; rows: NW-2")).toBeInTheDocument();
    });
  });

  describe("local days", () => {
    function DaysHarness() {
      useEvents();
      return <p>Zone: {useLocalDays()?.timeZone ?? "loading"}</p>;
    }

    it("refetches the day boundaries when settings_changed arrives", async () => {
      mocked.localDays.mockResolvedValue(localDays({ timeZone: "UTC" }));
      render(
        <QueryClientProvider client={createQueryClient()}>
          <DaysHarness />
        </QueryClientProvider>,
      );
      await screen.findByText("Zone: UTC");
      await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith("settings_changed", expect.any(Function)));
      mocked.localDays.mockResolvedValue(BERLIN_DAYS);

      act(() => emitEvent(api, "settings_changed", settings()));

      expect(await screen.findByText("Zone: Europe/Berlin")).toBeInTheDocument();
    });
  });

  describe("match counts", () => {
    function CountHarness() {
      useEvents();
      const { data: count } = useQuery({
        queryKey: [...MATCH_COUNT_KEY, 11, [{ field: "status", op: "is", value: "3" }], false],
        queryFn: () => api.listMatchCount(11, { conditions: [] }, false),
      });
      return <p>Matches: {count ?? "loading"}</p>;
    }

    it.each([
      ["issues_changed", { ids: ["1"], all: false }],
      ["local_changed", { parts: ["views"] }],
      ["settings_changed", settings()],
      ["modes_changed", { meEverywhere: true, bookmarksBar: false }],
    ] as const)("reads the count of matching issues again when %s arrives", async (event, payload) => {
      mocked.listMatchCount.mockResolvedValue(4);
      render(
        <QueryClientProvider client={createQueryClient()}>
          <CountHarness />
        </QueryClientProvider>,
      );
      await screen.findByText("Matches: 4");
      await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith(event, expect.any(Function)));
      mocked.listMatchCount.mockResolvedValue(9);

      act(() => emitEvent(api, event, payload as never));

      expect(await screen.findByText("Matches: 9")).toBeInTheDocument();
    });
  });

  describe("inbox", () => {
    function InboxHarness() {
      useEvents();
      const badge = useInboxCount();
      const snapshot = useInboxRows();
      return (
        <p>
          Badge: {badge}; snapshot: {snapshot.unread}
        </p>
      );
    }

    beforeEach(() => {
      useInboxState.getState().setOpen(true);
    });

    afterEach(() => {
      useInboxState.getState().setOpen(false);
    });

    it.each([
      ["names issues", { ids: ["1"], all: false }],
      ["covers all issues", { ids: [], all: true }],
    ])("refetches the bell's count and the open inbox when issues_changed %s", async (_case, payload) => {
      mocked.inboxCount.mockResolvedValue(2);
      mocked.inboxRows.mockResolvedValue({ rows: [], unread: 2 });
      render(
        <QueryClientProvider client={createQueryClient()}>
          <InboxHarness />
        </QueryClientProvider>,
      );
      await screen.findByText("Badge: 2; snapshot: 2");
      await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith("issues_changed", expect.any(Function)));
      mocked.inboxCount.mockResolvedValue(3);
      mocked.inboxRows.mockResolvedValue({ rows: [], unread: 3 });

      act(() => emitEvent(api, "issues_changed", payload));

      expect(await screen.findByText("Badge: 3; snapshot: 3")).toBeInTheDocument();
    });
  });

  describe("reads that overlap events", () => {
    function OverlapHarness() {
      useEvents();
      const { data: view } = useViewRows(11, 101);
      return <p>Rows: {view ? Object.values(view.rows).map((r) => r.key).join(", ") : "loading"}</p>;
    }

    const rowsOf = (...keys: string[]) => viewData([], keys.map((key) => row({ key })));
    const changeRows = () => act(() => emitEvent(api, "issues_changed", { ids: [], all: false }));

    async function renderOverlap() {
      render(
        <QueryClientProvider client={createQueryClient()}>
          <OverlapHarness />
        </QueryClientProvider>,
      );
      await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith("issues_changed", expect.any(Function)));
    }

    const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 20)));

    it("reads again after a running read when an event arrived meanwhile, so the newer data shows", async () => {
      let finishFirst: (value: ReturnType<typeof rowsOf>) => void = () => {};
      mocked.viewRows.mockReturnValueOnce(new Promise((resolve) => (finishFirst = resolve))).mockResolvedValue(rowsOf("NW-2"));
      await renderOverlap();

      changeRows();
      await act(async () => finishFirst(rowsOf("NW-1")));

      expect(await screen.findByText("Rows: NW-2")).toBeInTheDocument();
    });

    it("reads once more, not once per event, when a burst arrives during one running read", async () => {
      let finishFirst: (value: ReturnType<typeof rowsOf>) => void = () => {};
      mocked.viewRows
        .mockReturnValueOnce(new Promise((resolve) => (finishFirst = resolve)))
        .mockResolvedValueOnce(rowsOf("NW-2"))
        .mockResolvedValue(rowsOf("NW-3"));
      await renderOverlap();

      changeRows();
      changeRows();
      changeRows();
      await act(async () => finishFirst(rowsOf("NW-1")));

      expect(await screen.findByText("Rows: NW-2")).toBeInTheDocument();
      await settle();
      expect(screen.getByText("Rows: NW-2")).toBeInTheDocument();
    });
  });

  describe("a hidden window", () => {
    function HiddenHarness() {
      useEvents();
      const { data: view } = useViewRows(11, 101);
      return <p>Rows: {view ? Object.values(view.rows).map((r) => r.key).join(", ") : "loading"}</p>;
    }

    afterEach(restoreDocumentVisibility);

    async function renderShown() {
      mocked.viewRows.mockResolvedValue(viewData([], [row({ key: "NW-1" })]));
      render(
        <QueryClientProvider client={createQueryClient()}>
          <HiddenHarness />
        </QueryClientProvider>,
      );
      await screen.findByText("Rows: NW-1");
      await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith("issues_changed", expect.any(Function)));
    }

    it("keeps the shown data while hidden and reads the changed query once the window shows again", async () => {
      await renderShown();
      act(() => setDocumentVisibility("hidden"));
      mocked.viewRows.mockResolvedValue(viewData([], [row({ key: "NW-2" })]));

      act(() => emitEvent(api, "issues_changed", { ids: [], all: false }));
      await act(() => new Promise((resolve) => setTimeout(resolve, 20)));
      expect(screen.getByText("Rows: NW-1")).toBeInTheDocument();

      act(() => setDocumentVisibility("visible"));

      expect(await screen.findByText("Rows: NW-2")).toBeInTheDocument();
    });

    it("keeps the shown data when the window shows again and nothing changed meanwhile", async () => {
      await renderShown();
      act(() => setDocumentVisibility("hidden"));
      mocked.viewRows.mockResolvedValue(viewData([], [row({ key: "NW-2" })]));

      act(() => setDocumentVisibility("visible"));
      await act(() => new Promise((resolve) => setTimeout(resolve, 20)));

      expect(screen.getByText("Rows: NW-1")).toBeInTheDocument();
    });
  });

  describe("sidebar and place", () => {
    function PlaceHarness() {
      useEvents();
      const { data: nav } = useNav();
      const { data: spaces } = useSpaces();
      return (
        <>
          <p>Place: {nav?.location ? `${nav.location.listId}/${nav.location.viewId}` : "none"}</p>
          <p>Spaces: {spaces?.map((s) => s.name).join(", ")}</p>
        </>
      );
    }

    async function renderPlace() {
      mocked.sidebarTree.mockResolvedValue(sidebarTree([space()]));
      mocked.navCurrent.mockResolvedValue(navAt(null));
      render(
        <QueryClientProvider client={createQueryClient()}>
          <PlaceHarness />
        </QueryClientProvider>,
      );
      await screen.findByText("Spaces: Website relaunch");
      await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith("nav_changed", expect.any(Function)));
    }

    it.each([
      ["local_changed", { parts: ["spaces"] }],
      ["issues_changed", { ids: [], all: true }],
    ] as const)("refetches the Spaces when %s arrives", async (event, payload) => {
      await renderPlace();
      mocked.sidebarTree.mockResolvedValue(sidebarTree([space(), lumenSpace()]));

      act(() => emitEvent(api, event, payload as never));

      expect(await screen.findByText("Spaces: Website relaunch, Lumen iOS app")).toBeInTheDocument();
    });

    it("shows the place nav_changed carries without asking Rust again", async () => {
      await renderPlace();
      await screen.findByText("Place: none");

      act(() => emitEvent(api, "nav_changed", navAt({ listId: 12, viewId: 7 }, { expanded: [12] })));

      expect(await screen.findByText("Place: 12/7")).toBeInTheDocument();
    });

    it("asks Rust for the place again when local_changed arrives", async () => {
      await renderPlace();
      await screen.findByText("Place: none");
      mocked.navCurrent.mockResolvedValue(navAt({ listId: 11, viewId: 3 }));

      act(() => emitEvent(api, "local_changed", { parts: ["views"] }));

      expect(await screen.findByText("Place: 11/3")).toBeInTheDocument();
    });
  });
});
