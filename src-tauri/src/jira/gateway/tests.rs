//! The allowlist end to end: what each endpoint plans, what the guard accepts, and that nothing else passes.

use proptest::prelude::*;
use reqwest::Method;
use serde_json::{Value, json};
use url::Url;

use super::{
    Access, AccountId, AttachmentId, BadRequest, Endpoint, Expand, FieldIds, IssueRef, IssueRefs,
    IssueTitle, Jql, LinkTitle, PageToken, Planned, PriorityName, ProjectKey, TITLE_MAX,
    TransitionId, WebUrl, check,
};
use crate::error::AppError;
use crate::jira::capability::Capability;
use crate::jira::site::{Site, TokenKind};

const CLOUD_ID: &str = "11111111-2222-3333-4444-555555555555";
const EMAIL: &str = "alex.morgan@example.com";
const QUERY: &str = "project = NW AND status != Done ORDER BY created DESC";

fn classic() -> Site {
    Site::new("example", EMAIL, TokenKind::Classic, None).unwrap()
}

fn scoped() -> Site {
    Site::new("example", EMAIL, TokenKind::Scoped, Some(CLOUD_ID.into())).unwrap()
}

/// Both token kinds with the exact API base each one must call.
fn sites() -> [(String, Site); 2] {
    [
        (
            "https://example.atlassian.net/rest/api/3/".to_string(),
            classic(),
        ),
        (
            format!("https://api.atlassian.com/ex/jira/{CLOUD_ID}/rest/api/3/"),
            scoped(),
        ),
    ]
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}

fn fields() -> FieldIds {
    FieldIds::parse(&strings(&["summary", "customfield_10016"])).unwrap()
}

fn jql(text: &str) -> Jql {
    Jql::parse(text).unwrap()
}

fn project(key: &str) -> ProjectKey {
    ProjectKey::parse(key).unwrap()
}

fn issue(text: &str) -> IssueRef {
    IssueRef::parse(text).unwrap()
}

fn search(jql: Jql) -> Endpoint {
    Endpoint::SearchJql {
        jql,
        fields: fields(),
        expand: None,
        page_token: None,
    }
}

/// Every endpoint (REST ones with their path and query below the API base) with its method and body.
fn allowlist() -> Vec<(Endpoint, Method, &'static str, Option<Value>)> {
    let fields_json = json!(["summary", "customfield_10016"]);
    vec![
        (Endpoint::Myself, Method::GET, "myself", None),
        (Endpoint::Fields, Method::GET, "field", None),
        (Endpoint::Statuses, Method::GET, "status", None),
        (
            Endpoint::ProjectSearch { start_at: 0 },
            Method::GET,
            "project/search?startAt=0&maxResults=50",
            None,
        ),
        (
            Endpoint::ProjectSearch { start_at: 150 },
            Method::GET,
            "project/search?startAt=150&maxResults=50",
            None,
        ),
        (
            Endpoint::ProjectVersions {
                project: project("NW"),
            },
            Method::GET,
            "project/NW/versions",
            None,
        ),
        (
            Endpoint::MyPermissions {
                project: project("NW"),
            },
            Method::GET,
            "mypermissions?projectKey=NW&permissions=ASSIGN_ISSUES%2CTRANSITION_ISSUES%2CEDIT_ISSUES%2CADD_COMMENTS%2CLINK_ISSUES",
            None,
        ),
        (
            search(jql(QUERY)),
            Method::POST,
            "search/jql",
            Some(json!({ "jql": QUERY, "maxResults": 100, "fields": fields_json })),
        ),
        (
            Endpoint::SearchJql {
                jql: jql(QUERY),
                fields: fields(),
                expand: Some(Expand::parse("renderedFields").unwrap()),
                page_token: Some(PageToken::parse("tok_8f2a==").unwrap()),
            },
            Method::POST,
            "search/jql",
            Some(json!({
                "jql": QUERY,
                "maxResults": 100,
                "fields": fields_json,
                "expand": "renderedFields",
                "nextPageToken": "tok_8f2a==",
            })),
        ),
        (
            Endpoint::BulkFetch {
                issues: IssueRefs::parse(&strings(&["NW-1042", "10001"])).unwrap(),
                fields: fields(),
            },
            Method::POST,
            "issue/bulkfetch",
            Some(json!({ "issueIdsOrKeys": ["NW-1042", "10001"], "fields": fields_json })),
        ),
        (
            Endpoint::ApproximateCount { jql: jql(QUERY) },
            Method::POST,
            "search/approximate-count",
            Some(json!({ "jql": QUERY })),
        ),
        (
            Endpoint::IssueComments {
                issue: issue("NW-1042"),
                start_at: 200,
            },
            Method::GET,
            "issue/NW-1042/comment?startAt=200&maxResults=100&orderBy=created&expand=renderedBody",
            None,
        ),
        (
            Endpoint::IssueComments {
                issue: issue("10001"),
                start_at: 0,
            },
            Method::GET,
            "issue/10001/comment?startAt=0&maxResults=100&orderBy=created&expand=renderedBody",
            None,
        ),
        (
            Endpoint::IssueRemoteLinks {
                issue: issue("NW-1042"),
            },
            Method::GET,
            "issue/NW-1042/remotelink",
            None,
        ),
        (
            Endpoint::IssueRemoteLinks {
                issue: issue("10001"),
            },
            Method::GET,
            "issue/10001/remotelink",
            None,
        ),
        (
            Endpoint::IssueTransitions {
                issue: issue("NW-1042"),
            },
            Method::GET,
            "issue/NW-1042/transitions",
            None,
        ),
        (
            Endpoint::IssueTransitions {
                issue: issue("10001"),
            },
            Method::GET,
            "issue/10001/transitions",
            None,
        ),
        (
            Endpoint::IssueEditMeta {
                issue: issue("NW-1042"),
            },
            Method::GET,
            "issue/NW-1042/editmeta",
            None,
        ),
        (
            Endpoint::IssueEditMeta {
                issue: issue("10001"),
            },
            Method::GET,
            "issue/10001/editmeta",
            None,
        ),
        (
            Endpoint::IssueChangelog {
                issue: issue("NW-1042"),
                start_at: 0,
            },
            Method::GET,
            "issue/NW-1042/changelog?startAt=0&maxResults=100",
            None,
        ),
        (
            Endpoint::IssueChangelog {
                issue: issue("10001"),
                start_at: 300,
            },
            Method::GET,
            "issue/10001/changelog?startAt=300&maxResults=100",
            None,
        ),
        (
            Endpoint::AttachmentContent {
                attachment: AttachmentId::parse("80001").unwrap(),
            },
            Method::GET,
            "attachment/content/80001?redirect=false",
            None,
        ),
        (
            Endpoint::JqlParse { jql: jql(QUERY) },
            Method::POST,
            "jql/parse?validation=strict",
            Some(json!({ "queries": [QUERY] })),
        ),
    ]
}

fn plans(site: &Site) -> Vec<Planned> {
    let mut planned: Vec<Planned> = allowlist()
        .iter()
        .map(|(endpoint, ..)| endpoint.plan(site).unwrap())
        .collect();
    planned.push(Endpoint::TenantInfo.plan(site).unwrap());
    planned
}

/// A request built by hand, as a stored value or a bug might produce it.
fn planned(method: Method, url: &str) -> Planned {
    let body = (method == Method::POST).then(|| json!({}));
    Planned {
        method,
        url: Url::parse(url).unwrap(),
        body,
        authenticated: true,
        access: Access::Read,
        bad_request: BadRequest::Plain,
    }
}

/// `relative` hangs off the API base's origin or gateway prefix (before `rest/api/3/`).
fn url_for(site: &Site, relative: &str) -> String {
    let base = site.api_base().unwrap().to_string();
    let root = base.strip_suffix("rest/api/3/").unwrap().to_string();
    format!("{root}{relative}")
}

