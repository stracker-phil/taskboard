import { ListFilter, Lock } from "lucide-react";
import { useId, useState, type RefObject } from "react";
import { api, type Condition, type FilterOptions, type ListConditions, type LockedCondition, type Op } from "../../api";
import { Popover } from "@burrow/ui";
import { useNavGo, useSidebar } from "../../queries/sidebar";
import { useFilterOptions, useListConditions, useRequestNarrowing } from "../../queries/views";
import { issueCount, matchCount, useViewTotal } from "../viewTotal";
import { attempt } from "../../state/requests";
import { narrowingKey } from "../../state/slices/narrowing";
import { useStore } from "../../state/store";
import { ConditionRow } from "./ConditionRow";
import { isComplete, newCondition } from "./conditionEditing";

const NEW_LIST_NAME = "New filter list";

interface Props {
  listId: number;
  viewId: number;
  anchor: RefObject<HTMLElement | null>;
  /** The view has unsaved changes: the footer offers Save View. */
  dirty: boolean;
  onSave: () => void;
  onClose: () => void;
}

/** "Show issues where": the locked conditions, then the filter list's own ones (every view of it) and the
 *  view's own ones, and a live count. Edits are the view's drafts (ADR 0038): they apply at once and are saved
 *  only by Save View. Built-in levels only offer the view's. */
export function FilterPopover({ listId, viewId, anchor, dirty, onSave, onClose }: Props) {
  const { data: conditions } = useListConditions(listId, viewId);
  const { data: options } = useFilterOptions(listId);
  return (
    <Popover label="Filter" anchor={anchor} onClose={onClose} boundary=".content-panel" className="filter-popover">
      {conditions && options ? <Editor key={`${listId}:${viewId}`} listId={listId} viewId={viewId} conditions={conditions} options={options} dirty={dirty} onSave={onSave} onClose={onClose} /> : null}
    </Popover>
  );
}

interface EditorProps {
  listId: number;
  viewId: number;
  conditions: ListConditions;
  options: FilterOptions;
  dirty: boolean;
  onSave: () => void;
  onClose: () => void;
}

function Editor({ listId, viewId, conditions, options: allOptions, dirty, onSave, onClose }: EditorProps) {
  const editsList = conditions.kind === "list";
  const options = conditions.projectFixed ? { ...allOptions, fields: allOptions.fields.filter((f) => f.id !== "project") } : allOptions;
  const key = narrowingKey(listId, viewId);
  const listDraft = useStore((s) => s.narrowings[key]?.list) ?? conditions.own;
  const viewDraft = useStore((s) => s.narrowings[key]?.view) ?? conditions.view;
  const setNarrowing = useStore((s) => s.setNarrowing);
  const setListDraft = (update: (all: Condition[]) => Condition[]) => setNarrowing(key, { list: update(useStore.getState().narrowings[key]?.list ?? conditions.own) });
  const setViewDraft = (update: (all: Condition[]) => Condition[]) => setNarrowing(key, { view: update(useStore.getState().narrowings[key]?.view ?? conditions.view) });
  const viewComplete = viewDraft.filter(isComplete);
  const narrowing = useRequestNarrowing(listId, viewId);
  const me = narrowing?.me ?? false;
  const fixed = conditions.fixed ? [conditions.fixed] : [];
  const total = useViewTotal(listId, viewId);

  const { data: tree } = useSidebar();
  const go = useNavGo();
  const offersNewList = conditions.kind === "everything" || conditions.kind === "space";
  const saveAsList = async () => {
    const parent = tree?.spaces.some((s) => s.listId === listId) ? listId : tree?.everything.id;
    if (parent === undefined) return;
    const id = await attempt(api.listCreate(parent, NEW_LIST_NAME, { conditions: viewComplete }), "Could not create the filter list");
    if (id === null) return;
    onClose();
    await go(id);
  };
  const byChips = narrowing?.person != null || narrowing?.epic != null || (narrowing?.text.trim() ?? "") !== "";
  const narrowed = editsList || fixed.length > 0 || me || byChips || listDraft.length + viewDraft.length > 0;

  return (
    <>
      <div className="popover__header filter-popover__header">
        <ListFilter size={14} aria-hidden="true" className="filter-popover__icon" />
        <span className="popover__title">Show issues where</span>
        {total !== undefined && <span className="popover__meta">{narrowed ? matchCount(total) : issueCount(total)}</span>}
      </div>
      <div className="filter-popover__body">
        {conditions.locked.map((locked, i) => (
          <LockedRow key={i} condition={locked} />
        ))}
        {!editsList && conditions.error && <p className="filter-popover__error">{conditions.error}</p>}
        {conditions.fixed && <WindowSection listId={listId} condition={conditions.fixed} options={options} />}
        {editsList && <ConditionSection title="All views of this list" draft={listDraft} setDraft={setListDraft} options={options} error={conditions.error} />}
        <ConditionSection title="This view" draft={viewDraft} setDraft={setViewDraft} options={options} error={conditions.viewError} />
      </div>
      <div className="popover__footer">
        {dirty ? (
          <span className="popover__footer-text">
            Not saved:{" "}
            <button type="button" className="link-btn" onClick={onSave}>
              Save View
            </button>{" "}
            keeps it.
          </span>
        ) : (
          <span className="popover__footer-text">Changes show until you leave this view.</span>
        )}
        {offersNewList && (
          <button type="button" className="panel-btn" disabled={viewComplete.length === 0} onClick={() => void saveAsList()}>
            Save as filter list
          </button>
        )}
        <button type="button" className="panel-btn panel-btn--primary" onClick={onClose}>
          Done
        </button>
      </div>
    </>
  );
}

