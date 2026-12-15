//! Writes on a Forgejo PR. Forgejo marks a draft by a `WIP:` title prefix, can't edit a review
//! nor an inline comment, and has no resolving through its API: those answer an error.

use super::{encode, repo_path, timeline::ReviewComment, Method, Request};
use crate::commands::{
    gh::{
        graphql::{DraftThread, ReviewEvent},
        pr_create::NewPr,
        pr_merge::MergeMethod,
        pr_state::StateChange,
    },
    remote::GithubRepo,
};
use serde::Deserialize;
use serde_json::json;

/// The title prefixes Forgejo reads as "work in progress" by default.
const WIP_PREFIXES: [&str; 2] = ["WIP:", "[WIP]"];

pub fn draft_title(title: &str) -> String {
    format!("WIP: {}", ready_title(title))
}

pub fn ready_title(title: &str) -> String {
    let t = title.trim_start();
    for p in WIP_PREFIXES {
        if t.len() >= p.len() && t[..p.len()].eq_ignore_ascii_case(p) {
            return t[p.len()..].trim_start().to_string();
        }
    }
    t.to_string()
}

pub fn comment(repo: &GithubRepo, number: u64, body: &str) -> Request {
    Request::json(Method::Post, repo_path(repo, &format!("issues/{number}/comments")), json!({ "body": body }))
}

/// The title keeps the PR's draft prefix, which the edit dialog doesn't show.
pub fn edit(repo: &GithubRepo, number: u64, title: &str, body: &str) -> Request {
    Request::json(Method::Patch, repo_path(repo, &format!("pulls/{number}")), json!({ "title": title, "body": body }))
}

/// `title` is the PR's current one, for the draft changes.
pub fn state(repo: &GithubRepo, number: u64, change: StateChange, title: &str) -> Request {
    let pull = repo_path(repo, &format!("pulls/{number}"));
    match change {
        StateChange::Close => Request::json(Method::Patch, pull, json!({ "state": "closed" })),
        StateChange::Reopen => Request::json(Method::Patch, pull, json!({ "state": "open" })),
        StateChange::Ready => Request::json(Method::Patch, pull, json!({ "title": ready_title(title) })),
        StateChange::Draft => Request::json(Method::Patch, pull, json!({ "title": draft_title(title) })),
        StateChange::UpdateBranch => Request { method: Method::Post, path: format!("{pull}/update?style=rebase"), body: None },
    }
}

/// Refused when the head moved since `head_sha`. Forgejo deletes a same-repo branch itself.
pub fn merge(repo: &GithubRepo, number: u64, method: MergeMethod, head_sha: &str, message: Option<(&str, &str)>, delete_branch: bool) -> Request {
    let mut body = json!({
        "Do": match method { MergeMethod::Rebase => "rebase", MergeMethod::Squash => "squash" },
        "head_commit_id": head_sha,
        "delete_branch_after_merge": delete_branch,
    });
    if let Some((subject, text)) = message {
        body["MergeTitleField"] = json!(subject);
        body["MergeMessageField"] = json!(text);
    }
    Request::json(Method::Post, repo_path(repo, &format!("pulls/{number}/merge")), body)
}

pub fn create(repo: &GithubRepo, pr: &NewPr) -> Request {
    let title = if pr.draft { draft_title(&pr.title) } else { pr.title.clone() };
    Request::json(Method::Post, repo_path(repo, "pulls"), json!({ "title": title, "body": pr.body, "base": pr.base, "head": pr.head }))
}

#[derive(Deserialize)]
struct Created {
    number: u64,
}

pub fn parse_created(out: &[u8]) -> Option<u64> {
    serde_json::from_slice::<Created>(out).ok().map(|c| c.number)
}

/// A comment id as the timeline built it: `IC_<id>` or `PRRC_<review>_<id>`.
#[derive(Debug, PartialEq, Eq)]
pub enum CommentId {
    Issue(u64),
    Inline { review: u64, id: u64 },
    Review(u64),
}