fn assert_refused(planned: &Planned, site: &Site, context: &str) {
    match check(planned, site) {
        Err(AppError::Internal(message)) => assert!(
            message.starts_with("Taskboard doesn't call"),
            "{context}: {message}"
        ),
        other => panic!("{context}: expected a refusal, got {other:?}"),
    }
}

#[test]
fn every_endpoint_plans_its_exact_method_url_and_body() {
    for (prefix, site) in sites() {
        for (endpoint, method, path, body) in allowlist() {
            let plan = endpoint.plan(&site).unwrap();
            assert_eq!(plan.url.as_str(), format!("{prefix}{path}"), "{endpoint:?}");
            assert_eq!(plan.method, method, "{endpoint:?}");
            assert_eq!(plan.body, body, "{endpoint:?}");
            assert!(plan.authenticated, "{endpoint:?}");
            assert_eq!(plan.access, Access::Read, "{endpoint:?}");
        }
    }
}

#[test]
fn tenant_info_is_an_unauthenticated_get_on_the_site_for_both_token_kinds() {
    for (_, site) in sites() {
        let plan = Endpoint::TenantInfo.plan(&site).unwrap();
        assert_eq!(
            plan.url.as_str(),
            "https://example.atlassian.net/_edge/tenant_info"
        );
        assert_eq!(plan.method, Method::GET);
        assert_eq!(plan.body, None);
        assert!(!plan.authenticated);
        assert_eq!(plan.access, Access::Read);
    }
}

#[test]
fn only_the_query_endpoints_read_a_bad_request_as_a_jql_error() {
    for site in [classic(), scoped()] {
        for (endpoint, ..) in allowlist() {
            let expected = match endpoint {
                Endpoint::SearchJql { .. }
                | Endpoint::ApproximateCount { .. }
                | Endpoint::JqlParse { .. } => BadRequest::Jql,
                _ => BadRequest::Plain,
            };
            assert_eq!(
                endpoint.plan(&site).unwrap().bad_request,
                expected,
                "{endpoint:?}"
            );
        }
    }
}

#[test]
fn a_project_key_that_could_change_a_query_is_refused_before_planning() {
    for key in [
        "",
        "nw",
        "NW\" OR project = \"INT",
        "NW ORDER BY created",
        "NW/versions",
        "NW?x=1",
    ] {
        assert!(
            matches!(ProjectKey::parse(key), Err(AppError::InvalidInput(_))),
            "{key:?}"
        );
    }
}

#[test]
fn only_digits_are_an_attachment_id() {
    assert_eq!(AttachmentId::parse("80001").unwrap().as_str(), "80001");
    for text in [
        "", "NW-1", "1/2", "..", "12a", " 1", "1 ", "-1", "1?x=1", "%31",
    ] {
        assert!(
            matches!(AttachmentId::parse(text), Err(AppError::InvalidInput(_))),
            "{text:?}"
        );
    }
}

#[test]
fn a_scoped_site_without_a_usable_cloud_id_plans_nothing_on_the_rest_api() {
    for cloud_id in [None, Some("../x"), Some("a/b"), Some("a?b")] {
        let site = Site::new(
            "example",
            EMAIL,
            TokenKind::Scoped,
            cloud_id.map(Into::into),
        )
        .unwrap();
        for (endpoint, ..) in allowlist() {
            assert!(
                matches!(endpoint.plan(&site), Err(AppError::NotConnected(_))),
                "{cloud_id:?} {endpoint:?}"
            );
        }
    }
}

#[test]
fn the_guard_accepts_every_planned_request_of_every_endpoint_for_both_token_kinds() {
    for (prefix, site) in sites() {
        for plan in plans(&site) {
            assert!(check(&plan, &site).is_ok(), "{prefix} {plan:?}");
        }
    }
}

#[test]
fn the_guard_accepts_the_allowed_requests_when_built_by_hand() {
    for (_, site) in sites() {
        for (method, relative) in [
            (Method::GET, "rest/api/3/myself"),
            (
                Method::GET,
                "rest/api/3/project/search?maxResults=50&startAt=0",
            ),
            (Method::GET, "rest/api/3/project/LUM/versions"),
            (Method::GET, "rest/api/3/issue/NW-1/comment"),
            (Method::GET, "rest/api/3/issue/NW-1/remotelink"),
            (Method::GET, "rest/api/3/issue/NW-1/changelog"),
            (
                Method::GET,
                "rest/api/3/issue/NW-1/changelog?startAt=0&maxResults=100",
            ),
            (Method::GET, "rest/api/3/attachment/content/80001"),
            (
                Method::GET,
                "rest/api/3/attachment/content/80001?redirect=false",
            ),
            (Method::POST, "rest/api/3/search/jql"),
            (Method::POST, "rest/api/3/jql/parse"),
        ] {
            let plan = planned(method, &url_for(&site, relative));
            assert!(check(&plan, &site).is_ok(), "{relative}");
        }
    }
}

