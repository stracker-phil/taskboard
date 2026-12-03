# 0051. Me mode is a set of rules; each view saves its own

## Status

Accepted (2026-11-01). Owner's request, modelled on ClickUp's Me mode; per-view rules from the owner's report
(2026-11-02).
2026-12-03: folded in 0045 (Me mode as one app-wide set of rules in a scope).

## Context

Me mode kept the issues assigned to me. The owner is also "mine" in other ways: they reported an issue, a comment
mentions them, a subtask belongs to their issue, or a project's own user field (a "Developer" field, say) names
them. Such a field exists only in some projects and its id differs per site, so none may be hard-coded. The owner
also wants Me mode to stay on while moving between views. With one app-wide set of rules, turning a rule on while
trying Me in one view changed what a view saved as "My Work" showed.

## Decision

- **Assigned to me always counts; rules add more.** `me_mode::condition` ORs the assignee with the rules on:
  - **a user field holds me**: Reporter or a custom user field, compiled as `field is me`; a field the cache
    doesn't know matches nothing;
  - **a comment mentions me**: read from `cache.comment.body_adf`, not the recorded `mention` changes (retention
    prunes those, and the first sync records none);
  - **a subtask of an issue that is mine** by the other rules.
- **The app's set** (`behaviour.meRules`, Settings → Me Mode) lists the rules there are, in order, with the
  switches a view starts from; "Add Field…" picks a user field from `cache.field`.
- **A view saves its own switches** (`view.me_rules`, a JSON list of `MeMatch`; none follows the app's) with its
  Me chip ([ADR 0038](0038-filter-changes-are-drafts-until-the-view-is-saved.md)). The Me popup's switches are a
  draft of the view: Save View writes them, Revert View and leaving drop them. Saving a view with Me on always
  writes its rules.
- **Scope: this view or all views.** "Only this view" is the saved `view.only_mine` with its draft. "All views" is
  a Rust-owned mode (`modes.json` `meEverywhere`) that keeps Me on in every view; while Me is on only through it,
  the popup's switches change the app's set.
- The page sends the rules on (`Narrowing.me_on`); Rust switches the app's set by them (`me_mode::rules_for`,
  `Narrowing::resolve_me_rules`) and filters the rows.
- **Me and Person stay exclusive.** Turning Me on clears the person chip; picking a person, me included, turns Me
  off.
- Rejected: one app-wide set changed from the popup (the first version; trying a rule changed saved views); a
  hard-coded "Developer" field (its id differs per site).

## Consequences

- A view saved with Me before per-view rules follows the app's set until it is saved again.
- A rule the owner removes in Settings stops counting in every view, since a view only switches the app's rules.
- Mention matching walks comment JSON; `instr` skips comments without my account id first. Mentions in
  descriptions don't count.
