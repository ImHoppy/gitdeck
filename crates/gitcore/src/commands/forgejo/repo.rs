//! The repo's merge settings and the viewer's permission, its labels, and what `#n` points at.

use super::{encode, login, pull::PAGE_SIZE, repo_path, User};
use crate::commands::{
    gh::{issue::RefCard, label_list::RepoLabel, repo_view::RepoInfo},
    remote::GithubRepo,
};
use serde::Deserialize;

pub fn path(repo: &GithubRepo) -> String {
    format!("repos/{}/{}", encode(&repo.owner), encode(&repo.name))
}

pub fn labels_path(repo: &GithubRepo, page: u32) -> String {
    repo_path(repo, &format!("labels?limit={PAGE_SIZE}&page={page}"))
}

pub fn issue_path(repo: &GithubRepo, number: u64) -> String {
    repo_path(repo, &format!("issues/{number}"))
}

#[derive(Deserialize)]
struct Raw {
    #[serde(default)]
    default_branch: String,
    #[serde(default)]
    allow_rebase: bool,
    #[serde(default)]
    allow_squash_merge: bool,
    #[serde(default)]
    default_delete_branch_after_merge: bool,
    #[serde(default)]
    permissions: Option<Permissions>,
}

#[derive(Deserialize)]
struct Permissions {
    #[serde(default)]
    admin: bool,
    #[serde(default)]
    push: bool,
    #[serde(default)]
    pull: bool,
}

pub fn parse(out: &[u8]) -> Result<RepoInfo, serde_json::Error> {
    let r: Raw = serde_json::from_slice(out)?;
    let viewer_permission = match r.permissions {
        Some(p) if p.admin => "ADMIN",
        Some(p) if p.push => "WRITE",
        Some(p) if p.pull => "READ",
        _ => "NONE",
    };
    Ok(RepoInfo {
        default_branch: r.default_branch,
        rebase_merge_allowed: r.allow_rebase,
        squash_merge_allowed: r.allow_squash_merge,
        viewer_permission: viewer_permission.into(),
        delete_branch_on_merge: r.default_delete_branch_after_merge,
    })
}

#[derive(Deserialize)]
struct RawLabel {
    id: u64,
    name: String,
    #[serde(default)]
    color: String,
    #[serde(default)]
    description: String,
}

/// One page of labels, with the id the list filter asks by.
pub fn parse_labels(out: &[u8]) -> Result<Vec<(u64, RepoLabel)>, serde_json::Error> {
    let raw: Vec<RawLabel> = serde_json::from_slice(out)?;
    Ok(raw
        .into_iter()
        .map(|l| (l.id, RepoLabel { name: l.name, color: l.color.trim_start_matches('#').into(), description: l.description }))
        .collect())
}

#[derive(Deserialize)]
struct RawIssue {
    number: u64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    user: Option<User>,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    pull_request: Option<PullRef>,
}

#[derive(Deserialize)]
struct PullRef {
    #[serde(default)]
    merged: bool,
    #[serde(default)]
    draft: bool,
}

/// Issues and PRs share one sequence on Forgejo too; the issues endpoint answers for both.
pub fn parse_card(out: &[u8]) -> Result<RefCard, serde_json::Error> {
    let i: RawIssue = serde_json::from_slice(out)?;
    Ok(RefCard {
        number: i.number,
        title: i.title,
        state: i.state,
        author: login(i.user),
        is_pull: i.pull_request.is_some(),
        merged: i.pull_request.as_ref().is_some_and(|p| p.merged),
        draft: i.pull_request.as_ref().is_some_and(|p| p.draft),
        url: i.html_url,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_repo_labels_and_card() {
        let r = parse(include_bytes!("testdata/repo.json")).unwrap();
        assert_eq!(r.default_branch, "main");
        assert!(r.rebase_merge_allowed && r.squash_merge_allowed);
        assert_eq!(r.viewer_permission, "WRITE");
        let labels = parse_labels(include_bytes!("testdata/labels.json")).unwrap();
        assert_eq!(labels.len(), 9);
        assert!(labels.iter().all(|(id, l)| *id > 0 && !l.name.is_empty() && !l.color.starts_with('#')));
        let card = parse_card(include_bytes!("testdata/issue.json")).unwrap();
        assert_eq!((card.number, card.is_pull, card.merged, card.state.as_str()), (2403, true, false, "open"));
        assert_eq!(card.url, "https://git.example.org/Org/ava/pulls/2403");
    }
}