#[test]
fn paths_methods_and_queries_outside_the_table_are_refused() {
    let cases = [
        (Method::GET, "rest/api/3/issue/1"),
        (Method::PUT, "rest/api/3/issue/1/transitions"),
        (Method::DELETE, "rest/api/3/issue/1/transitions"),
        (
            Method::GET,
            "rest/api/3/issue/1/transitions?expand=transitions.fields",
        ),
        (Method::POST, "rest/api/3/issue/1/comment"),
        (Method::POST, "rest/api/3/issue"),
        (Method::PUT, "rest/api/3/issue/NW-1"),
        (Method::DELETE, "rest/api/3/issue/NW-1"),
        (Method::POST, "rest/api/3/myself"),
        (Method::PUT, "rest/api/3/myself"),
        (Method::DELETE, "rest/api/3/myself"),
        (Method::PATCH, "rest/api/3/myself"),
        (Method::HEAD, "rest/api/3/myself"),
        (Method::OPTIONS, "rest/api/3/myself"),
        (Method::GET, "rest/api/3/search"),
        (Method::POST, "rest/api/3/search"),
        (Method::GET, "rest/api/2/myself"),
        (Method::POST, "rest/api/2/search"),
        (Method::GET, "rest/api/latest/myself"),
        (Method::GET, "rest/agile/1.0/board"),
        (Method::GET, "wiki/rest/api/content"),
        (Method::GET, "myself"),
        (Method::GET, "rest/api/3"),
        (Method::GET, "rest/api/3/"),
        (Method::GET, "rest/api/3//myself"),
        (Method::POST, "rest/api/3/field"),
        (Method::POST, "rest/api/3/status"),
        (Method::POST, "rest/api/3/project/search"),
        (Method::POST, "rest/api/3/project/NW/versions"),
        (Method::PUT, "rest/api/3/project/NW/versions"),
        (Method::GET, "rest/api/3/search/jql"),
        (Method::GET, "rest/api/3/search/approximate-count"),
        (Method::GET, "rest/api/3/issue/bulkfetch"),
        (Method::GET, "rest/api/3/jql/parse"),
        (Method::PUT, "rest/api/3/search/jql"),
        (Method::DELETE, "rest/api/3/issue/NW-1/comment"),
        (Method::GET, "rest/api/3/myself?x=1"),
        (Method::GET, "rest/api/3/field?startAt=0"),
        (Method::GET, "rest/api/3/project/search?startAt=0&bogus=1"),
        (Method::GET, "rest/api/3/project/search?startAt=0&startAt=1"),
        (
            Method::GET,
            "rest/api/3/project/NW/versions?expand=projectKey",
        ),
        (
            Method::GET,
            "rest/api/3/issue/NW-1/comment?startAt=0&fields=*all",
        ),
        (
            Method::GET,
            "rest/api/3/issue/NW-1/comment?expand=renderedBody&expand=x",
        ),
        (Method::POST, "rest/api/3/search/jql?jql=x"),
        (Method::POST, "rest/api/3/search/approximate-count?jql=x"),
        (
            Method::POST,
            "rest/api/3/jql/parse?validation=strict&validation=strict",
        ),
        (Method::POST, "rest/api/3/jql/parse?validation=strict&x=1"),
        (Method::POST, "rest/api/3/jql/parse?x=1"),
        (Method::GET, "rest/api/3/myself/"),
        (Method::GET, "rest/api/3/project/NW/versions/"),
        (Method::GET, "rest/api/3/issue/NW-1/comment/"),
        (Method::GET, "rest/api/3/project/NW%2F..%2Fx/versions"),
        (Method::GET, "rest/api/3/project/NW%2Fversions"),
        (Method::GET, "rest/api/3/issue/%2e%2e/comment"),
        (Method::GET, "rest/api/3/issue/NW-1%2Ftransitions/comment"),
        (Method::GET, "rest/api/3/issue/NW%2D1/comment"),
        (Method::GET, "rest/api/3/project/nw/versions"),
        (Method::GET, "rest/api/3/project/N-W/versions"),
        (Method::GET, "rest/api/3/project//versions"),
        (Method::GET, "rest/api/3/issue//comment"),
        (Method::GET, "rest/api/3/issue/NW-/comment"),
        (Method::GET, "rest/api/3/issue/-1/comment"),
        (Method::GET, "rest/api/3/issue/nw-1/comment"),
        (Method::POST, "rest/api/3/issue/NW-1/remotelink"),
        (Method::PUT, "rest/api/3/issue/NW-1/remotelink"),
        (Method::DELETE, "rest/api/3/issue/NW-1/remotelink"),
        (Method::GET, "rest/api/3/issue/NW-1/remotelink?globalId=x"),
        (Method::GET, "rest/api/3/issue/NW-1/remotelink/70001"),
        (Method::DELETE, "rest/api/3/issue/NW-1/remotelink/70001"),
        (Method::GET, "rest/api/3/issue/NW-1/remotelink/"),
        (Method::GET, "rest/api/3/issue/%2e%2e/remotelink"),
        (Method::GET, "rest/api/3/issue/nw-1/remotelink"),
        (Method::GET, "rest/api/3/issue//remotelink"),
        (Method::GET, "rest/api/3/issue/-1/remotelink"),
        (Method::POST, "rest/api/3/issue/NW-1/changelog"),
        (Method::PUT, "rest/api/3/issue/NW-1/changelog"),
        (Method::DELETE, "rest/api/3/issue/NW-1/changelog"),
        (
            Method::GET,
            "rest/api/3/issue/NW-1/changelog?startAt=0&startAt=1",
        ),
        (Method::GET, "rest/api/3/issue/NW-1/changelog?expand=x"),
        (Method::GET, "rest/api/3/issue/NW-1/changelog/list"),
        (Method::GET, "rest/api/3/issue/NW-1/changelog/"),
        (Method::GET, "rest/api/3/issue/%2e%2e/changelog"),
        (Method::GET, "rest/api/3/issue/nw-1/changelog"),
        (Method::GET, "rest/api/3/issue//changelog"),
        (Method::GET, "rest/api/3/issue/-1/changelog"),
        (Method::POST, "rest/api/3/changelog/bulkfetch"),
        (
            Method::POST,
            "rest/api/3/attachment/content/80001?redirect=false",
        ),
        (
            Method::DELETE,
            "rest/api/3/attachment/content/80001?redirect=false",
        ),
        (
            Method::GET,
            "rest/api/3/attachment/content/80001?other=false",
        ),
        (
            Method::GET,
            "rest/api/3/attachment/content/80001?redirect=false&redirect=false",
        ),
        (
            Method::GET,
            "rest/api/3/attachment/content/80001?redirect=false&x=1",
        ),
        (
            Method::GET,
            "rest/api/3/attachment/content/NW-1?redirect=false",
        ),
        (
            Method::GET,
            "rest/api/3/attachment/content/abc?redirect=false",
        ),
        (
            Method::GET,
            "rest/api/3/attachment/content/%2e%2e?redirect=false",
        ),
        (
            Method::GET,
            "rest/api/3/attachment/content/1%2F2?redirect=false",
        ),
        (Method::GET, "rest/api/3/attachment/content/?redirect=false"),
        (
            Method::GET,
            "rest/api/3/attachment/content/80001/extra?redirect=false",
        ),
        (Method::GET, "rest/api/3/attachment/80001?redirect=false"),
    ];
    for (label, site) in sites() {
        for (method, relative) in &cases {
            let plan = planned(method.clone(), &url_for(&site, relative));
            assert_refused(&plan, &site, &format!("{label} {method} {relative}"));
        }
    }
}

#[test]
fn a_request_with_another_origin_than_the_site_is_refused() {
    for (label, site) in sites() {
        let good = url_for(&site, "rest/api/3/myself");
        let host = Url::parse(&good).unwrap().host_str().unwrap().to_string();
        let variants = [
            ("fragment", format!("{good}#frag")),
            (
                "user and password",
                good.replacen("https://", "https://user:secret@", 1),
            ),
            ("user", good.replacen("https://", "https://user@", 1)),
            (
                "another port",
                good.replacen(&host, &format!("{host}:8443"), 1),
            ),
            ("another host", good.replacen(&host, "evil.example.com", 1)),
            (
                "lookalike host",
                good.replacen(&host, &format!("{host}.evil.example.com"), 1),
            ),
            (
                "host as subdomain",
                good.replacen(&host, &format!("evil.{host}"), 1),
            ),
            ("another scheme", good.replacen("https://", "http://", 1)),
            ("loopback", good.replacen(&host, "127.0.0.1", 1)),
        ];
        for (what, url) in variants {
            assert_refused(
                &planned(Method::GET, &url),
                &site,
                &format!("{label} {what}"),
            );
        }
    }
}

#[test]
fn a_request_for_the_other_token_kinds_base_is_refused() {
    let classic_url = url_for(&classic(), "rest/api/3/myself");
    let scoped_url = url_for(&scoped(), "rest/api/3/myself");
    let other_cloud =
        "https://api.atlassian.com/ex/jira/99999999-8888-7777-6666-555555555555/rest/api/3/myself";
    let without_cloud = "https://api.atlassian.com/rest/api/3/myself";
    let cloud_on_site =
        format!("https://example.atlassian.net/ex/jira/{CLOUD_ID}/rest/api/3/myself");
    let other_site = "https://other.atlassian.net/rest/api/3/myself";

    assert_refused(
        &planned(Method::GET, &classic_url),
        &scoped(),
        "classic url, scoped site",
    );
    for (what, url) in [
        ("scoped url", scoped_url.as_str()),
        ("another cloud id", other_cloud),
        ("gateway without cloud id", without_cloud),
        ("cloud path on the site", cloud_on_site.as_str()),
        ("another site", other_site),
    ] {
        assert_refused(
            &planned(Method::GET, url),
            &classic(),
            &format!("classic site, {what}"),
        );
    }
    for (what, url) in [
        ("another cloud id", other_cloud),
        ("gateway without cloud id", without_cloud),
        ("cloud path on the site", cloud_on_site.as_str()),
    ] {
        assert_refused(
            &planned(Method::GET, url),
            &scoped(),
            &format!("scoped site, {what}"),
        );
    }
}

#[test]
fn a_get_with_a_body_is_refused() {
    for (_, site) in sites() {
        let mut plan = planned(Method::GET, &url_for(&site, "rest/api/3/myself"));
        plan.body = Some(json!({ "jql": "x" }));
        assert_refused(&plan, &site, "GET with a body");
    }
}

#[test]
fn a_rest_request_without_credentials_is_refused() {
    for (_, site) in sites() {
        let mut plan = planned(Method::GET, &url_for(&site, "rest/api/3/myself"));
        plan.authenticated = false;
        assert_refused(&plan, &site, "unauthenticated REST request");
    }
}