pub fn parse_id(id: &str) -> Option<CommentId> {
    let pair = |s: &str| s.split_once('_').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)));
    if let Some(rest) = id.strip_prefix("PRRC_") {
        pair(rest).map(|(review, id)| CommentId::Inline { review, id })
    } else if let Some(rest) = id.strip_prefix("PRR_") {
        rest.parse().ok().map(CommentId::Review)
    } else if let Some(rest) = id.strip_prefix("IC_") {
        rest.parse().ok().map(CommentId::Issue)
    } else {
        None
    }
}

/// `T_<review>_<first comment>`: the review and comment a reply goes next to.
pub fn parse_thread_id(id: &str) -> Option<(u64, u64)> {
    let (review, comment) = id.strip_prefix("T_")?.split_once('_')?;
    Some((review.parse().ok()?, comment.parse().ok()?))
}

pub fn edit_comment(repo: &GithubRepo, id: &str, body: &str) -> Result<Request, String> {
    match parse_id(id) {
        Some(CommentId::Issue(id)) => Ok(Request::json(Method::Patch, repo_path(repo, &format!("issues/comments/{id}")), json!({ "body": body }))),
        Some(_) => Err("Forgejo can't edit a review or an inline comment".into()),
        None => Err(format!("unknown comment {id}")),
    }
}

pub fn delete_comment(repo: &GithubRepo, number: u64, id: &str) -> Result<Request, String> {
    let path = match parse_id(id) {
        Some(CommentId::Issue(id)) => repo_path(repo, &format!("issues/comments/{id}")),
        Some(CommentId::Inline { review, id }) => repo_path(repo, &format!("pulls/{number}/reviews/{review}/comments/{id}")),
        Some(CommentId::Review(_)) => return Err("Forgejo can't delete a submitted review".into()),
        None => return Err(format!("unknown comment {id}")),
    };
    Ok(Request { method: Method::Delete, path, body: None })
}

fn inline(path: &str, side: &str, line: u32, body: &str) -> serde_json::Value {
    let (new, old) = if side == "LEFT" { (0, line) } else { (line, 0) };
    json!({ "path": path, "body": body, "new_position": new, "old_position": old })
}

/// A reply is a one-comment review on the thread's line, which Forgejo shows in that conversation.
pub fn reply(repo: &GithubRepo, number: u64, to: &ReviewComment, body: &str) -> Request {
    let comments = [inline(&to.path, to.side(), to.line(), body)];
    Request::json(Method::Post, repo_path(repo, &format!("pulls/{number}/reviews")), json!({ "event": "COMMENT", "body": "", "comments": comments }))
}

/// Forgejo comments on one line: a range keeps its last line.
pub fn review(repo: &GithubRepo, number: u64, event: ReviewEvent, body: &str, threads: &[DraftThread], commit: &str) -> Request {
    let event = match event {
        ReviewEvent::Comment => "COMMENT",
        ReviewEvent::Approve => "APPROVED",
        ReviewEvent::RequestChanges => "REQUEST_CHANGES",
    };
    let comments: Vec<_> = threads.iter().map(|t| inline(&t.path, &t.side, t.line, &t.body)).collect();
    let body = json!({ "event": event, "body": body, "comments": comments, "commit_id": commit });
    Request::json(Method::Post, repo_path(repo, &format!("pulls/{number}/reviews")), body)
}

/// An attachment on the PR, for a picture the body references; answers its download URL.
pub fn asset_path(repo: &GithubRepo, number: u64, name: &str) -> String {
    repo_path(repo, &format!("issues/{number}/assets?name={}", encode(name)))
}

#[derive(Deserialize)]
struct Asset {
    browser_download_url: String,
}

