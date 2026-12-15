import { CircleDot, Bookmark } from "lucide-react";
import { Fragment } from "react";
import { SegmentedControl, Splitter, usePaneSize } from "@burrow/ui";
import { api, type ActivityFilter, type ActivityItem, type ChangeValue } from "../api";
import { ACTIVITY_FILTERS } from "../commands/activityKeys";
import { useShortcuts } from "../commands/useShortcuts";
import { Avatar } from "../components/issue/Avatar";
import { StatusPill } from "../components/issue/StatusPill";
import { formatLocalTime } from "../lib/time";
import { useLocalDays } from "../queries/localDays";
import { useIssueActivity } from "../queries/issues";
import { usePinOf } from "../queries/pins";
import { PinButton } from "../pins/PinButton";
import { attempt } from "../state/requests";
import { useStore } from "../state/store";
import { JiraHtml } from "./JiraHtml";
import { holdUnread } from "./useSeenAfter";
import { CommentBox } from "../writes/CommentBox";


/** Jira's other field names show lowercased ("Fix Version" → "fix version"). */
const FIELD_NAMES: Record<string, string> = { due_date: "due date", duedate: "due date" };
const fieldName = (field: string) => FIELD_NAMES[field] ?? field.toLowerCase();

function Value({ value }: { value: ChangeValue | null }) {
  if (!value) return <strong>none</strong>;
  switch (value.kind) {
    case "status":
      return <StatusPill style={value.value.style} name={value.value.name} variant="activity" />;
    case "person":
      return <strong>{value.value.name}</strong>;
    case "text":
      return <strong>{value.value}</strong>;
  }
}

type Comment = Extract<ActivityItem, { kind: "comment" }>;

/** Shown on hover: this item and everything newer count as new again, and stay so while the issue is open. */
function MarkUnread({ issueId, at, className }: { issueId: string; at: string; className: string }) {
  const mark = () => {
    holdUnread(issueId);
    void attempt(api.issueMarkUnread(issueId, at), "Could not mark it unread");
  };
  return (
    <button type="button" className={className} aria-label="Mark unread from here" title="Mark unread from here" onClick={mark}>
      <CircleDot size={14} strokeWidth={1.9} aria-hidden="true" />
    </button>
  );
}

/** A comment with its hover actions; a bookmarked one shows the amber strip with the reason and the time left. */
function CommentCard({ comment, issueId }: { comment: Comment; issueId: string }) {
  const pin = usePinOf("comment", comment.id);
  const author = comment.author?.name ?? "Someone";
  const days = useLocalDays();
  const time = formatLocalTime(comment.at, days);
  return (
    <article className={comment.fresh ? "comment-card comment-card--new" : "comment-card"}>
      <header className="comment-card__head">
        {comment.author && <Avatar person={comment.author} size={26} />}
        <strong>{author}</strong>
        <time className="comment-card__time" dateTime={comment.at}>
          {time}
          {comment.edited && " · edited"}
        </time>
        <span className="comment-card__spacer" />
        <MarkUnread issueId={issueId} at={comment.at} className="comment-card__pin" />
        <PinButton kind="comment" target={comment.id} label="Bookmark comment" meta={`${author} · ${time}`} className="comment-card__pin" />
      </header>
      {pin && (
        <div className="pin-strip">
          <Bookmark size={12} strokeWidth={2} aria-hidden="true" />
          <span className="pin-strip__reason">{pin.reason ?? "Bookmarked"}</span>
          {pin.timeLeft && <span>{pin.timeLeft}</span>}
        </div>
      )}
      {comment.bodyHtml ? <JiraHtml html={comment.bodyHtml} issueId={issueId} className="comment-card__body" /> : null}
    </article>
  );
}

type Change = Extract<ActivityItem, { kind: "change" }>;

/** "Created the issue", "Changed status To do → In progress", or without values (long text such as the
 *  description) "Changed description". After the author's name the verb starts lowercase. */
