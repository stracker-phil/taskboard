//! What the sync asks of an issue tracker (ADR 0029). Jira (`jira_source`) is the only source today; another
//! one (GitHub) is a second implementation, chosen in `SyncContext::source`.
//!
//! The few writes (`writes/`) go through it too. The answers keep Jira's shapes (`jira::dto`), which `map` turns into cache rows.

use std::future::Future;
use std::pin::Pin;

use serde_json::Value;

use crate::error::AppResult;
use crate::jira::SearchRequest;
use crate::jira::dto::{
    BulkFetch, Changelog, Comment, Field, Myself, Project, RemoteLink, SearchPage, Status,
    Transition, Version,
};

/// A source's answer, boxed so a source can sit behind `dyn Source`.
pub type Answer<'a, T> = Pin<Box<dyn Future<Output = AppResult<T>> + Send + 'a>>;

/// Which tracker a cached row comes from: the `source` column of `cache.issue`, `cache.space` and
/// `cache.comment` (and `cache.remote_link`, `cache.issue_history`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceKind {
    Jira,
}

impl SourceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Jira => "jira",
        }
    }
}

/// A query's issues, one page after another.
pub trait IssuePages: Send {
    /// The next page; `None` after the last page or after an error.
    fn next_page(
        &mut self,
    ) -> Pin<Box<dyn Future<Output = Option<AppResult<SearchPage>>> + Send + '_>>;
    /// Asks again from the failed page without `part` in `expand`; false when `expand` didn't hold it.
    fn without_expand(&mut self, part: &str) -> bool;
}

pub trait Source: Send + Sync {
    fn kind(&self) -> SourceKind;
    /// The tracker's fields, custom ones included.
    fn fields(&self) -> Answer<'_, Vec<Field>>;
    fn statuses(&self) -> Answer<'_, Vec<Status>>;
    /// Every space (project, repository) the user can see.
    fn spaces(&self) -> Answer<'_, Vec<Project>>;
    /// A space's releases, by its key.
    fn versions<'a>(&'a self, space_key: &'a str) -> Answer<'a, Vec<Version>>;
    /// Who the user is.
    fn myself(&self) -> Answer<'_, Myself>;
    /// About how many issues a query finds.
    fn count<'a>(&'a self, query: &'a str) -> Answer<'a, u64>;
    fn issues(&self, request: SearchRequest) -> Box<dyn IssuePages + '_>;
    /// Issues by id; missing ones are left out.
    fn fetch<'a>(&'a self, ids: &'a [String], fields: &'a [String]) -> Answer<'a, BulkFetch>;
    /// Every comment on an issue, oldest first.
    fn comments<'a>(&'a self, issue_key: &'a str) -> Answer<'a, Vec<Comment>>;
    /// An issue's web links (pull requests, documents), by its id.
    fn remote_links<'a>(&'a self, issue_id: &'a str) -> Answer<'a, Vec<RemoteLink>>;
    /// Every change to an issue's fields, oldest first, by its id.
    fn changelog<'a>(&'a self, issue_id: &'a str) -> Answer<'a, Vec<Changelog>>;
    /// An attachment's bytes, by its id.
    fn attachment_content<'a>(&'a self, attachment_id: &'a str) -> Answer<'a, Vec<u8>>;
    /// The moves the workflow allows from the issue's status, by its id.
    fn transitions<'a>(&'a self, issue_id: &'a str) -> Answer<'a, Vec<Transition>>;
    /// Write: adds a comment (an ADF document) to the issue (by id).
    fn add_comment<'a>(&'a self, issue_id: &'a str, body: Value) -> Answer<'a, Comment>;
    /// Write: moves the issue (by id) along a transition.
    fn transition<'a>(&'a self, issue_id: &'a str, transition_id: &'a str) -> Answer<'a, ()>;
    /// The priorities the issue's (by id) edit screen offers; empty when its priority can't be changed.
    fn priorities<'a>(&'a self, issue_id: &'a str) -> Answer<'a, Vec<String>>;
    /// Write: adds a web link to the issue (by id); answers the link's id.
    fn add_remote_link<'a>(
        &'a self,
        issue_id: &'a str,
        url: &'a str,
        title: &'a str,
    ) -> Answer<'a, String>;
    /// Write: links the issue (by id) to the other one (by key) with “relates to”.
    fn add_issue_link<'a>(&'a self, issue_id: &'a str, other_key: &'a str) -> Answer<'a, ()>;
    /// Write: sets the issue's (by id) priority by name.
    fn set_priority<'a>(&'a self, issue_id: &'a str, name: &'a str) -> Answer<'a, ()>;
    /// Write: renames the issue (by id).
    fn set_title<'a>(&'a self, issue_id: &'a str, title: &'a str) -> Answer<'a, ()>;
    /// Write: assigns the issue (by id) to the account, or unassigns it.
    fn assign<'a>(&'a self, issue_id: &'a str, account_id: Option<&'a str>) -> Answer<'a, ()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jira_is_stored_as_the_text_jira() {
        assert_eq!(SourceKind::Jira.as_str(), "jira");
    }
}