#[test]
fn a_tenant_info_request_with_credentials_or_another_shape_is_refused() {
    for (_, site) in sites() {
        let mut with_credentials = planned(
            Method::GET,
            "https://example.atlassian.net/_edge/tenant_info",
        );
        with_credentials.authenticated = true;
        assert_refused(&with_credentials, &site, "authenticated tenant info");

        for (what, method, url) in [
            (
                "POST",
                Method::POST,
                "https://example.atlassian.net/_edge/tenant_info",
            ),
            (
                "query",
                Method::GET,
                "https://example.atlassian.net/_edge/tenant_info?x=1",
            ),
            (
                "other path",
                Method::GET,
                "https://example.atlassian.net/_edge/other",
            ),
            (
                "another host",
                Method::GET,
                "https://evil.example.com/_edge/tenant_info",
            ),
            (
                "gateway host",
                Method::GET,
                "https://api.atlassian.com/_edge/tenant_info",
            ),
        ] {
            let mut plan = planned(method, url);
            plan.authenticated = false;
            assert_refused(&plan, &site, what);
        }
    }
}

#[test]
fn checking_permissions_is_a_projects_read() {
    let endpoint = Endpoint::MyPermissions {
        project: project("OPS"),
    };

    assert_eq!(endpoint.capability(), Capability::Projects);
    assert_eq!(endpoint.plan(&classic()).unwrap().access, Access::Read);
}

#[test]
fn the_permissions_check_takes_only_the_project_key_and_the_permissions() {
    let permissions = "ASSIGN_ISSUES,EDIT_ISSUES";
    for (_, site) in sites() {
        let accepted = format!("rest/api/3/mypermissions?projectKey=NW&permissions={permissions}");
        assert!(
            check(&planned(Method::GET, &url_for(&site, &accepted)), &site).is_ok(),
            "{accepted}"
        );

        for (method, relative) in [
            (
                Method::GET,
                format!("rest/api/3/mypermissions?projectKey=NW&permissions={permissions}&x=1"),
            ),
            (
                Method::GET,
                format!(
                    "rest/api/3/mypermissions?projectKey=NW&projectKey=OPS&permissions={permissions}"
                ),
            ),
            (
                Method::POST,
                format!("rest/api/3/mypermissions?projectKey=NW&permissions={permissions}"),
            ),
            (
                Method::PUT,
                format!("rest/api/3/mypermissions?projectKey=NW&permissions={permissions}"),
            ),
            (
                Method::DELETE,
                format!("rest/api/3/mypermissions?projectKey=NW&permissions={permissions}"),
            ),
            (Method::GET, "rest/api/3/mypermissions/NW".to_string()),
        ] {
            assert_refused(
                &planned(method.clone(), &url_for(&site, &relative)),
                &site,
                &format!("{method} {relative}"),
            );
        }
    }
}

#[test]
fn a_write_is_refused_even_on_an_allowed_read_path() {
    for (_, site) in sites() {
        for mut plan in plans(&site) {
            plan.access = Access::Write;
            assert_refused(&plan, &site, &format!("write {}", plan.url));
        }
    }
}

#[test]
fn tampering_with_a_planned_request_makes_the_guard_refuse_it() {
    for (_, site) in sites() {
        for plan in plans(&site) {
            let context = plan.url.to_string();

            let mut other_method = plan.clone();
            other_method.method = if plan.method == Method::GET {
                Method::POST
            } else {
                Method::GET
            };
            assert_refused(&other_method, &site, &format!("swapped method {context}"));

            let mut extra_query = plan.clone();
            extra_query.url.query_pairs_mut().append_pair("extra", "1");
            assert_refused(&extra_query, &site, &format!("extra query {context}"));

            let mut fragment = plan.clone();
            fragment.url.set_fragment(Some("frag"));
            assert_refused(&fragment, &site, &format!("fragment {context}"));

            let mut flipped = plan.clone();
            flipped.authenticated = !plan.authenticated;
            assert_refused(&flipped, &site, &format!("flipped credentials {context}"));

            if plan.method == Method::GET {
                let mut with_body = plan.clone();
                with_body.body = Some(json!({}));
                assert_refused(&with_body, &site, &format!("GET body {context}"));
            }
        }
    }
}

const ACCOUNT: &str = "5b10ac8d82e05b22cc7d4ef5";

fn account(text: &str) -> AccountId {
    AccountId::parse(text).unwrap()
}

fn assign(issue_text: &str, account: Option<AccountId>) -> Endpoint {
    Endpoint::AssignIssue {
        issue: issue(issue_text),
        account,
    }
}

/// A write built by hand, as a stored value or a bug might produce it.
fn write_request(method: Method, url: &str, access: Access) -> Planned {
    Planned {
        method,
        url: Url::parse(url).unwrap(),
        body: Some(json!({ "accountId": null })),
        authenticated: true,
        access,
        bad_request: BadRequest::Plain,
    }
}

#[test]
fn assigning_an_issue_plans_a_put_with_the_account_id_in_the_body() {
    for (prefix, site) in sites() {
        for (target, who, body) in [
            (
                "NW-1042",
                Some(ACCOUNT),
                json!({ "accountId": "5b10ac8d82e05b22cc7d4ef5" }),
            ),
            (
                "10001",
                Some("712020:2b4fc8a1-0c3e-4d7e-9f51-2a6b1c9d0e7f"),
                json!({ "accountId": "712020:2b4fc8a1-0c3e-4d7e-9f51-2a6b1c9d0e7f" }),
            ),
            ("NW-1042", None, json!({ "accountId": null })),
        ] {
            let plan = assign(target, who.map(account)).plan(&site).unwrap();

            assert_eq!(
                plan.url.as_str(),
                format!("{prefix}issue/{target}/assignee"),
                "{target} {who:?}"
            );
            assert_eq!(plan.method, Method::PUT, "{target} {who:?}");
            assert_eq!(plan.body, Some(body), "{target} {who:?}");
            assert!(plan.authenticated, "{target} {who:?}");
            assert_eq!(plan.access, Access::Write, "{target} {who:?}");
            assert_eq!(plan.bad_request, BadRequest::Plain, "{target} {who:?}");
            assert!(check(&plan, &site).is_ok(), "{prefix} {target} {who:?}");
        }
    }
}

#[test]
fn the_assign_request_is_refused_once_it_is_planned_as_a_read_or_changed_in_shape() {
    for (label, site) in sites() {
        let plan = assign("NW-1", Some(account(ACCOUNT))).plan(&site).unwrap();

        let mut as_read = plan.clone();
        as_read.access = Access::Read;
        assert_refused(&as_read, &site, &format!("{label} planned as a read"));

        let mut unauthenticated = plan.clone();
        unauthenticated.authenticated = false;
        assert_refused(&unauthenticated, &site, &format!("{label} unauthenticated"));

        let mut with_query = plan.clone();
        with_query
            .url
            .query_pairs_mut()
            .append_pair("notifyUsers", "false");
        assert_refused(&with_query, &site, &format!("{label} with a query"));

        let mut with_fragment = plan.clone();
        with_fragment.url.set_fragment(Some("frag"));
        assert_refused(&with_fragment, &site, &format!("{label} with a fragment"));

        for method in [Method::POST, Method::DELETE, Method::PATCH, Method::GET] {
            let mut other = plan.clone();
            other.method = method.clone();
            assert_refused(&other, &site, &format!("{label} as {method}"));
        }
    }
}

