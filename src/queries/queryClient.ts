import type { QueryClient } from "@tanstack/react-query";
import { createQueryClient as createBurrowClient } from "@burrow/ui/query";
import { fail } from "../state/requests";

/** What a failed read without its own `failure` label says. */
const READ_FAILURE = "Could not load";

/** Burrow's client; every failed read shows as an error toast unless its query is `quiet`. */
export const createQueryClient = (): QueryClient =>
  createBurrowClient({ onError: (error, query) => void fail(error, query.meta?.failure ?? READ_FAILURE) });

/** The page's one client; tests make a fresh one with `createQueryClient`. */
export const queryClient = createQueryClient();
