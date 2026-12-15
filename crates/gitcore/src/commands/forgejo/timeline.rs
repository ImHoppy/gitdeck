//! The Conversation tab from the issue timeline, the reviews and their inline comments. Ids
//! carry GitHub's prefixes (`IC_`, `PRR_`, `PRRC_`) so the page treats both hosts alike; review
//! ids ride along in comment and thread ids because Forgejo's endpoints for them need it.

use super::{login, pull::{Pull, Review}, repo_path, User};
use crate::commands::{
    gh::{
        pr_view::PrCommit,
        timeline::{Comment, Event, Review as TimelineReview, ReviewThread, Timeline, TimelineItem},
    },
    remote::GithubRepo,
};
use serde::Deserialize;
use std::collections::HashMap;

pub fn path(repo: &GithubRepo, number: u64, page: u32) -> String {
    repo_path(repo, &format!("issues/{number}/timeline?limit={}&page={page}", super::pull::PAGE_SIZE))
}

pub fn review_comments_path(repo: &GithubRepo, number: u64, review: u64) -> String {
    repo_path(repo, &format!("pulls/{number}/reviews/{review}/comments"))
}

#[derive(Debug, Clone, Deserialize)]
pub struct TimelineEvent {
    id: u64,
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    user: Option<User>,
    #[serde(default)]
    created_at: String,
    #[serde(default)]
    updated_at: String,
}

pub fn parse_events(out: &[u8]) -> Result<Vec<TimelineEvent>, serde_json::Error> {
    serde_json::from_slice(out)
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReviewComment {
    pub id: u64,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    user: Option<User>,
    #[serde(default)]
    pub path: String,
    /// The line on the new side; 0 when the comment is on the old side.
    #[serde(default)]
    pub position: u32,
    /// The line on the old side; 0 when the comment is on the new side.
    #[serde(default)]
    pub original_position: u32,
    #[serde(default)]
    diff_hunk: String,
    #[serde(default)]
    pub pull_request_review_id: u64,
    #[serde(default)]
    resolver: Option<User>,
    #[serde(default)]
    created_at: String,
    #[serde(default)]
    updated_at: String,
}

impl ReviewComment {
    pub fn side(&self) -> &'static str {
        if self.position > 0 { "RIGHT" } else { "LEFT" }
    }

    pub fn line(&self) -> u32 {
        if self.position > 0 { self.position } else { self.original_position }
    }
}

pub fn parse_review_comments(out: &[u8]) -> Result<Vec<ReviewComment>, serde_json::Error> {
    serde_json::from_slice(out)
}

#[derive(Deserialize)]
struct Push {
    #[serde(default)]
    is_force_push: bool,
    #[serde(default)]
    commit_ids: Vec<String>,
}

fn comment(id: String, user: Option<User>, body: String, created_at: String, updated_at: String, viewer: &str, can_edit: bool) -> Comment {
    let author = login(user);
    let own = author.eq_ignore_ascii_case(viewer);
    Comment { id, author, body, created_at, updated_at, can_edit: own && can_edit, can_delete: own, reactions: Vec::new() }
}

fn review_state(r: &Review) -> Option<&'static str> {
    if r.dismissed {
        return Some("DISMISSED");
    }
    Some(match r.state.as_str() {
        "APPROVED" => "APPROVED",
        "REQUEST_CHANGES" => "CHANGES_REQUESTED",
        "COMMENT" => "COMMENTED",
        _ => return None,
    })
}

fn at(item: &TimelineItem) -> &str {
    match item {
        TimelineItem::Comment(c) => &c.created_at,
        TimelineItem::Review(r) => &r.comment.created_at,
        TimelineItem::Commit { at, .. } | TimelineItem::ForcePushed { at, .. } => at,
        TimelineItem::Event(e) => &e.at,
    }
}

pub struct Parts<'a> {
    pub pull: &'a Pull,
    pub viewer: &'a str,
    pub viewer_can_update: bool,
    pub events: Vec<TimelineEvent>,
    pub reviews: Vec<Review>,
    pub review_comments: Vec<ReviewComment>,
    pub commits: &'a [PrCommit],
}

pub fn build(p: Parts) -> Timeline {
    let viewer = p.viewer;
    let commits: HashMap<&str, &PrCommit> = p.commits.iter().map(|c| (c.oid.as_str(), c)).collect();
    let mut items: Vec<TimelineItem> = Vec::new();
    for e in p.events {
        let actor = login(e.user.clone());
        let event = |name: &'static str, commit: Option<String>| TimelineItem::Event(Event { event: name, actor: actor.clone(), at: e.created_at.clone(), commit });
        match e.kind.as_str() {
            "comment" => items.push(TimelineItem::Comment(comment(format!("IC_{}", e.id), e.user, e.body, e.created_at, e.updated_at, viewer, true))),
            "pull_push" => {
                let Ok(push) = serde_json::from_str::<Push>(&e.body) else { continue };
                if push.is_force_push {
                    let mut ids = push.commit_ids.into_iter();
                    items.push(TimelineItem::ForcePushed { actor, at: e.created_at, before: ids.next(), after: ids.next() });
                } else {
                    // commits pushed away since are not in the PR any more: GitHub doesn't list them either
                    items.extend(push.commit_ids.iter().filter_map(|id| commits.get(id.as_str())).map(|c| TimelineItem::Commit {
                        oid: c.oid.clone(),
                        headline: c.headline.clone(),
                        author: c.author.clone(),
                        at: e.created_at.clone(),
                    }));
                }
            }
            "merge_pull" => items.push(event("merged", p.pull.merge_commit_sha.clone())),
            "close" => items.push(event("closed", None)),
            "reopen" => items.push(event("reopened", None)),
            _ => {}
        }
    }
    for r in &p.reviews {
        let Some(state) = review_state(r) else { continue };
        let at = if r.submitted_at.is_empty() { r.updated_at.clone() } else { r.submitted_at.clone() };
        let mut c = comment(format!("PRR_{}", r.id), None, r.body.clone(), at, r.updated_at.clone(), viewer, false);
        c.author = r.author();
        items.push(TimelineItem::Review(TimelineReview { comment: c, state: state.into() }));
    }
    items.sort_by(|a, b| at(a).cmp(at(b)));
    Timeline {
        viewer: viewer.into(),
        pr_id: p.pull.number.to_string(),
        viewer_can_update: p.viewer_can_update,
        items,
        threads: threads(p.review_comments, viewer),
        images: HashMap::new(),
    }
}