pub fn parse_asset(out: &[u8]) -> Option<String> {
    serde_json::from_slice::<Asset>(out).ok().map(|a| a.browser_download_url)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> GithubRepo {
        GithubRepo { owner: "o".into(), name: "r".into(), host: Some("h.org".into()) }
    }

    fn body(r: &Request) -> serde_json::Value {
        serde_json::from_slice(r.body.as_deref().unwrap()).unwrap()
    }

    #[test]
    fn drafts_are_a_title_prefix() {
        assert_eq!(draft_title("Fix"), "WIP: Fix");
        assert_eq!(draft_title("wip: Fix"), "WIP: Fix");
        assert_eq!(ready_title("[WIP] Fix"), "Fix");
        assert_eq!(ready_title("Fix WIP: later"), "Fix WIP: later");
        let r = state(&repo(), 3, StateChange::Draft, "Fix");
        assert_eq!((r.method, r.path.as_str()), (Method::Patch, "repos/o/r/pulls/3"));
        assert_eq!(body(&r)["title"], "WIP: Fix");
        assert_eq!(state(&repo(), 3, StateChange::UpdateBranch, "").path, "repos/o/r/pulls/3/update?style=rebase");
    }

    #[test]
    fn merge_pinned_to_the_head() {
        let r = merge(&repo(), 7, MergeMethod::Squash, "abc", Some(("Fix (#7)", "body")), true);
        assert_eq!(r.path, "repos/o/r/pulls/7/merge");
        let b = body(&r);
        assert_eq!((b["Do"].as_str(), b["head_commit_id"].as_str(), b["MergeTitleField"].as_str()), (Some("squash"), Some("abc"), Some("Fix (#7)")));
        assert_eq!(b["delete_branch_after_merge"], true);
        assert!(body(&merge(&repo(), 7, MergeMethod::Rebase, "abc", None, false)).get("MergeTitleField").is_none());
    }

    #[test]
    fn comment_ids() {
        assert_eq!(parse_id("IC_12"), Some(CommentId::Issue(12)));
        assert_eq!(parse_id("PRRC_5_11"), Some(CommentId::Inline { review: 5, id: 11 }));
        assert_eq!(parse_id("PRR_5"), Some(CommentId::Review(5)));
        assert_eq!(parse_id("X_1"), None);
        assert_eq!(parse_thread_id("T_5_11"), Some((5, 11)));
        assert_eq!(edit_comment(&repo(), "IC_12", "b").unwrap().path, "repos/o/r/issues/comments/12");
        assert!(edit_comment(&repo(), "PRRC_5_11", "b").is_err());
        assert_eq!(delete_comment(&repo(), 3, "PRRC_5_11").unwrap().path, "repos/o/r/pulls/3/reviews/5/comments/11");
    }

    #[test]
    fn reviews_and_replies() {
        let threads = [DraftThread { path: "a.rs".into(), line: 4, side: "LEFT".into(), start_line: Some(2), body: "x".into() }];
        let b = body(&review(&repo(), 3, ReviewEvent::RequestChanges, "please", &threads, "abc"));
        assert_eq!(b["event"], "REQUEST_CHANGES");
        assert_eq!((b["comments"][0]["old_position"].as_u64(), b["comments"][0]["new_position"].as_u64()), (Some(4), Some(0)));
        let to = &crate::commands::forgejo::timeline::parse_review_comments(br#"[{"id":1,"path":"b.rs","position":9,"pull_request_review_id":2}]"#).unwrap()[0];
        let b = body(&reply(&repo(), 3, to, "ok"));
        assert_eq!((b["event"].as_str(), b["comments"][0]["new_position"].as_u64()), (Some("COMMENT"), Some(9)));
        assert_eq!(parse_created(br#"{"id":9,"number":42}"#), Some(42));
        assert_eq!(asset_path(&repo(), 3, "a b.png"), "repos/o/r/issues/3/assets?name=a%20b.png");
        assert_eq!(parse_asset(br#"{"browser_download_url":"https://h.org/attachments/u1"}"#).as_deref(), Some("https://h.org/attachments/u1"));
    }
}
