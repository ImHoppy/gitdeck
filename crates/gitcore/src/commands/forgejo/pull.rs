//! One pull request: `pulls/{n}` with its commits, files and reviews, read as the GitHub side's
//! `PrDetail`. Forgejo has no review decision nor merge state: both are worked out here.

use super::{headline, login, repo_path, User};
use crate::commands::{
    gh::{
        checks::CheckSummary,
        pr_list::PrSummary,
        pr_view::{Label, PrCommit, PrDetail, PrFile},
    },
    remote::GithubRepo,
};
use serde::Deserialize;

/// Forgejo's own cap on one page.
pub const PAGE_SIZE: u32 = 50;

pub fn path(repo: &GithubRepo, number: u64) -> String {
    repo_path(repo, &format!("pulls/{number}"))
}

pub fn commits_path(repo: &GithubRepo, number: u64, page: u32) -> String {
    repo_path(repo, &format!("pulls/{number}/commits?stat=false&verification=false&files=false&limit={PAGE_SIZE}&page={page}"))
}

pub fn files_path(repo: &GithubRepo, number: u64, page: u32) -> String {
    repo_path(repo, &format!("pulls/{number}/files?limit={PAGE_SIZE}&page={page}"))
}

pub fn reviews_path(repo: &GithubRepo, number: u64, page: u32) -> String {
    repo_path(repo, &format!("pulls/{number}/reviews?limit={PAGE_SIZE}&page={page}"))
}

#[derive(Debug, Clone, Deserialize)]
pub struct Pull {
    pub number: u64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    user: Option<User>,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub merged: bool,
    #[serde(default)]
    pub mergeable: bool,
    #[serde(default)]
    merged_at: Option<String>,
    #[serde(default)]
    pub merge_commit_sha: Option<String>,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    created_at: String,
    #[serde(default)]
    updated_at: String,
    pub head: Branch,
    pub base: Branch,
    #[serde(default)]
    allow_maintainer_edit: bool,
    #[serde(default)]
    labels: Option<Vec<Label>>,
    #[serde(default)]
    requested_reviewers: Option<Vec<User>>,
    #[serde(default)]
    requested_reviewers_teams: Option<Vec<Team>>,
    #[serde(default)]
    comments: u64,
    #[serde(default)]
    additions: u64,
    #[serde(default)]
    deletions: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Branch {
    #[serde(rename = "ref", default)]
    pub name: String,
    #[serde(default)]
    pub sha: String,
    #[serde(default)]
    repo_id: i64,
    #[serde(default)]
    repo: Option<BranchRepo>,
}

#[derive(Debug, Clone, Deserialize)]
struct BranchRepo {
    name: String,
    #[serde(default)]
    owner: Option<User>,
}

#[derive(Debug, Clone, Deserialize)]
struct Team {
    #[serde(default)]
    name: String,
}

impl Pull {
    pub fn author(&self) -> String {
        login(self.user.clone())
    }

    /// `OPEN`, `CLOSED` or `MERGED`, as GitHub names them.
    pub fn github_state(&self) -> String {
        if self.merged {
            "MERGED".into()
        } else if self.state == "closed" {
            "CLOSED".into()
        } else {
            "OPEN".into()
        }
    }

    pub fn review_requests(&self) -> Vec<String> {
        let users = self.requested_reviewers.iter().flatten().map(|u| login(Some(u.clone())));
        users.chain(self.requested_reviewers_teams.iter().flatten().map(|t| t.name.clone())).collect()
    }

    pub fn labels(&self) -> Vec<Label> {
        self.labels.clone().unwrap_or_default()
    }

    fn cross_repository(&self) -> bool {
        self.head.repo_id != self.base.repo_id
    }

    /// The fork the head branch lives in, on the same host.
    fn head_repo(&self, host: Option<&str>) -> Option<GithubRepo> {
        let r = self.head.repo.as_ref()?;
        Some(GithubRepo { owner: login(r.owner.clone()), name: r.name.clone(), host: host.map(String::from) })
    }