/// Forgejo shows the comments on one line of one side of a file as one conversation, resolved
/// through its first comment.
fn threads(mut comments: Vec<ReviewComment>, viewer: &str) -> Vec<ReviewThread> {
    comments.sort_by(|a, b| a.created_at.cmp(&b.created_at));
    let mut threads: Vec<ReviewThread> = Vec::new();
    let mut index: HashMap<(String, &'static str, u32), usize> = HashMap::new();
    for c in comments {
        let key = (c.path.clone(), c.side(), c.line());
        let i = *index.entry(key).or_insert_with(|| {
            threads.push(ReviewThread {
                id: format!("T_{}_{}", c.pull_request_review_id, c.id),
                resolved: c.resolver.is_some(),
                outdated: false,
                path: c.path.clone(),
                line: Some(c.line()),
                original_line: Some(c.line()),
                start_line: None,
                side: c.side().into(),
                can_resolve: false,
                can_unresolve: false,
                can_reply: true,
                review_id: Some(format!("PRR_{}", c.pull_request_review_id)),
                diff_hunk: c.diff_hunk.clone(),
                comments: Vec::new(),
            });
            threads.len() - 1
        });
        let id = format!("PRRC_{}_{}", c.pull_request_review_id, c.id);
        threads[i].comments.push(comment(id, c.user, c.body, c.created_at, c.updated_at, viewer, false));
    }
    threads
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_real(viewer: &str) -> Timeline {
        let pull = super::super::pull::parse(include_bytes!("testdata/pull_merged.json")).unwrap();
        let events = parse_events(include_bytes!("testdata/timeline.json")).unwrap();
        let commits = [PrCommit { oid: "dac4bdb43a033010dfc29528e68bb48206f80c39".into(), headline: "fix tooltips".into(), authored_date: String::new(), author: "Alice".into() }];
        build(Parts { pull: &pull, viewer, viewer_can_update: true, events, reviews: Vec::new(), review_comments: Vec::new(), commits: &commits })
    }

    #[test]
    fn real_timeline() {
        let t = build_real("carol");
        let kinds: Vec<&str> = t
            .items
            .iter()
            .map(|i| match i {
                TimelineItem::Comment(_) => "comment",
                TimelineItem::Review(_) => "review",
                TimelineItem::Commit { .. } => "commit",
                TimelineItem::ForcePushed { .. } => "force",
                TimelineItem::Event(e) => e.event,
            })
            .collect();
        assert_eq!(kinds, ["comment", "comment", "force", "comment", "comment", "commit", "comment", "comment", "merged"]);
        let TimelineItem::Comment(c) = &t.items[0] else { panic!() };
        assert!(c.id.starts_with("IC_") && c.can_edit && c.can_delete);
        let TimelineItem::Comment(other) = &t.items[6] else { panic!() };
        assert!(!other.can_edit && !other.can_delete);
        let TimelineItem::Event(merged) = t.items.last().unwrap() else { panic!() };
        assert_eq!(merged.commit.as_deref(), Some("dac4bdb43a033010dfc29528e68bb48206f80c39"));
    }

    #[test]
    fn inline_comments_group_by_line_and_side() {
        let out = br#"[
            {"id":11,"body":"why?","user":{"login":"bob"},"path":"a.rs","position":12,"original_position":0,"diff_hunk":"@@ -1 +1 @@","pull_request_review_id":5,"resolver":null,"created_at":"2026-01-01T10:00:00Z"},
            {"id":12,"body":"old side","user":{"login":"bob"},"path":"a.rs","position":0,"original_position":12,"pull_request_review_id":5,"created_at":"2026-01-01T10:01:00Z"},
            {"id":20,"body":"because","user":{"login":"alice"},"path":"a.rs","position":12,"original_position":0,"pull_request_review_id":6,"created_at":"2026-01-01T11:00:00Z"}]"#;
        let t = threads(parse_review_comments(out).unwrap(), "alice");
        assert_eq!(t.len(), 2);
        assert_eq!((t[0].id.as_str(), t[0].side.as_str(), t[0].line, t[0].comments.len()), ("T_5_11", "RIGHT", Some(12), 2));
        assert_eq!(t[0].comments[1].id, "PRRC_6_20");
        assert!(t[0].comments[1].can_delete && !t[0].comments[1].can_edit && !t[0].comments[0].can_delete);
        assert_eq!((t[1].side.as_str(), t[1].review_id.as_deref()), ("LEFT", Some("PRR_5")));
    }
}
