import { keepPreviousData, skipToken, useQuery } from "@tanstack/react-query";
import { plural } from "@burrow/ui";
import type { BoardData, ViewData } from "../api";
import { useViews } from "../queries/sidebar";
import { useRequestNarrowing, viewDataQuery } from "../queries/views";

/** How many rows the view shows with its narrowing, read from the view's own query so it always matches them;
 *  none until its first rows load. */
export function useViewTotal(listId: number, viewId: number): number | undefined {
  const { data: views } = useViews(listId);
  const view = views?.find((v) => v.id === viewId);
  const narrowing = useRequestNarrowing(listId, viewId);
  const query = view && narrowing ? viewDataQuery(view, narrowing) : undefined;
  const { data } = useQuery({
    queryKey: query?.queryKey ?? ["viewTotal"],
    queryFn: query?.queryFn ?? skipToken,
    gcTime: query?.gcTime,
    meta: query?.meta,
    placeholderData: keepPreviousData,
  });
  return (data as ViewData | BoardData | undefined)?.total;
}

export const issueCount = (n: number) => plural(n, "issue", "issues");
export const matchCount = (n: number) => plural(n, "issue matches", "issues match");
