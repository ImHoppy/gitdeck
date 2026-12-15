//! Forgejo's REST API (`/api/v1`) for pull requests on a Forgejo host: one module per resource,
//! its request and the parser of its JSON into the types the GitHub side answers, so the page
//! shows both alike. gitcore does no HTTP: gitd sends each request with the host's `fj` login.

pub mod auth;
pub mod checks;
pub mod pull;
pub mod pulls;
pub mod repo;
pub mod timeline;
pub mod write;

use crate::commands::remote::GithubRepo;
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Patch,
    Delete,
}

/// One API call, sent to `https://<host>/api/v1/<path>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: Method,
    pub path: String,
    pub body: Option<Vec<u8>>,
}

impl Request {
    pub fn get(path: String) -> Self {
        Self { method: Method::Get, path, body: None }
    }

    fn json(method: Method, path: String, body: serde_json::Value) -> Self {
        Self { method, path, body: Some(serde_json::to_vec(&body).unwrap_or_default()) }
    }
}

pub fn repo_path(repo: &GithubRepo, rest: &str) -> String {
    format!("repos/{}/{}/{rest}", encode(&repo.owner), encode(&repo.name))
}

/// Percent-encodes everything but unreserved characters, for a path segment or a query value.
pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct User {
    #[serde(default)]
    login: String,
}

/// A deleted account is null or empty; shown as `ghost`, as GitHub does.
pub(crate) fn login(user: Option<User>) -> String {
    user.map(|u| u.login).filter(|l| !l.is_empty()).unwrap_or_else(|| "ghost".into())
}

/// The first line of a commit message.
pub(crate) fn headline(message: &str) -> String {
    message.lines().next().unwrap_or("").trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_encoded() {
        let repo = GithubRepo { owner: "Org".into(), name: "my.repo".into(), host: Some("h.org".into()) };
        assert_eq!(repo_path(&repo, "pulls/3"), "repos/Org/my.repo/pulls/3");
        assert_eq!(encode("feat/x y"), "feat%2Fx%20y");
        assert_eq!(login(Some(User { login: String::new() })), "ghost");
        assert_eq!(headline("subject\n\nbody"), "subject");
    }
}
