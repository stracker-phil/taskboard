//! One issue in full: what the peek and the Issue view show, and the detail sync of its comments, web links
//! and history.

mod activity;
mod attachments;
pub mod commands;
mod comments;
mod detail;
mod download;
mod fetched;
mod history;
mod inline_image;
mod link_target;
mod markdown;
mod preview;
mod related;
mod web_links;

pub use activity::{ActivityItem, ChangeValue, issue_activity};
pub(crate) use activity::{field_names, status_names, user_names};
pub use attachments::{Attachment, attachments_of, is_on_site, keep_site_urls};
pub use comments::{issue_sync_comments, store_comment};
pub use detail::{CustomField, IssueDetail, issue_forget, issue_get};
pub use download::{save_new, save_to};
pub use history::{issue_sync_history, store_history};
pub use inline_image::{
    INLINE_IMAGE_SCHEME, InlineImage, MAX_INLINE_IMAGE_BYTES, attachment_image, image_path,
    image_response,
};
pub use link_target::issue_at_link;
pub use markdown::{browse_url, issue_markdown};
pub use preview::{
    attachment_file, attachment_name, cache_root, cached_path, clear as clear_attachment_cache,
    is_reusable, safe_filename,
};
pub use related::{Children, IssueLink, Related, RelatedIssue, issue_related, linked_keys};
pub use web_links::{
    WebLink, WebLinkKind, classify, issue_other_web_links, issue_sync_web_links, issue_web_links,
};
