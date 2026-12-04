import { ChevronRight } from "lucide-react";
import { CopyKey } from "../components/issue/CopyKey";
import { useState } from "react";
import { openTarget, type OpenTarget } from "../shell/openInTab";
import type { IssueLink, Related as RelatedData, RelatedIssue } from "../api";
import { Avatar } from "../components/issue/Avatar";
import { StatusSquare } from "../components/issue/StatusSquare";
import { AddIssueLink, useIssueLinkFormOpen } from "../writes/AddIssueLink";
import { useJiraChange } from "../writes/useJiraChanges";

/** "Blocks NW-1051 …": the issue's links; a cached linked issue opens in this view or a new tab. The "Link issue"
 *  form grows open under them, so the section also shows without links while it is open. */
export function Links({ issueId, issueKey, links, onOpen }: { issueId: string; issueKey: string; links: IssueLink[]; onOpen: (id: string, target: OpenTarget) => void }) {
  const adding = useJiraChange("linkIssues");
  const formOpen = useIssueLinkFormOpen(issueId);
  if (links.length === 0 && !(adding && formOpen)) return null;
  return (
    <section className="issue-links" aria-label="Links">
      {links.map((link) => (
        <div key={`${link.relation}:${link.issue.key}`} className="issue-links__row">
          <span className="issue-links__relation">{link.relation}</span>
          <IssueButton issue={link.issue} onOpen={onOpen} compact />
        </div>
      ))}
      {adding && <AddIssueLink issueId={issueId} issueKey={issueKey} />}
    </section>
  );
}

function IssueButton({ issue, onOpen, compact = false }: { issue: RelatedIssue; onOpen: (id: string, target: OpenTarget) => void; compact?: boolean }) {
  const id = issue.id;
  return (
    <button
      type="button"
      className={["related-issue", compact && "related-issue--compact", issue.changed && "related-issue--changed"].filter(Boolean).join(" ")}
      disabled={id === null}
      data-issue-id={id ?? undefined}
      onClick={(e) => id && onOpen(id, openTarget(e))}
    >
      <StatusSquare style={issue.style} />
      <CopyKey className="related-issue__key" issueKey={issue.key} />
      <span className="related-issue__summary">{issue.summary}</span>
      {!compact && <span className="related-issue__type">{issue.issueType}</span>}
      {!compact && issue.assignee && <Avatar person={issue.assignee} size={24} />}
    </button>
  );
}

/** Child issues of an epic (or subtasks of a task): open ones first, the done ones behind "Show N done". Hidden
 *  when there are none. */
export function Children({
  related,
  isEpic,
  onOpen,
  onOpenAsList,
}: {
  related: RelatedData;
  isEpic: boolean;
  onOpen: (id: string, target: OpenTarget) => void;
  onOpenAsList: (target: OpenTarget) => void;
}) {
  const [showDone, setShowDone] = useState(false);
  const { open, done } = related.children;
  const count = open.length + done.length;
  if (count === 0) return null;
  const title = isEpic ? "Child issues" : "Subtasks";
  return (
    <section className="children" aria-label={title}>
      <header className="children__header">
        <h2>{title}</h2>
        <span className="children__count">{count}</span>
        <span className="children__spacer" />
        {isEpic && (
          <button type="button" className="panel-btn panel-btn--small" onClick={(e) => onOpenAsList(openTarget(e))}>
            Open as list view
          </button>
        )}
      </header>
      {open.map((issue) => (
        <IssueButton key={issue.key} issue={issue} onOpen={onOpen} />
      ))}
      {done.length > 0 && (
        <>
          <button type="button" className="children__toggle" aria-expanded={showDone} onClick={() => setShowDone((s) => !s)}>
            <ChevronRight size={12} strokeWidth={2.4} className="children__chevron" aria-hidden="true" />
            {showDone ? `Hide ${done.length} done` : `Show ${done.length} done`}
          </button>
          {showDone && (
            <div className="children__done">
              {done.map((issue) => (
                <IssueButton key={issue.key} issue={issue} onOpen={onOpen} />
              ))}
            </div>
          )}
        </>
      )}
    </section>
  );
}
