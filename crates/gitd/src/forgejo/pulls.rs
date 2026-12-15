//! The pull request view's reads and writes against a Forgejo host, answering the same types as
//! the gh side so the handlers only pick a side.

use super::Forgejo;
use anyhow::{anyhow, Context};
use gitcore::commands::{
    forgejo::{checks, pull, pulls, repo, timeline, write, Request},
    gh::{
        graphql::Mutation,
        issue::RefCard,
        label_list::RepoLabel,
        pr_checks::PrCheck,
        pr_create::NewPr,
        pr_list::Page,
        pr_merge::MergeMethod,
        pr_query::Query,
        pr_state::StateChange,
        pr_view::PrDetail,
        repo_view::RepoInfo,
        timeline::Timeline,
    },
    remote::GithubRepo,
};
use std::path::Path;

fn host(repo: &GithubRepo) -> anyhow::Result<&str> {
    repo.host.as_deref().context("not a Forgejo repo")
}

fn json<T>(r: Result<T, serde_json::Error>) -> anyhow::Result<T> {
    r.map_err(|e| anyhow!("unexpected answer from Forgejo: {e}"))
}

impl Forgejo {
    async fn get(&self, repo: &GithubRepo, path: String) -> anyhow::Result<Vec<u8>> {
        self.call(host(repo)?, Request::get(path)).await
    }

    pub async fn labels(&self, repo: &GithubRepo) -> anyhow::Result<Vec<(u64, RepoLabel)>> {
        self.all_pages(host(repo)?, pull::PAGE_SIZE, |p| repo::labels_path(repo, p), repo::parse_labels).await
    }

    /// One page of the list; `cursor` is the page number the last one gave.
    pub async fn page(&self, repo: &GithubRepo, query: &Query, cursor: Option<&str>) -> anyhow::Result<Page> {
        let viewer = self.viewer(host(repo)?).await?;
        let page: u32 = cursor.and_then(|c| c.parse().ok()).unwrap_or(1);
        let mut ids = Vec::new();
        if !query.labels.is_empty() {
            let known = self.labels(repo).await?;
            for name in &query.labels {
                // a label the repo doesn't have matches no PR
                let Some((id, _)) = known.iter().find(|(_, l)| l.name.eq_ignore_ascii_case(name)) else { return Ok(Page { prs: Vec::new(), next: None }) };
                ids.push(*id);
            }
        }
        let out = self.get(repo, pulls::path(repo, query, &viewer, &ids, page)).await?;
        json(pulls::parse(&out, query, &viewer, page))
    }

    async fn pull(&self, repo: &GithubRepo, number: u64) -> anyhow::Result<pull::Pull> {
        json(pull::parse(&self.get(repo, pull::path(repo, number)).await?))
    }

    async fn commits(&self, repo: &GithubRepo, number: u64) -> anyhow::Result<Vec<gitcore::commands::gh::pr_view::PrCommit>> {
        self.all_pages(host(repo)?, pull::PAGE_SIZE, |p| pull::commits_path(repo, number, p), pull::parse_commits).await
    }

    async fn reviews(&self, repo: &GithubRepo, number: u64) -> anyhow::Result<Vec<pull::Review>> {
        self.all_pages(host(repo)?, pull::PAGE_SIZE, |p| pull::reviews_path(repo, number, p), pull::parse_reviews).await
    }

    async fn statuses(&self, repo: &GithubRepo, sha: &str) -> anyhow::Result<Vec<PrCheck>> {
        json(checks::parse(&self.get(repo, checks::path(repo, sha)).await?, host(repo)?))
    }

    pub async fn detail(&self, repo: &GithubRepo, number: u64) -> anyhow::Result<PrDetail> {
        let p = self.pull(repo, number).await?;
        let files = self.all_pages(host(repo)?, pull::PAGE_SIZE, |page| pull::files_path(repo, number, page), pull::parse_files);
        let (commits, files, reviews, statuses) = tokio::join!(self.commits(repo, number), files, self.reviews(repo, number), self.statuses(repo, &p.head.sha));
        let summary = checks::summary(&statuses.unwrap_or_default());
        Ok(pull::detail(p, repo.host.as_deref(), commits?, files?, &reviews?, summary))
    }

    pub async fn checks(&self, repo: &GithubRepo, number: u64) -> anyhow::Result<Vec<PrCheck>> {
        let p = self.pull(repo, number).await?;
        self.statuses(repo, &p.head.sha).await
    }

    pub async fn timeline(&self, repo: &GithubRepo, number: u64) -> anyhow::Result<Timeline> {
        let host = host(repo)?;
        let viewer = self.viewer(host).await?;
        let p = self.pull(repo, number).await?;
        let events = self.all_pages(host, pull::PAGE_SIZE, |page| timeline::path(repo, number, page), timeline::parse_events);
        let (events, reviews, commits, info) = tokio::join!(events, self.reviews(repo, number), self.commits(repo, number), self.repo_info(repo));
        let reviews = reviews?;
        let mut review_comments = Vec::new();
        for r in reviews.iter().filter(|r| r.comments_count > 0) {
            let out = self.get(repo, timeline::review_comments_path(repo, number, r.id)).await?;
            review_comments.extend(json(timeline::parse_review_comments(&out))?);
        }
        let can_push = info.is_ok_and(|i| matches!(i.viewer_permission.as_str(), "ADMIN" | "WRITE"));
        let viewer_can_update = can_push || p.author().eq_ignore_ascii_case(&viewer);
        let commits = commits?;
        Ok(timeline::build(timeline::Parts { pull: &p, viewer: &viewer, viewer_can_update, events: events?, reviews, review_comments, commits: &commits }))
    }