    pub fn summary(&self) -> PrSummary {
        PrSummary {
            number: self.number,
            title: self.title.clone(),
            author: self.author(),
            head_ref_name: self.head.name.clone(),
            base_ref_name: self.base.name.clone(),
            head_ref_oid: self.head.sha.clone(),
            is_draft: self.draft,
            state: self.github_state(),
            review_decision: None,
            checks: CheckSummary::default(),
            created_at: self.created_at.clone(),
            updated_at: self.updated_at.clone(),
            is_cross_repository: self.cross_repository(),
            head_owner: self.head.repo.as_ref().map(|r| login(r.owner.clone())),
            url: self.html_url.clone(),
            review_requests: self.review_requests(),
            labels: self.labels(),
            comments: self.comments,
        }
    }
}

pub fn parse(out: &[u8]) -> Result<Pull, serde_json::Error> {
    serde_json::from_slice(out)
}

#[derive(Deserialize)]
struct RawCommit {
    sha: String,
    commit: CommitData,
    #[serde(default)]
    author: Option<User>,
}

#[derive(Deserialize)]
struct CommitData {
    #[serde(default)]
    message: String,
    author: Option<GitAuthor>,
}

#[derive(Deserialize)]
struct GitAuthor {
    #[serde(default)]
    name: String,
    #[serde(default)]
    date: String,
}

/// A page of `pulls/{n}/commits`; the author is the Forgejo account when the email matches one.
pub fn parse_commits(out: &[u8]) -> Result<Vec<PrCommit>, serde_json::Error> {
    let raw: Vec<RawCommit> = serde_json::from_slice(out)?;
    Ok(raw
        .into_iter()
        .map(|c| {
            let git = c.commit.author;
            let account = c.author.map(|u| u.login).filter(|l| !l.is_empty());
            PrCommit {
                oid: c.sha,
                headline: headline(&c.commit.message),
                authored_date: git.as_ref().map(|a| a.date.clone()).unwrap_or_default(),
                author: account.or(git.map(|a| a.name)).unwrap_or_default(),
            }
        })
        .collect())
}

#[derive(Deserialize)]
struct RawFile {
    filename: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    additions: u64,
    #[serde(default)]
    deletions: u64,
}

pub fn parse_files(out: &[u8]) -> Result<Vec<PrFile>, serde_json::Error> {
    let raw: Vec<RawFile> = serde_json::from_slice(out)?;
    Ok(raw
        .into_iter()
        .map(|f| PrFile {
            path: f.filename,
            additions: f.additions,
            deletions: f.deletions,
            change_type: match f.status.as_str() {
                "added" => "ADDED",
                "deleted" | "removed" => "DELETED",
                "renamed" => "RENAMED",
                "copied" => "COPIED",
                _ => "MODIFIED",
            }
            .into(),
        })
        .collect())
}

#[derive(Debug, Clone, Deserialize)]
pub struct Review {
    pub id: u64,
    #[serde(default)]
    user: Option<User>,
    #[serde(default)]
    pub body: String,
    /// `APPROVED`, `REQUEST_CHANGES`, `COMMENT`, `PENDING` or `REQUEST_REVIEW`.
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub dismissed: bool,
    #[serde(default)]
    pub comments_count: u64,
    #[serde(default)]
    pub submitted_at: String,
    #[serde(default)]
    pub updated_at: String,
}

impl Review {
    pub fn author(&self) -> String {
        login(self.user.clone())
    }
}

pub fn parse_reviews(out: &[u8]) -> Result<Vec<Review>, serde_json::Error> {
    serde_json::from_slice(out)
}

/// GitHub's review decision: each reviewer's latest verdict counts, changes requested first.
pub fn review_decision(reviews: &[Review], requested: bool) -> Option<String> {
    let mut latest: Vec<(String, &str)> = Vec::new();
    for r in reviews.iter().filter(|r| !r.dismissed && matches!(r.state.as_str(), "APPROVED" | "REQUEST_CHANGES")) {
        let who = r.author();
        latest.retain(|(w, _)| *w != who);
        latest.push((who, r.state.as_str()));
    }
    if latest.iter().any(|(_, s)| *s == "REQUEST_CHANGES") {
        Some("CHANGES_REQUESTED".into())
    } else if latest.iter().any(|(_, s)| *s == "APPROVED") {
        Some("APPROVED".into())
    } else if requested {
        Some("REVIEW_REQUIRED".into())
    } else {
        None
    }
}

pub fn detail(pull: Pull, host: Option<&str>, commits: Vec<PrCommit>, files: Vec<PrFile>, reviews: &[Review], checks: CheckSummary) -> PrDetail {
    let state = pull.github_state();
    let mergeable = match state.as_str() {
        "OPEN" if pull.mergeable => "MERGEABLE",
        "OPEN" => "CONFLICTING",
        _ => "UNKNOWN",
    };
    let merge_state_status = if pull.draft {
        "DRAFT"
    } else if mergeable == "CONFLICTING" {
        "DIRTY"
    } else if checks.failed > 0 || checks.pending > 0 {
        "UNSTABLE"
    } else {
        "CLEAN"
    };
    let review_requests = pull.review_requests();
    PrDetail {
        id: pull.number.to_string(),
        number: pull.number,
        title: pull.title.clone(),
        body: pull.body.clone(),
        author: pull.author(),
        state,
        is_draft: pull.draft,
        url: pull.html_url.clone(),
        created_at: pull.created_at.clone(),
        updated_at: pull.updated_at.clone(),
        head_ref_name: pull.head.name.clone(),
        base_ref_name: pull.base.name.clone(),
        head_ref_oid: pull.head.sha.clone(),
        base_ref_oid: pull.base.sha.clone(),
        head_repo: pull.head_repo(host),
        is_cross_repository: pull.cross_repository(),
        maintainer_can_modify: pull.allow_maintainer_edit,
        mergeable: mergeable.into(),
        merge_state_status: merge_state_status.into(),
        review_decision: review_decision(reviews, !review_requests.is_empty()),
        checks,
        commits,
        files,
        additions: pull.additions,
        deletions: pull.deletions,
        labels: pull.labels(),
        review_requests,
        merged_at: pull.merged_at.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn review(id: u64, who: &str, state: &str) -> Review {
        Review {
            id,
            user: Some(User { login: who.into() }),
            body: String::new(),
            state: state.into(),
            dismissed: false,
            comments_count: 0,
            submitted_at: String::new(),
            updated_at: String::new(),
        }
    }

    #[test]
    fn real_pull_with_commits_and_files() {
        let pull = parse(include_bytes!("testdata/pull.json")).unwrap();
        let commits = parse_commits(include_bytes!("testdata/commits.json")).unwrap();
        let files = parse_files(include_bytes!("testdata/files.json")).unwrap();
        assert_eq!(commits[0].headline, "transcription: record from the configured input device");
        assert_eq!(commits[0].author, "Alice");
        assert_eq!(files[0].change_type, "MODIFIED");
        let d = detail(pull, Some("git.example.org"), commits, files, &[], CheckSummary::default());
        assert_eq!((d.number, d.state.as_str(), d.mergeable.as_str(), d.merge_state_status.as_str()), (514, "OPEN", "MERGEABLE", "CLEAN"));
        assert_eq!(d.head_ref_name, "fix/transcription-gta-mic-5081");
        assert_eq!(d.head_repo.unwrap().slug(), "git.example.org/Org/ui");
        assert!(!d.is_cross_repository);
        assert_eq!(d.labels.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["bug", "ui"]);
        assert_eq!(d.url, "https://git.example.org/Org/ui/pulls/514");
        assert_eq!(d.review_decision, None);
    }

    #[test]
    fn a_merged_pull() {
        let pull = parse(include_bytes!("testdata/pull_merged.json")).unwrap();
        assert_eq!(pull.github_state(), "MERGED");
        assert_eq!(pull.merge_commit_sha.as_deref(), Some("dac4bdb43a033010dfc29528e68bb48206f80c39"));
        assert_eq!(detail(pull, None, vec![], vec![], &[], CheckSummary::default()).mergeable, "UNKNOWN");
    }

    #[test]
    fn latest_verdict_per_reviewer() {
        let r = [review(1, "a", "REQUEST_CHANGES"), review(2, "b", "COMMENT"), review(3, "a", "APPROVED")];
        assert_eq!(review_decision(&r, false).as_deref(), Some("APPROVED"));
        let r = [review(1, "a", "APPROVED"), review(2, "b", "REQUEST_CHANGES")];
        assert_eq!(review_decision(&r, false).as_deref(), Some("CHANGES_REQUESTED"));
        assert_eq!(review_decision(&[review(1, "a", "COMMENT")], true).as_deref(), Some("REVIEW_REQUIRED"));
        assert_eq!(review_decision(&[], false), None);
    }
}
