# 0076. Issue links always “relate”; keys in comments become links

## Status

Accepted (2026-11-18). Owner's request.

## Context

The owner cross-references issues all day: in comments ("see NW-123") and as links between two issues. Taskboard
could add web links but not issue links, and a key typed in a comment stayed plain text, in Jira and in
Taskboard. For the owner the kind of relationship doesn't matter; the cross-link does.

## Decision

- **Linking issues:** the Issue view's Links section has "Link issue": a key, then Add. Taskboard sends
  `POST issueLink` with Jira's default “Relates” type, so both issues show “relates to”, and fetches the issues
  the cache holds again, since Jira's answer carries no link. A new capability, **Link issues**
  (`Capability::LinkIssues`, Jira's Link issues permission, `write:jira-work`), switches it on its own.
- **Keys in sent comments:** after the Markdown becomes ADF, every issue key (a capital, then capitals, digits or
  `_`, a dash and digits, between word boundaries) outside code and links gets a link to `<site>/browse/<key>`
  (`adf::link_issue_keys`), so Jira and Taskboard both show it as a link.
- **Opening those links:** a `<site>/browse/<key>` link in Jira text for an issue Taskboard holds opens it in the
  Issue view, on top of the one shown (`issue_at_link`); any other link opens in the browser.
- Rejected: a pop-up of the site's link types (a choice the owner doesn't need; `GET issueLinkType` would be one
  more read); smart links (`inlineCard`: Jira renders them from its own lookups, Taskboard's renderer would need
  a second path); linking only keys Taskboard holds (Jira's issues outside the tracked Spaces are as relevant).

## Consequences

- A site that renamed or removed “Relates” refuses new links with Jira's reason.
- There is no removing or changing a link from Taskboard yet, so a mistaken link is fixed in Jira.
- A key-shaped word that isn't an issue (`UTF-8`, `ISO-9001`) becomes a link to a missing page; Jira's own editor
  only links keys it knows. Code (`` `UTF-8` ``) keeps such words plain.
