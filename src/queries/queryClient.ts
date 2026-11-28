import { QueryCache, QueryClient, type Query, type QueryFilters } from "@tanstack/react-query";
import { isDocumentVisible } from "../lib/documentVisible";
import { fail } from "../state/requests";

declare module "@tanstack/react-query" {
  interface Register {
    /** `failure` names what could not load; a failed query with it shows as an error toast. */
    queryMeta: { failure?: string };
  }
}

/** Data changes only when Rust says so (an event, see `useEvents`): no retries, never stale, no refetch on focus. */
export function createQueryClient(): QueryClient {
  return new QueryClient({
    queryCache: new QueryCache({
      onError: (error, query) => {
        if (query.meta?.failure) fail(error, query.meta.failure);
      },
    }),
    defaultOptions: {
      queries: { retry: false, staleTime: Infinity, refetchOnWindowFocus: false },
      mutations: { retry: false },
    },
  });
}

/** The page's one client; tests make a fresh one with `createQueryClient`. */
export const queryClient = createQueryClient();

const refetchQueued = new WeakSet<Query>();

/** A read already running may have taken its rows before the change it is asked for: it runs once more when it settles. */
function refetchAfter(client: QueryClient, query: Query) {
  if (refetchQueued.has(query) || !query.promise) return;
  refetchQueued.add(query);
  const again = () => {
    refetchQueued.delete(query);
    invalidate(client, { queryKey: query.queryKey, exact: true });
  };
  query.promise.then(again, again);
}

/**
 * Marks the queries `filters` names stale and refetches the shown ones. One already running is not restarted, so a
 * burst of events costs one more read after it, not one per event. While the window is hidden nothing is read:
 * `refetchHidden` reads what went stale once it shows again.
 */
export function invalidate(client: QueryClient, filters: QueryFilters) {
  const running = client.getQueryCache().findAll({ ...filters, fetchStatus: "fetching" });
  const refetchType = isDocumentVisible() ? "active" : "none";
  void client.invalidateQueries({ ...filters, refetchType }, { cancelRefetch: false });
  running.forEach((query) => refetchAfter(client, query));
}

/** Refetches the shown queries that went stale while the window was hidden, once it shows. */
export function refetchHidden(client: QueryClient) {
  if (!isDocumentVisible()) return;
  void client.refetchQueries({ type: "active", predicate: (query) => query.state.isInvalidated }, { cancelRefetch: false });
}
