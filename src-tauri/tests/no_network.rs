use burrow_core::no_network::{declared_network_dependencies, resolved_network_crates};
use std::path::PathBuf;

/// The crates the Jira gateway needs: `reqwest`, and the `hyper` and `rustls` it resolves to (ADR 0020, ADR 0025).
const ALLOWED_DECLARED: [&str; 1] = ["reqwest"];
const ALLOWED_RESOLVED: [&str; 3] = ["reqwest", "hyper", "rustls"];

fn manifest_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")
}

#[test]
fn only_the_jira_gateway_crate_is_declared_as_a_network_dependency() {
    let text = std::fs::read_to_string(manifest_path()).unwrap();
    assert_eq!(
        declared_network_dependencies(&text),
        ALLOWED_DECLARED,
        "a new network crate needs a decision (an ADR) before it is declared"
    );
}

#[test]
fn only_the_jira_gateway_crates_resolve_into_the_dependency_tree() {
    assert_eq!(
        resolved_network_crates(&manifest_path()).unwrap(),
        ALLOWED_RESOLVED,
        "a new network crate needs a decision (an ADR) before it resolves into the tree"
    );
}