    pub async fn repo_info(&self, repo: &GithubRepo) -> anyhow::Result<RepoInfo> {
        json(repo::parse(&self.get(repo, repo::path(repo)).await?))
    }

    pub async fn card(&self, repo: &GithubRepo, number: u64) -> anyhow::Result<RefCard> {
        json(repo::parse_card(&self.get(repo, repo::issue_path(repo, number)).await?))
    }

    async fn write(&self, repo: &GithubRepo, req: Request) -> anyhow::Result<Vec<u8>> {
        self.call(host(repo)?, req).await
    }

    /// Uploads the draft's pictures the body uses to the PR and points the body at them.
    async fn with_assets(&self, repo: &GithubRepo, number: u64, dir: Option<&Path>, files: &[String], body: &str) -> anyhow::Result<String> {
        let mut body = body.to_string();
        let Some(dir) = dir else { return Ok(body) };
        for file in files {
            let name = file.trim_start_matches("./");
            let bytes = tokio::fs::read(dir.join(name)).await?;
            let out = self.upload(host(repo)?, write::asset_path(repo, number, name), name.into(), bytes).await?;
            let url = write::parse_asset(&out).context("Forgejo didn't answer the attachment's URL")?;
            body = body.replace(&format!("({file})"), &format!("({url})"));
        }
        Ok(body)
    }

    pub async fn comment(&self, repo: &GithubRepo, number: u64, body: &str, dir: Option<&Path>, files: &[String]) -> anyhow::Result<()> {
        let body = self.with_assets(repo, number, dir, files, body).await?;
        self.write(repo, write::comment(repo, number, &body)).await.map(drop)
    }

    /// A draft keeps its `WIP:` prefix through an edit of the title.
    pub async fn edit(&self, repo: &GithubRepo, number: u64, title: &str, body: &str, dir: Option<&Path>, files: &[String]) -> anyhow::Result<()> {
        let p = self.pull(repo, number).await?;
        let title = if p.draft { write::draft_title(title) } else { title.to_string() };
        let body = self.with_assets(repo, number, dir, files, body).await?;
        self.write(repo, write::edit(repo, number, &title, &body)).await.map(drop)
    }

    pub async fn state(&self, repo: &GithubRepo, number: u64, change: StateChange) -> anyhow::Result<()> {
        let p = self.pull(repo, number).await?;
        self.write(repo, write::state(repo, number, change, &p.title)).await.map(drop)
    }

    pub async fn merge(&self, repo: &GithubRepo, number: u64, method: MergeMethod, head_sha: &str, message: Option<(&str, &str)>, delete_branch: bool) -> anyhow::Result<()> {
        self.write(repo, write::merge(repo, number, method, head_sha, message, delete_branch)).await.map(drop)
    }

    /// Opens the PR, then attaches the draft's pictures: an attachment needs the PR's number.
    pub async fn create(&self, repo: &GithubRepo, pr: &NewPr, dir: Option<&Path>, files: &[String]) -> anyhow::Result<u64> {
        let out = self.write(repo, write::create(repo, pr)).await?;
        let number = write::parse_created(&out).context("Forgejo didn't answer the new PR's number")?;
        if dir.is_some() && !files.is_empty() {
            let body = self.with_assets(repo, number, dir, files, &pr.body).await?;
            let title = if pr.draft { write::draft_title(&pr.title) } else { pr.title.clone() };
            self.write(repo, write::edit(repo, number, &title, &body)).await?;
        }
        Ok(number)
    }

    pub async fn mutate(&self, repo: &GithubRepo, number: u64, m: &Mutation) -> anyhow::Result<()> {
        let req = match m {
            Mutation::Reply { thread_id, body } => {
                let (review, comment) = write::parse_thread_id(thread_id).context("unknown thread")?;
                let out = self.get(repo, timeline::review_comments_path(repo, number, review)).await?;
                let comments = json(timeline::parse_review_comments(&out))?;
                let to = comments.iter().find(|c| c.id == comment).context("the thread's first comment is gone")?;
                write::reply(repo, number, to, body)
            }
            Mutation::Edit { id, body } => write::edit_comment(repo, id, body).map_err(|e| anyhow!(e))?,
            Mutation::Delete { id } => write::delete_comment(repo, number, id).map_err(|e| anyhow!(e))?,
            Mutation::Resolve { .. } | Mutation::Unresolve { .. } => anyhow::bail!("Forgejo's API can't resolve a conversation: do it on the PR's page"),
            Mutation::Review { event, body, threads, .. } => {
                let p = self.pull(repo, number).await?;
                write::review(repo, number, *event, body, threads, &p.head.sha)
            }
        };
        self.write(repo, req).await.map(drop)
    }
}