function ChangeText({ item }: { item: Change }) {
  const verb = (text: string) => (item.author ? text.toLowerCase() : text);
  const author = item.author && <strong>{item.author.name} </strong>;
  if (item.field === "created") return <span className="change-line__lead">{author}{verb("Created")} the issue</span>;
  const name = fieldName(item.field);
  if (item.from === null && item.to === null) return <span className="change-line__lead">{author}{`${verb("Changed")} ${name}`}</span>;
  return (
    <>
      <span className="change-line__lead">
        {author}
        {verb("Changed")} {name}
      </span>{" "}
      <span className="change-line__values">
        <Value value={item.from} /> → <Value value={item.to} />
      </span>
    </>
  );
}

/** The activity column's width in px, saved for every issue. */
const ACTIVITY_WIDTH = { default: 400, min: 300, max: 720 } as const;

export function ActivityEntry({ item, issueId }: { item: ActivityItem; issueId: string }) {
  const days = useLocalDays();
  if (item.kind === "comment") return <CommentCard comment={item} issueId={issueId} />;
  return (
    <div className={item.fresh ? "change-line change-line--new" : "change-line"}>
      <span className="change-line__text">
        <ChangeText item={item} />
      </span>
      <time className="change-line__time" dateTime={item.at}>
        {formatLocalTime(item.at, days)}
      </time>
      <MarkUnread issueId={issueId} at={item.at} className="comment-card__pin change-line__action" />
    </div>
  );
}

/** Comments and recorded changes, newest first; the new ones sit under a divider at the top. */
function ActivityList({ items, issueId }: { items: ActivityItem[]; issueId: string }) {
  const firstNew = items.findIndex((item) => item.fresh);
  return items.map((item, i) => (
    <Fragment key={item.kind === "comment" ? item.id : `${item.field}:${item.at}:${i}`}>
      {i === firstNew && (
        <div className="activity__divider" role="separator">
          New since yesterday
        </div>
      )}
      <ActivityEntry item={item} issueId={issueId} />
    </Fragment>
  ));
}

function isShown(item: ActivityItem, filter: ActivityFilter): boolean {
  if (filter === "comments") return item.kind === "comment";
  if (filter === "changes") return item.kind !== "comment";
  return true;
}

export function Activity({ id }: { id: string }) {
  const filter = useStore((s) => s.activityFilter);
  const setFilter = useStore((s) => s.setActivityFilter);
  const { title } = useShortcuts();
  const { data: items = [] } = useIssueActivity(id);
  const shown = items.filter((item) => isShown(item, filter));
  const storedWidth = useStore((s) => s.activityWidth);
  const setActivityWidth = useStore((s) => s.setActivityWidth);
  const pane = usePaneSize({
    stored: storedWidth,
    fallback: ACTIVITY_WIDTH.default,
    min: ACTIVITY_WIDTH.min,
    max: ACTIVITY_WIDTH.max,
    onStore: setActivityWidth,
  });
  return (
    <aside className="activity" aria-label="Activity" style={{ width: pane.size }}>
      <Splitter axis="x" paneAfter className="activity__resize" label="Activity width" {...pane} />
      <header className="activity__header">
        <h2>Activity</h2>
        <SegmentedControl
          label="Show"
          options={ACTIVITY_FILTERS.map((f) => f.id)}
          labels={Object.fromEntries(ACTIVITY_FILTERS.map((f) => [f.id, f.label]))}
          titles={Object.fromEntries(ACTIVITY_FILTERS.map((f) => [f.id, title(f.label, f.command)]))}
          value={filter}
          onChange={setFilter}
        />
      </header>
      <CommentBox key={id} issueId={id} />
      <div className="activity__list scroller">
        {shown.length === 0 ? <p className="activity__empty">Nothing here yet.</p> : <ActivityList items={shown} issueId={id} />}
      </div>
    </aside>
  );
}