#[test]
fn paths_beside_the_assignee_path_may_not_be_written() {
    let writes = [
        (Method::PUT, "rest/api/3/issue/NW-1/comment"),
        (Method::PUT, "rest/api/3/issue/NW-1/assignee/"),
        (Method::PUT, "rest/api/3/issue/NW-1/assignee/extra"),
        (Method::PUT, "rest/api/3/issue/NW-1/assignee?accountId=x"),
        (Method::PUT, "rest/api/3/issue/NW-1/assignee?x=1"),
        (Method::PUT, "rest/api/3/issue/%2e%2e/assignee"),
        (Method::PUT, "rest/api/3/issue/..%2Fmyself/assignee"),
        (Method::PUT, "rest/api/3/issue/NW-1%2Fcomment/assignee"),
        (Method::PUT, "rest/api/3/issue/NW%2D1/assignee"),
        (Method::PUT, "rest/api/3/issue/nw-1/assignee"),
        (Method::PUT, "rest/api/3/issue//assignee"),
        (Method::PUT, "rest/api/3/issue/-1/assignee"),
        (Method::PUT, "rest/api/3/user/assignee"),
        (Method::PUT, "rest/api/3/myself"),
        (Method::PUT, "rest/api/2/issue/NW-1/assignee"),
        (Method::POST, "rest/api/3/issue/NW-1/assignee"),
        (Method::DELETE, "rest/api/3/issue/NW-1/assignee"),
        (Method::PATCH, "rest/api/3/issue/NW-1/assignee"),
        (Method::DELETE, "rest/api/3/issue/NW-1"),
    ];
    for (label, site) in sites() {
        for (method, relative) in &writes {
            let plan = write_request(method.clone(), &url_for(&site, relative), Access::Write);
            assert_refused(&plan, &site, &format!("{label} {method} {relative}"));
        }
    }
}

#[test]
fn reading_the_assignee_path_is_refused() {
    for (label, site) in sites() {
        for method in [Method::GET, Method::PUT, Method::POST] {
            let mut plan = write_request(
                method.clone(),
                &url_for(&site, "rest/api/3/issue/x/assignee"),
                Access::Read,
            );
            if method == Method::GET {
                plan.body = None;
            }
            assert_refused(
                &plan,
                &site,
                &format!("{label} read {method} issue/x/assignee"),
            );
        }
        let plan = planned(
            Method::GET,
            &url_for(&site, "rest/api/3/issue/NW-1/assignee"),
        );
        assert_refused(&plan, &site, &format!("{label} GET issue/NW-1/assignee"));
    }
}

#[test]
fn a_put_with_a_body_is_accepted_on_the_assignee_path_while_a_get_with_a_body_is_not() {
    for (_, site) in sites() {
        let url = url_for(&site, "rest/api/3/issue/NW-1/assignee");
        assert!(check(&write_request(Method::PUT, &url, Access::Write), &site).is_ok());

        let mut get_with_body = write_request(Method::GET, &url, Access::Write);
        get_with_body.body = Some(json!({}));
        assert_refused(
            &get_with_body,
            &site,
            "GET with a body on the assignee path",
        );
    }
}

fn transition(issue_text: &str, id: &str) -> Endpoint {
    Endpoint::TransitionIssue {
        issue: issue(issue_text),
        transition: TransitionId::parse(id).unwrap(),
    }
}

#[test]
fn a_transition_id_is_digits_only() {
    for (text, valid) in [
        ("31", true),
        ("5", true),
        ("", false),
        ("-1", false),
        ("3a", false),
        ("3/1", false),
        ("../31", false),
        (" 31", false),
        ("NW-1", false),
    ] {
        assert_eq!(TransitionId::parse(text).is_ok(), valid, "{text:?}");
    }
}

#[test]
fn moving_an_issue_plans_a_post_with_the_transition_id_in_the_body() {
    for (prefix, site) in sites() {
        for target in ["NW-1042", "10001"] {
            let plan = transition(target, "31").plan(&site).unwrap();

            assert_eq!(
                plan.url.as_str(),
                format!("{prefix}issue/{target}/transitions"),
                "{target}"
            );
            assert_eq!(plan.method, Method::POST, "{target}");
            assert_eq!(
                plan.body,
                Some(json!({ "transition": { "id": "31" } })),
                "{target}"
            );
            assert!(plan.authenticated, "{target}");
            assert_eq!(plan.access, Access::Write, "{target}");
            assert_eq!(plan.bad_request, BadRequest::Plain, "{target}");
            assert!(check(&plan, &site).is_ok(), "{prefix} {target}");
        }
    }
}

#[test]
fn the_transition_request_is_refused_once_it_is_planned_as_a_read_or_changed_in_shape() {
    for (label, site) in sites() {
        let plan = transition("NW-1", "31").plan(&site).unwrap();

        let mut as_read = plan.clone();
        as_read.access = Access::Read;
        assert_refused(&as_read, &site, &format!("{label} planned as a read"));

        let mut unauthenticated = plan.clone();
        unauthenticated.authenticated = false;
        assert_refused(&unauthenticated, &site, &format!("{label} unauthenticated"));

        let mut with_query = plan.clone();
        with_query.url.query_pairs_mut().append_pair("expand", "x");
        assert_refused(&with_query, &site, &format!("{label} with a query"));

        for method in [Method::PUT, Method::DELETE, Method::PATCH] {
            let mut other = plan.clone();
            other.method = method.clone();
            assert_refused(&other, &site, &format!("{label} as {method}"));
        }
    }
}

#[test]
fn reading_transitions_is_a_read_and_writing_them_is_a_write() {
    for (label, site) in sites() {
        let url = url_for(&site, "rest/api/3/issue/NW-1/transitions");

        let get = planned(Method::GET, &url);
        assert!(check(&get, &site).is_ok(), "{label} GET");

        let mut get_as_write = get.clone();
        get_as_write.access = Access::Write;
        assert_refused(&get_as_write, &site, &format!("{label} GET as a write"));

        let post = write_request(Method::POST, &url, Access::Write);
        assert!(check(&post, &site).is_ok(), "{label} POST");

        let post_as_read = write_request(Method::POST, &url, Access::Read);
        assert_refused(&post_as_read, &site, &format!("{label} POST as a read"));
    }
}

fn add_comment(issue_text: &str) -> Endpoint {
    Endpoint::AddComment {
        issue: issue(issue_text),
        body: crate::adf::from_markdown("Checked on staging", &[]),
    }
}

#[test]
fn adding_a_comment_plans_a_post_with_the_adf_body_and_the_rendered_body_expansion() {
    for (prefix, site) in sites() {
        for target in ["NW-1042", "10001"] {
            let plan = add_comment(target).plan(&site).unwrap();

            assert_eq!(
                plan.url.as_str(),
                format!("{prefix}issue/{target}/comment?expand=renderedBody"),
                "{target}"
            );
            assert_eq!(plan.method, Method::POST, "{target}");
            assert_eq!(
                plan.body,
                Some(json!({ "body": crate::adf::from_markdown("Checked on staging", &[]) })),
                "{target}"
            );
            assert!(plan.authenticated, "{target}");
            assert_eq!(plan.access, Access::Write, "{target}");
            assert_eq!(plan.bad_request, BadRequest::Plain, "{target}");
            assert!(check(&plan, &site).is_ok(), "{prefix} {target}");
        }
    }
}

#[test]
fn the_comment_request_is_refused_once_it_is_planned_as_a_read_or_changed_in_shape() {
    for (label, site) in sites() {
        let plan = add_comment("NW-1").plan(&site).unwrap();

        let mut as_read = plan.clone();
        as_read.access = Access::Read;
        assert_refused(&as_read, &site, &format!("{label} planned as a read"));

        let mut unauthenticated = plan.clone();
        unauthenticated.authenticated = false;
        assert_refused(&unauthenticated, &site, &format!("{label} unauthenticated"));

        let mut other_key = plan.clone();
        other_key
            .url
            .query_pairs_mut()
            .append_pair("notifyUsers", "false");
        assert_refused(&other_key, &site, &format!("{label} with another key"));

        let mut twice = plan.clone();
        twice.url.query_pairs_mut().append_pair("expand", "x");
        assert_refused(&twice, &site, &format!("{label} with expand twice"));

        let mut with_fragment = plan.clone();
        with_fragment.url.set_fragment(Some("frag"));
        assert_refused(&with_fragment, &site, &format!("{label} with a fragment"));

        for method in [Method::PUT, Method::DELETE, Method::PATCH] {
            let mut other = plan.clone();
            other.method = method.clone();
            assert_refused(&other, &site, &format!("{label} as {method}"));
        }
    }
}

