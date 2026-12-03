# 0040. Views choose how subtasks show; subtasks are the children of a view's results

## Status

Accepted (2026-10-29). Owner's requests, after ClickUp's subtask modes.
2026-12-03: folded in 0037 (subtask modes over Jira's subtask type).

## Context

Child issues were ordinary rows whenever they matched a level's filter, so a sprint list mixed a story with its
own small steps, in different groups, with nothing tying them together. ClickUp lets each view hide subtasks,
show them under their parent or show them as rows of their own, and an item's children are its subtasks whatever
they are. An "Epics" list (type = Epic) wants its epics' stories, tasks and bugs nested, though in Jira they are
the epic's children (`parent_id`), not its subtasks. Like "Space" isn't Jira's "Project", "subtask" isn't Jira's
issue type.

## Decision

- **A view holds its subtask mode** in `view.subtasks` (migration `local/0013`): `hidden`, `hierarchy` or `list`;
  null reads as hidden. `view_set_subtasks` sets it; duplicating a view or a list copies it. The Board ignores it
  and always shows Hidden; its toolbar has no Subtasks button.
- **A view's results** are the issues its filter matches: the level's chain, the view's conditions or their
  drafts, the kind's rule, the epic narrowing. They are its top level, whatever their Jira type or parent.
- **Its subtasks** are the descendants of its results through `parent_id`, of any type, down to five levels
  (`views::subtasks::MAX_DEPTH`), gone and untracked issues left out, a cycle ended. They come in one recursive
  CTE over the indexed `cache.issue.parent_id` per view load, never one query per row.
- **Hidden** shows exactly the results. Each row's `childCount` counts its direct children of any type, whatever
  the filter, as a chip.
- **Hierarchy** shows as roots the results without an ancestor among the results (those nest instead, so no issue
  shows twice). Each root's descendants follow it in depth order, indented by level, unfiltered, sorted by the
  view's sort within each sibling set, in the root's group. The Me chip and the text field narrow the roots only.
  Every row with children gets a caret; collapsing hides its subtree, kept per view in `places.json`
  (`ViewPlace.collapsedParents`). ← on a nested row selects its parent; ←/→ collapse and expand at any level.
- **List** shows the results and all their descendants as rows of their own, each grouped and sorted by its own
  values; a descendant that isn't a result has the subtask glyph. The Me chip and the text field apply to every
  row on its own.
- **Counts:** a group counts its roots in Hierarchy and its rows otherwise; the sidebar and the view line count
  as [ADR 0067](0067-every-count-is-what-its-list-shows.md) says.
- Rejected: nesting only Jira's subtask type (an Epics list can't show its epics' stories); leaving subtasks out
  of Hidden and the counts (a matching Jira subtask would be hidden); one app-wide mode (a sprint list and a bug
  list want different ones); filtering the descendants too (a parent would show some children and hide others
  for reasons the row doesn't show).

## Consequences

- An Epics list in Hierarchy is a tree: each epic, its stories, tasks and bugs, and their subtasks.
- `Row.childCount` counts any child, `Row.parentId` is any issue's parent, `Row.depth` says how deep a row nests in
  Hierarchy; `Row.isSubtask` marks a List-mode descendant, not Jira's type.
- A List-mode view may show more rows than its level's sidebar count.
