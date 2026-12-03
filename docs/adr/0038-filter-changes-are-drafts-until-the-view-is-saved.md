# 0038. Views hold their own filter; filter changes are drafts until the view is saved

## Status

Accepted (2026-10-29). Owner's requests.
2026-12-03: folded in 0033 (views can hold their own filter, saved as you edit).

## Context

A filter list often wants several views that differ in more than layout: "Bugs" with a Table "All bugs" and a
Table "For release". With only list conditions, a condition added for one view changed every view of the list.
Once views held conditions, every condition touched in the Filter popover was written a moment later, so a quick
look ("only mine, only bugs") changed the view for good. The owner wants to try a filter freely and decide
afterwards whether the view keeps it.

## Decision

- **A view holds its own conditions** in `view.filter` (migration `local/0012`), the same JSON `filter::Filter`
  as `filter_list.filter`. What a view shows is its conditions ANDed with its level's chain (the list, its
  ancestors, a Space's project), plus the level kind's rule and the toolbar's narrowing (`views::query`): rows,
  groups and Board columns. A view filter that can't be read or compiled puts only that view in an error state.
- **The Filter popover has two sections** under the locked ancestors: "All views of this list" and "This view";
  levels without conditions of their own (Everything, a Space, Bookmarks) show only "This view".
- **The Me chip and the popover's conditions are drafts.** A change applies to the rows at once and is written
  nowhere; the drafts live per view in the page's store (`state/slices/narrowing.ts`). `Narrowing` carries
  `listDraft` and `viewDraft`; `views::query` puts them in place of the stored conditions and compiles them under
  the same chain `list_set_filter` and `view_set_filter` check. A draft that doesn't compile shows the error state.
- **The Me chip is part of the saved view**: `view.only_mine` (migration `local/0014`), with its rules
  ([ADR 0051](0051-each-views-me-mode-has-its-own-rules.md)). The text filter is never saved.
- **Save View** shows left of the Filter button while the drafts differ from what's saved, and in the popover's
  footer; it writes the list's conditions (only when changed), the view's and its Me chip, then drops the
  drafts; a custom field a filter uses joins the list
  ([ADR 0056](0056-custom-fields-are-opted-in-app-wide-a-space-opts-out.md)). ⌘S and the menus run it
  (`view.save`); Revert View (`view.revert`) drops the drafts. Duplicating a view or a list copies the saved
  filter and chip.
- **Leaving discards.** Going to another view, list or level drops the drafts, the text filter and an epic
  narrowing (`useDiscardDraftsOnLeave` in `shell/Window.tsx`). The Issue view, the preview, the Peek, another tab
  ([ADR 0050](0050-tabs-in-the-main-window.md)) and switching windows don't leave the view.
- Rejected: views without conditions (the spec's first model; a second filter list per variant duplicates the
  shared base); view conditions that replace the list's (the list would no longer say which issues it holds);
  saving as you edit (a quick look writes, and an Undo would have to know what each write replaced); a draft per
  level (two views of one list would fight over it); asking before leaving with unsaved drafts (leaving is the
  discard).

## Consequences

- "Which issues" lives on two levels; the popover labels each section. The sidebar stays list-level and counts
  what is saved ([ADR 0067](0067-every-count-is-what-its-list-shows.md)).
- What a view shows can differ from what it saved until the owner saves or leaves; the toolbar badge counts both
  layers and the drafts, and Save View is the visible sign.
- The command line's `taskboard me` sets the current view's draft, not its saved chip.