#[test]
fn comments_are_read_with_their_own_keys_and_written_with_expand_only() {
    for (label, site) in sites() {
        let base = url_for(&site, "rest/api/3/issue/NW-1/comment");

        let read = planned(Method::GET, &format!("{base}?startAt=0&orderBy=created"));
        assert!(check(&read, &site).is_ok(), "{label} read with its keys");

        let mut read_as_write = read.clone();
        read_as_write.access = Access::Write;
        assert_refused(&read_as_write, &site, &format!("{label} GET as a write"));

        let write = write_request(
            Method::POST,
            &format!("{base}?expand=renderedBody"),
            Access::Write,
        );
        assert!(check(&write, &site).is_ok(), "{label} write with expand");

        let write_with_read_keys =
            write_request(Method::POST, &format!("{base}?startAt=0"), Access::Write);
        assert_refused(
            &write_with_read_keys,
            &site,
            &format!("{label} write with a read key"),
        );

        let post_as_read = write_request(
            Method::POST,
            &format!("{base}?expand=renderedBody"),
            Access::Read,
        );
        assert_refused(&post_as_read, &site, &format!("{label} POST as a read"));
    }
}

fn set_priority(issue_text: &str, name: &str) -> Endpoint {
    Endpoint::SetPriority {
        issue: issue(issue_text),
        priority: PriorityName::parse(name).unwrap(),
    }
}

#[test]
fn setting_a_priority_plans_a_put_on_the_issue_with_the_name_in_the_fields() {
    for (prefix, site) in sites() {
        for (target, name) in [("NW-1042", "High"), ("10001", "Lowest")] {
            let plan = set_priority(target, name).plan(&site).unwrap();

            assert_eq!(
                plan.url.as_str(),
                format!("{prefix}issue/{target}"),
                "{target} {name}"
            );
            assert_eq!(plan.method, Method::PUT, "{target} {name}");
            assert_eq!(
                plan.body,
                Some(json!({ "fields": { "priority": { "name": name } } })),
                "{target} {name}"
            );
            assert!(plan.authenticated, "{target} {name}");
            assert_eq!(plan.access, Access::Write, "{target} {name}");
            assert_eq!(plan.bad_request, BadRequest::Plain, "{target} {name}");
            assert!(check(&plan, &site).is_ok(), "{prefix} {target} {name}");
        }
    }
}

fn set_title(issue_text: &str, title: &str) -> Endpoint {
    Endpoint::SetTitle {
        issue: issue(issue_text),
        title: IssueTitle::parse(title).unwrap(),
    }
}

#[test]
fn renaming_plans_a_put_on_the_issue_with_only_the_summary_in_the_fields() {
    for (prefix, site) in sites() {
        for (target, title) in [
            ("NW-1042", "Checkout: new copy"),
            ("10001", "Größe \"x\" & y"),
        ] {
            let endpoint = set_title(target, title);
            let plan = endpoint.plan(&site).unwrap();

            assert_eq!(endpoint.capability(), Capability::ChangeTitle);
            assert_eq!(
                plan.url.as_str(),
                format!("{prefix}issue/{target}"),
                "{target} {title}"
            );
            assert_eq!(plan.method, Method::PUT, "{target} {title}");
            assert_eq!(
                plan.body,
                Some(json!({ "fields": { "summary": title } })),
                "{target} {title}"
            );
            assert!(plan.authenticated, "{target} {title}");
            assert_eq!(plan.access, Access::Write, "{target} {title}");
            assert_eq!(plan.bad_request, BadRequest::Plain, "{target} {title}");
            assert!(check(&plan, &site).is_ok(), "{prefix} {target} {title}");
        }
    }
}

#[test]
fn the_title_request_is_refused_once_it_is_planned_as_a_read_or_changed_in_shape() {
    for (label, site) in sites() {
        let plan = set_title("NW-1", "Spec").plan(&site).unwrap();

        let mut as_read = plan.clone();
        as_read.access = Access::Read;
        assert_refused(&as_read, &site, &format!("{label} planned as a read"));

        let mut with_query = plan.clone();
        with_query
            .url
            .query_pairs_mut()
            .append_pair("notifyUsers", "false");
        assert_refused(&with_query, &site, &format!("{label} with a query"));

        for method in [Method::POST, Method::DELETE, Method::PATCH, Method::GET] {
            let mut other = plan.clone();
            other.method = method.clone();
            assert_refused(&other, &site, &format!("{label} as {method}"));
        }
    }
}

#[test]
fn the_permissions_check_lists_each_permission_once_in_the_order_of_first_use() {
    assert_eq!(
        super::endpoint::change_permissions(),
        [
            "ASSIGN_ISSUES",
            "TRANSITION_ISSUES",
            "EDIT_ISSUES",
            "ADD_COMMENTS",
            "LINK_ISSUES"
        ]
    );
}

#[test]
fn a_title_is_one_to_255_characters_counted_as_characters() {
    let longest = "a".repeat(TITLE_MAX);
    let wide = "ä".repeat(TITLE_MAX);
    for title in [
        "Checkout: address validation",
        "x",
        longest.as_str(),
        wide.as_str(),
    ] {
        assert_eq!(IssueTitle::parse(title).unwrap().as_str(), title);
    }
    assert_eq!(TITLE_MAX, 255);
}

#[test]
fn a_blank_oversized_or_multiline_title_is_refused() {
    let too_long = "a".repeat(TITLE_MAX + 1);
    let too_long_wide = "ä".repeat(TITLE_MAX + 1);
    for title in [
        "",
        " ",
        "\t \n",
        "Two\nlines",
        "Tab\tbed",
        "Nul\0l",
        too_long.as_str(),
        too_long_wide.as_str(),
    ] {
        assert!(
            matches!(IssueTitle::parse(title), Err(AppError::InvalidInput(_))),
            "{title:?}"
        );
    }
}

#[test]
fn the_priority_request_is_refused_once_it_is_planned_as_a_read_or_changed_in_shape() {
    for (label, site) in sites() {
        let plan = set_priority("NW-1", "High").plan(&site).unwrap();

        let mut as_read = plan.clone();
        as_read.access = Access::Read;
        assert_refused(&as_read, &site, &format!("{label} planned as a read"));

        let mut unauthenticated = plan.clone();
        unauthenticated.authenticated = false;
        assert_refused(&unauthenticated, &site, &format!("{label} unauthenticated"));

        let mut with_query = plan.clone();
        with_query
            .url
            .query_pairs_mut()
            .append_pair("notifyUsers", "false");
        assert_refused(&with_query, &site, &format!("{label} with a query"));

        let mut with_fragment = plan.clone();
        with_fragment.url.set_fragment(Some("frag"));
        assert_refused(&with_fragment, &site, &format!("{label} with a fragment"));

        for method in [Method::POST, Method::DELETE, Method::PATCH, Method::GET] {
            let mut other = plan.clone();
            other.method = method.clone();
            assert_refused(&other, &site, &format!("{label} as {method}"));
        }
    }
}

#[test]
fn only_a_plain_issue_reference_may_be_edited() {
    let paths = [
        "rest/api/3/issue/",
        "rest/api/3/issue",
        "rest/api/3/issue/NW-1/",
        "rest/api/3/issue/%2e%2e",
        "rest/api/3/issue/NW-1%2Fcomment",
        "rest/api/3/issue/nw-1",
        "rest/api/3/issue/-1",
        "rest/api/2/issue/NW-1",
        "rest/api/3/issue/NW-1?x=1",
    ];
    for (label, site) in sites() {
        for relative in paths {
            let plan = write_request(Method::PUT, &url_for(&site, relative), Access::Write);
            assert_refused(&plan, &site, &format!("{label} PUT {relative}"));
        }
    }
}

