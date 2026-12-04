import { CircleDot, Flag, RotateCw, Tag, User, UserPen, Zap, type LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import type { Cell, IssueDetail } from "../api";
import { openTarget, type OpenTarget } from "../shell/openInTab";
import { Avatar } from "../components/issue/Avatar";
import { PriorityFlag } from "../components/issue/PriorityFlag";
import { PriorityMenuButton } from "../writes/PriorityMenuButton";
import { AssigneeMenuButton } from "../writes/AssigneeMenuButton";
import { StatusMenuButton } from "../writes/StatusMenuButton";

function Field({ icon: Icon, label, children }: { icon?: LucideIcon; label: string; children: ReactNode }) {
  return (
    <div className="field-grid__item">
      <dt>
        {Icon && <Icon size={15} strokeWidth={1.8} aria-hidden="true" />}
        {label}
      </dt>
      <dd>{children}</dd>
    </div>
  );
}

const NONE = <span className="field-grid__none">None</span>;

function CellValue({ cell }: { cell: Cell | null }) {
  if (!cell) return NONE;
  if (cell.kind === "person")
    return (
      <>
        <Avatar person={cell.value} size={24} />
        {cell.value.name}
      </>
    );
  return <>{cell.value}</>;
}

/** Status, Assignee, Reporter, Epic, Release, Priority, Sprint and the custom fields the owner shows. The epic chip opens
 *  the epic in this view. */
export function FieldGrid({ issue, onOpenEpic }: { issue: IssueDetail; onOpenEpic: (id: string, target: OpenTarget) => void }) {
  return (
    <dl className="field-grid">
      <Field icon={CircleDot} label="Status">
        <StatusMenuButton issue={issue} />
      </Field>
      <Field icon={User} label="Assignee">
        <AssigneeMenuButton issue={issue}>
          {issue.assignees.length > 0
            ? issue.assignees.map((person) => (
                <span key={person.accountId} className="field-grid__person">
                  <Avatar person={person} size={24} />
                  {person.name}
                </span>
              ))
            : NONE}
        </AssigneeMenuButton>
      </Field>
      <Field icon={UserPen} label="Reporter">
        {issue.reporter ? (
          <span className="field-grid__person">
            <Avatar person={issue.reporter} size={24} />
            {issue.reporter.name}
          </span>
        ) : (
          NONE
        )}
      </Field>
      {!issue.isEpic && (
        <Field icon={Zap} label="Epic">
          {issue.epic ? (
            <button type="button" className={`epic-chip epic-chip--detail epic-chip--${issue.epic.color}`} onClick={(e) => onOpenEpic(issue.epic!.id, openTarget(e))}>
              <Zap size={12} strokeWidth={2.4} aria-hidden="true" />
              <span className="epic-chip__name">{issue.epic.name}</span>
            </button>
          ) : (
            NONE
          )}
        </Field>
      )}
      <Field icon={Tag} label="Release">
        {issue.releases.length > 0 ? issue.releases.map((release) => <span key={release} className="release-chip">{release}</span>) : NONE}
      </Field>
      <Field icon={Flag} label="Priority">
        <PriorityMenuButton issue={issue}>
          {issue.priority ? (
            <>
              <PriorityFlag level={issue.priority.level} />
              {issue.priority.name}
            </>
          ) : (
            NONE
          )}
        </PriorityMenuButton>
      </Field>
      {!issue.isEpic && (
        <Field icon={RotateCw} label="Sprint">
          {issue.sprint ?? NONE}
        </Field>
      )}
      {issue.custom.filter((field) => !field.html).map((field) => (
        <Field key={field.id} label={field.name}>
          <CellValue cell={field.value} />
        </Field>
      ))}
    </dl>
  );
}
