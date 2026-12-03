# 0036. Rich text renders from ADF in Rust and is sanitised in the page; nothing remote

## Status

Accepted (2026-10-29). Owner's bug report.
2026-12-03: folded in 0027 (Jira's rendered HTML, sanitised, every image a link).

## Context

Descriptions, rich text custom fields and comments are untrusted: anyone who can edit an issue on the site can
write them. The spec requires sanitising them, opening links in the default browser and blocking remote scripts
and frames; the webview loads nothing remote. Jira's `renderedFields` HTML loses formatting, because Jira Cloud
converts the document (ADF) to legacy wiki markup and then to HTML: inline code comes back as `<tt>`, and
`Shop()->cart->get_totals()` comes back with `->cart->` struck through. The ADF arrives with every issue and
comment (`fields.description`, `comment.body` in API v3).

## Decision

- **Rust renders ADF to HTML** (`src-tauri/src/adf/`, pure; [ADR 0001](0001-rust-owns-the-logic.md)). It escapes
  every text and writes only tags the page's sanitizer allows. Block nodes, inline nodes and marks map to plain
  HTML; panels, status lozenges, mentions and expands get fixed class names (`adf-*`). Unknown nodes render their
  text or children; a malformed document falls back to Jira's HTML.
- **Nothing remote** ([ADR 0020](0020-jira-site-and-atlassian-gateway-are-the-hosts.md)): an image attached to
  the issue becomes a placeholder the page fills through Rust
  ([ADR 0042](0042-inline-images-load-through-an-app-scheme.md)); other media become text chips ("Attachment · name"); links and smart links keep an `https` address or a path on the
  site, else no address.
- **Comments keep their ADF**: `cache.comment.body_adf` (migration `cache/0010`), filled by the sync and by the
  on-demand comment fetch.
- **The page sanitises every HTML string** (`IssueDetail.descriptionHtml`, `CustomField.html`,
  `ActivityItem.bodyHtml`), defense in depth: `src/lib/jiraHtml.ts` `sanitizeJiraHtml` runs DOMPurify with an
  allow-list of text, list, table, code and link tags, `href`/`alt`/`title`/`colspan`/`rowspan`/`start`, `tt` for
  old HTML and `class` filtered to the renderer's names: no `script`, `style`, `iframe`, `object`, `form`, inline
  styles, event handlers or data attributes beyond the image placeholder's.
- **Links** resolve against the Jira site; one that isn't `https` (or carries credentials) keeps its text and
  loses its address. `src/issue/JiraHtml.tsx` intercepts clicks and opens the address through `open_url`.
- Search text stays derived from Jira's HTML (`sync::map::html_to_text`): wording, not formatting, matters there.
- Rejected: showing Jira's rendered HTML (the first approach; loses inline code and invents strike-through);
  patching Jira's HTML (the strike-through can't be told apart from a real one); Atlaskit's renderer (large,
  loads remote resources).

## Consequences

- What the author wrote is what the owner sees, including code with `->` and `--`.
- New ADF node types show as their text until the renderer learns them.
- One function guards every place rich text appears (Peek, Issue view, comments); tests pin its behavior.