#[test]
fn reading_the_edit_screen_is_a_read_and_writing_it_is_refused() {
    for (label, site) in sites() {
        let url = url_for(&site, "rest/api/3/issue/NW-1/editmeta");

        let get = planned(Method::GET, &url);
        assert!(check(&get, &site).is_ok(), "{label} GET");

        let mut get_as_write = get.clone();
        get_as_write.access = Access::Write;
        assert_refused(&get_as_write, &site, &format!("{label} GET as a write"));

        for method in [Method::PUT, Method::POST] {
            let plan = write_request(method.clone(), &url, Access::Write);
            assert_refused(&plan, &site, &format!("{label} {method} editmeta"));
        }
    }
}

#[test]
fn a_priority_name_is_text_up_to_255_bytes_without_control_characters() {
    let longest = "a".repeat(255);
    for name in [
        "High",
        "Highest",
        "Won't fix",
        "Très haut",
        longest.as_str(),
    ] {
        assert_eq!(PriorityName::parse(name).unwrap().as_str(), name);
    }
}

#[test]
fn an_empty_blank_oversized_or_control_character_priority_name_is_refused() {
    let too_long = "a".repeat(256);
    for name in [
        "",
        " ",
        "\t\n ",
        "Hi\ngh",
        "Hi\0gh",
        "High\u{1b}[31m",
        "\u{7f}",
        too_long.as_str(),
    ] {
        assert!(
            matches!(PriorityName::parse(name), Err(AppError::InvalidInput(_))),
            "{name:?}"
        );
    }
}

fn add_remote_link(issue_text: &str, url: &str, title: &str) -> Endpoint {
    Endpoint::AddRemoteLink {
        issue: issue(issue_text),
        url: WebUrl::parse(url).unwrap(),
        title: LinkTitle::parse(title).unwrap(),
    }
}

#[test]
fn adding_a_web_link_plans_a_post_on_the_issues_remotelink_with_the_object_in_the_body() {
    for (prefix, site) in sites() {
        for target in ["NW-1042", "10001"] {
            let url = "https://github.com/example/shop/pull/481";
            let plan = add_remote_link(target, url, "shop#481")
                .plan(&site)
                .unwrap();

            assert_eq!(
                plan.url.as_str(),
                format!("{prefix}issue/{target}/remotelink"),
                "{target}"
            );
            assert_eq!(plan.method, Method::POST, "{target}");
            assert_eq!(
                plan.body,
                Some(json!({ "object": { "url": url, "title": "shop#481" } })),
                "{target}"
            );
            assert!(plan.authenticated, "{target}");
            assert_eq!(plan.access, Access::Write, "{target}");
            assert_eq!(plan.bad_request, BadRequest::Plain, "{target}");
            assert!(check(&plan, &site).is_ok(), "{prefix} {target}");
        }
    }
}

#[test]
fn the_web_link_request_is_refused_once_it_is_planned_as_a_read_or_changed_in_shape() {
    for (label, site) in sites() {
        let plan = add_remote_link("NW-1", "https://example.com/spec", "Spec")
            .plan(&site)
            .unwrap();

        let mut as_read = plan.clone();
        as_read.access = Access::Read;
        assert_refused(&as_read, &site, &format!("{label} planned as a read"));

        let mut unauthenticated = plan.clone();
        unauthenticated.authenticated = false;
        assert_refused(&unauthenticated, &site, &format!("{label} unauthenticated"));

        let mut with_query = plan.clone();
        with_query
            .url
            .query_pairs_mut()
            .append_pair("globalId", "x");
        assert_refused(&with_query, &site, &format!("{label} with a query"));

        let mut with_fragment = plan.clone();
        with_fragment.url.set_fragment(Some("frag"));
        assert_refused(&with_fragment, &site, &format!("{label} with a fragment"));

        for method in [Method::PUT, Method::DELETE, Method::PATCH, Method::GET] {
            let mut other = plan.clone();
            other.method = method.clone();
            assert_refused(&other, &site, &format!("{label} as {method}"));
        }
    }
}

#[test]
fn only_a_plain_issue_reference_may_get_a_web_link() {
    let paths = [
        "rest/api/3/issue//remotelink",
        "rest/api/3/issue/%2e%2e/remotelink",
        "rest/api/3/issue/nw-1/remotelink",
        "rest/api/3/issue/-1/remotelink",
        "rest/api/3/issue/NW-1/remotelink/",
        "rest/api/3/issue/NW-1/remotelink/70001",
        "rest/api/2/issue/NW-1/remotelink",
    ];
    for (label, site) in sites() {
        for relative in paths {
            let plan = write_request(Method::POST, &url_for(&site, relative), Access::Write);
            assert_refused(&plan, &site, &format!("{label} POST {relative}"));
        }
    }
}

fn add_issue_link(issue_text: &str, other: &str) -> Endpoint {
    Endpoint::AddIssueLink {
        issue: issue(issue_text),
        other: issue(other),
    }
}

#[test]
fn linking_issues_plans_a_post_on_issuelink_with_the_relates_type_and_both_keys() {
    for (prefix, site) in sites() {
        for (from, to) in [("NW-1042", "NW-7"), ("10001", "NW-7")] {
            let plan = add_issue_link(from, to).plan(&site).unwrap();

            assert_eq!(plan.url.as_str(), format!("{prefix}issueLink"), "{from}");
            assert_eq!(plan.method, Method::POST, "{from}");
            assert_eq!(
                plan.body,
                Some(json!({
                    "type": { "name": "Relates" },
                    "outwardIssue": { "key": from },
                    "inwardIssue": { "key": to },
                })),
                "{from}"
            );
            assert!(plan.authenticated, "{from}");
            assert_eq!(plan.access, Access::Write, "{from}");
            assert!(check(&plan, &site).is_ok(), "{prefix} {from}");
        }
    }
}

#[test]
fn the_issue_link_request_is_refused_once_it_is_planned_as_a_read_or_changed_in_shape() {
    for (label, site) in sites() {
        let plan = add_issue_link("NW-1", "NW-2").plan(&site).unwrap();

        let mut as_read = plan.clone();
        as_read.access = Access::Read;
        assert_refused(&as_read, &site, &format!("{label} planned as a read"));

        let mut unauthenticated = plan.clone();
        unauthenticated.authenticated = false;
        assert_refused(&unauthenticated, &site, &format!("{label} unauthenticated"));

        let mut with_query = plan.clone();
        with_query.url.query_pairs_mut().append_pair("x", "y");
        assert_refused(&with_query, &site, &format!("{label} with a query"));

        for method in [Method::PUT, Method::DELETE, Method::PATCH, Method::GET] {
            let mut other = plan.clone();
            other.method = method.clone();
            assert_refused(&other, &site, &format!("{label} as {method}"));
        }
    }
}

#[test]
fn only_the_bare_issuelink_path_may_be_posted() {
    let paths = [
        "rest/api/3/issueLink/10001",
        "rest/api/3/issueLink/",
        "rest/api/3/issuelink",
        "rest/api/2/issueLink",
    ];
    for (label, site) in sites() {
        for relative in paths {
            let plan = write_request(Method::POST, &url_for(&site, relative), Access::Write);
            assert_refused(&plan, &site, &format!("{label} POST {relative}"));
        }
    }
}

#[test]
fn a_web_address_is_a_trimmed_http_or_https_address_with_a_host() {
    let longest = format!("https://example.com/{}", "a".repeat(2000 - 20));
    for (input, expected) in [
        ("https://example.com/spec", "https://example.com/spec"),
        ("http://example.com", "http://example.com"),
        ("  https://example.com/spec \n", "https://example.com/spec"),
        ("https://example.com/a?b=1#c", "https://example.com/a?b=1#c"),
        (longest.as_str(), longest.as_str()),
    ] {
        assert_eq!(WebUrl::parse(input).unwrap().as_str(), expected, "{input}");
    }
}