interface SectionProps {
  title: string;
  draft: Condition[];
  setDraft: (update: (all: Condition[]) => Condition[]) => void;
  options: FilterOptions;
  error: string | null;
}

/** One layer's own conditions under a small heading, with its own "+ Add condition". */
function ConditionSection({ title, draft, setDraft, options, error }: SectionProps) {
  const headingId = useId();
  const [keys, removeKey] = useRowKeys(draft.length);
  const change = (index: number, condition: Condition) => setDraft((all) => all.map((c, i) => (i === index ? condition : c)));
  const remove = (index: number) => {
    removeKey(index);
    setDraft((all) => all.filter((_, i) => i !== index));
  };
  const add = () => setDraft((all) => [...all, newCondition(options.fields[0], options)]);
  return (
    <div role="group" aria-labelledby={headingId} className="filter-popover__section">
      <h3 id={headingId} className="popover__caps filter-popover__caps">
        {title}
      </h3>
      {error && <p className="filter-popover__error">{error}</p>}
      {draft.map((condition, i) => (
        <ConditionRow key={keys[i]} condition={condition} options={options} onChange={(c) => change(i, c)} onRemove={() => remove(i)} />
      ))}
      <button type="button" className="filter-popover__add" onClick={add}>
        + Add condition
      </button>
    </div>
  );
}

/** A key per row that stays with the row when one above it is removed, so a row's own state (its error) never
 *  moves to the next. A list that changed from outside (Revert) keeps the keys of its first rows. */
function useRowKeys(length: number) {
  const [keys, setKeys] = useState<number[]>(() => Array.from({ length }, (_, i) => i));
  let shown = keys;
  if (keys.length !== length) {
    shown = keys.slice(0, length);
    let next = Math.max(-1, ...keys) + 1;
    while (shown.length < length) shown.push(next++);
    setKeys(shown);
  }
  const removeKey = (index: number) => setKeys((all) => all.filter((_, i) => i !== index));
  return [shown, removeKey] as const;
}

const WINDOW_OPS: Op[] = ["withinLastHours", "withinLastDays"];

/** Recently viewed's own condition: only how far back it looks changes, and it is saved at once. */
function WindowSection({ listId, condition, options }: { listId: number; condition: Condition; options: FilterOptions }) {
  const headingId = useId();
  const [shown, setShown] = useState(condition);
  const change = (next: Condition) => {
    setShown(next);
    const count = next.value;
    if (typeof count === "number" && Number.isInteger(count) && count > 0) {
      void attempt(api.listSetWindow(listId, next.op, count), "Could not change the time window");
    }
  };
  return (
    <div role="group" aria-labelledby={headingId} className="filter-popover__section">
      <h3 id={headingId} className="popover__caps filter-popover__caps">
        This page
      </h3>
      <ConditionRow condition={shown} options={options} onChange={change} ops={WINDOW_OPS} />
    </div>
  );
}

function LockedRow({ condition }: { condition: LockedCondition }) {
  return (
    <div className="locked-condition">
      <Lock size={12} strokeWidth={2.2} aria-hidden="true" />
      <span className="locked-condition__field">{condition.field}</span>
      <span>{condition.op}</span>
      {condition.value && <span className="locked-condition__value">{condition.value}</span>}
      <span className="locked-condition__source">{condition.source}</span>
    </div>
  );
}
