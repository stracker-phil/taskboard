import { keepPreviousData, useQuery, type QueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { unlisten } from "@burrow/ui";
import { api } from "../api";

/** Every issue's detail; `issueKey` is one issue's. */
export const ISSUE_KEY = ["issue"] as const;
export const issueKey = (id: string) => [...ISSUE_KEY, id] as const;

/** Fails only when the issue is gone, which the issue view and the peek show as `IssueMissing`. */
const BESIDE_ISSUE = { quiet: true };
export const useIssueMentionable = (id: string, enabled: boolean) =>
  useQuery({
    queryKey: [...issueKey(id), "mentionable"],
    queryFn: () => api.issueMentionable(id),
    enabled,
    meta: BESIDE_ISSUE,
  });
export const useIssueActivity = (id: string) =>
  useQuery({ queryKey: [...issueKey(id), "activity"], queryFn: () => api.issueActivity(id), meta: BESIDE_ISSUE });
export const useIssueRelated = (id: string) =>
  useQuery({
    queryKey: [...issueKey(id), "related"],
    queryFn: () => api.issueRelated(id),
    meta: { failure: "Could not load the related issues" },
  });
export const webLinksKey = (id: string) => [...issueKey(id), "webLinks"] as const;
export const useIssueWebLinks = (id: string) =>
  useQuery({
    queryKey: webLinksKey(id),
    queryFn: () => api.issueWebLinks(id),
    meta: { failure: "Could not load the web links" },
  });
export const pullRequestsKey = (id: string) => [...issueKey(id), "pullRequests"] as const;
export const useIssuePullRequests = (id: string) =>
  useQuery({
    queryKey: pullRequestsKey(id),
    queryFn: () => api.issuePullRequests(id),
    meta: { failure: "Could not load the pull requests" },
  });

const issueQuery = (id: string) => ({ queryKey: issueKey(id), queryFn: () => api.issueGet(id), meta: BESIDE_ISSUE });

/** With `keepPrevious`, the last issue stays (as placeholder data) while the next one loads. */
export const useIssue = (id: string | null, { keepPrevious = false } = {}) =>
  useQuery({
    ...issueQuery(id ?? ""),
    enabled: id !== null,
    placeholderData: keepPrevious ? keepPreviousData : undefined,
  });

/** Loads an issue ahead, so moving to it shows it without a loading frame. */
export const prefetchIssue = (client: QueryClient, id: string) => void client.prefetchQuery(issueQuery(id));

/** Asks Rust to catch up on the issue's Jira history and web links, each at most every 5 minutes; a change comes
 *  back as `issue_details_changed`. Selecting a row starts it, so opening the issue finds them fresh. A failure
 *  (offline) keeps the cached ones. */
export function refreshIssueExtras(id: string) {
  void api.issueSyncHistory(id).catch(() => {});
  void api.issueSyncWebLinks(id).catch(() => {});
}

/** A sync that stores the issue again (after the Jira data was dropped, which drops its history and web links
 *  with it) makes an issue on screen ask for them again; Rust skips what is still fresh. */
export function useExtrasWhenStored(id: string) {
  useEffect(() => {
    const stored = api.listen("issues_changed", (event) => {
      if (event.ids.includes(id)) refreshIssueExtras(id);
    });
    return () => unlisten(stored);
  }, [id]);
}