#[test]
fn an_address_that_is_not_web_oversized_or_with_control_characters_is_refused() {
    let too_long = format!("https://example.com/{}", "a".repeat(2000 - 19));
    for input in [
        "",
        "   ",
        "example.com/spec",
        "ftp://example.com/spec",
        "javascript:alert(1)",
        "file:///etc/hosts",
        "mailto:alex.morgan@example.com",
        "https://",
        "https://exa\nmple.com/",
        "https://example.com/a\u{1b}b",
        too_long.as_str(),
    ] {
        assert!(
            matches!(WebUrl::parse(input), Err(AppError::InvalidInput(_))),
            "{input:?}"
        );
    }
}

#[test]
fn a_link_title_is_trimmed_text_up_to_255_characters_without_control_characters() {
    let longest = "é".repeat(255);
    for (input, expected) in [
        ("shop#481", "shop#481"),
        ("  Release notes  ", "Release notes"),
        ("Très haut", "Très haut"),
        (longest.as_str(), longest.as_str()),
    ] {
        assert_eq!(
            LinkTitle::parse(input).unwrap().as_str(),
            expected,
            "{input}"
        );
    }
}

#[test]
fn an_empty_blank_oversized_or_control_character_link_title_is_refused() {
    let too_long = "a".repeat(256);
    for input in [
        "",
        " ",
        "\t\n ",
        "Re\nlease",
        "Re\0lease",
        "Notes\u{1b}[31m",
        too_long.as_str(),
    ] {
        assert!(
            matches!(LinkTitle::parse(input), Err(AppError::InvalidInput(_))),
            "{input:?}"
        );
    }
}

fn every_endpoint_kind() -> Vec<Endpoint> {
    let mut endpoints: Vec<Endpoint> = allowlist()
        .into_iter()
        .map(|(endpoint, ..)| endpoint)
        .collect();
    endpoints.extend([
        Endpoint::TenantInfo,
        assign("NW-1042", Some(account(ACCOUNT))),
        transition("NW-1042", "31"),
        add_comment("NW-1042"),
        add_remote_link("NW-1042", "https://example.com/spec", "Spec"),
        add_issue_link("NW-1042", "NW-7"),
        set_priority("NW-1042", "High"),
        set_title("NW-1042", "Checkout: address validation"),
    ]);
    endpoints
}

#[test]
fn an_endpoint_is_a_change_exactly_when_it_plans_a_write() {
    for (_, site) in sites() {
        for endpoint in every_endpoint_kind() {
            assert_eq!(
                endpoint.capability().is_change(),
                endpoint.plan(&site).unwrap().access == Access::Write,
                "{endpoint:?}"
            );
        }
    }
}

#[test]
fn every_capability_is_named_by_an_endpoint() {
    let named: Vec<Capability> = every_endpoint_kind()
        .iter()
        .map(Endpoint::capability)
        .collect();

    for capability in Capability::ALL {
        assert!(named.contains(&capability), "{capability:?}");
    }
}

fn url_special_text() -> impl Strategy<Value = String> {
    prop_oneof![
        any::<String>(),
        "[A-Za-z0-9_/?#%.&= \\-\u{e9}\u{202e}\u{200b}\n]{0,24}",
        "[A-Z][A-Z0-9_]{0,8}[/?#%.&=\\-][A-Z0-9_/?#%.&=\\-]{0,8}",
        "[A-Z][A-Z0-9_]{0,20}",
    ]
}

fn issue_text() -> impl Strategy<Value = String> {
    prop_oneof![
        url_special_text(),
        "[A-Z]{1,3}-[0-9]{1,6}",
        "[0-9]{1,22}",
        "[A-Z]{1,3}-[0-9/?#%.]{1,6}",
    ]
}

fn query_text() -> impl Strategy<Value = String> {
    prop_oneof![any::<String>(), "[ -~\n\t\"'&?#%=]{0,200}", "\\PC{0,50}",]
}

fn path_segments(url: &Url) -> Vec<String> {
    url.path_segments().unwrap().map(String::from).collect()
}

fn base_segments(site: &Site) -> Vec<String> {
    path_segments(&site.api_base().unwrap())
        .into_iter()
        .filter(|segment| !segment.is_empty())
        .collect()
}

proptest! {
    #[test]
    fn any_text_is_a_project_key_that_stays_in_its_segment_or_is_refused(text in url_special_text()) {
        match ProjectKey::parse(&text) {
            Err(err) => prop_assert!(matches!(err, AppError::InvalidInput(_))),
            Ok(key) => {
                for (_, site) in sites() {
                    let plan = Endpoint::ProjectVersions { project: key.clone() }.plan(&site).unwrap();
                    let mut expected = base_segments(&site);
                    expected.extend(["project".into(), text.clone(), "versions".into()]);
                    prop_assert_eq!(path_segments(&plan.url), expected);
                    prop_assert!(plan.url.query().is_none());
                    prop_assert!(plan.url.fragment().is_none());
                    prop_assert!(check(&plan, &site).is_ok());
                }
            }
        }
    }

    #[test]
    fn any_text_is_an_issue_reference_that_stays_in_its_segment_or_is_refused(text in issue_text()) {
        match IssueRef::parse(&text) {
            Err(err) => prop_assert!(matches!(err, AppError::InvalidInput(_))),
            Ok(reference) => {
                for (_, site) in sites() {
                    let plan = Endpoint::IssueComments { issue: reference.clone(), start_at: 0 }
                        .plan(&site)
                        .unwrap();
                    let mut expected = base_segments(&site);
                    expected.extend(["issue".into(), text.clone(), "comment".into()]);
                    prop_assert_eq!(path_segments(&plan.url), expected);
                    prop_assert!(plan.url.fragment().is_none());
                    prop_assert_eq!(
                        plan.url.query_pairs().map(|(key, _)| key.into_owned()).collect::<Vec<_>>(),
                        ["startAt", "maxResults", "orderBy", "expand"]
                    );
                    prop_assert!(check(&plan, &site).is_ok());
                }
            }
        }
    }

    #[test]
    fn a_query_never_changes_the_url_and_only_appears_in_the_body(text in query_text()) {
        let Ok(parsed) = Jql::parse(&text) else {
            return Ok(());
        };
        for (_, site) in sites() {
            let baseline_search = search(jql("x")).plan(&site).unwrap();
            let baseline_count = Endpoint::ApproximateCount { jql: jql("x") }.plan(&site).unwrap();
            let baseline_parse = Endpoint::JqlParse { jql: jql("x") }.plan(&site).unwrap();

            let searched = search(parsed.clone()).plan(&site).unwrap();
            prop_assert_eq!(&searched.url, &baseline_search.url);
            prop_assert_eq!(searched.body.as_ref().unwrap()["jql"].as_str(), Some(text.as_str()));
            prop_assert!(check(&searched, &site).is_ok());

            let counted = Endpoint::ApproximateCount { jql: parsed.clone() }.plan(&site).unwrap();
            prop_assert_eq!(&counted.url, &baseline_count.url);
            prop_assert_eq!(counted.body.clone(), Some(json!({ "jql": text })));
            prop_assert!(check(&counted, &site).is_ok());

            let parsed_plan = Endpoint::JqlParse { jql: parsed.clone() }.plan(&site).unwrap();
            prop_assert_eq!(&parsed_plan.url, &baseline_parse.url);
            prop_assert_eq!(parsed_plan.body.clone(), Some(json!({ "queries": [text] })));
            prop_assert!(check(&parsed_plan, &site).is_ok());
        }
    }
}

#[test]
fn queries_with_quotes_symbols_line_breaks_and_10000_characters_leave_the_url_alone() {
    let longest = "a".repeat(10_000);
    for (_, site) in sites() {
        let baseline = search(jql("x")).plan(&site).unwrap();
        for text in [
            r#"summary ~ "a\"b" AND text ~ 'c'"#,
            "a&b=c?d#e",
            "project = NW\nORDER BY created",
            "../../issue/1/transitions",
            "%2e%2e/%2F",
            longest.as_str(),
        ] {
            let plan = search(jql(text)).plan(&site).unwrap();
            assert_eq!(plan.url, baseline.url, "{text:?}");
            assert_eq!(plan.body.as_ref().unwrap()["jql"], json!(text));
        }
    }
}
