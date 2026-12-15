//! CI on a Forgejo host: the head commit's statuses (Forgejo Actions and outside CI alike), the
//! latest one per context.

use super::repo_path;
use crate::commands::{
    gh::{checks::CheckSummary, pr_checks::PrCheck},
    remote::GithubRepo,
};
use serde::Deserialize;

pub fn path(repo: &GithubRepo, sha: &str) -> String {
    repo_path(repo, &format!("commits/{sha}/status"))
}

#[derive(Deserialize)]
struct Combined {
    #[serde(default)]
    statuses: Option<Vec<Status>>,
}

#[derive(Deserialize)]
struct Status {
    #[serde(default)]
    context: String,
    /// `pending`, `success`, `error`, `failure` or `warning`.
    #[serde(default)]
    status: String,
    #[serde(default)]
    target_url: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    created_at: Option<String>,
    #[serde(default)]
    updated_at: Option<String>,
}

/// Actions link to a path on the host: made absolute so the page can open it.
pub fn parse(out: &[u8], host: &str) -> Result<Vec<PrCheck>, serde_json::Error> {
    let combined: Combined = serde_json::from_slice(out)?;
    Ok(combined
        .statuses
        .unwrap_or_default()
        .into_iter()
        .map(|s| {
            let bucket = match s.status.as_str() {
                "success" => "pass",
                "pending" => "pending",
                _ => "fail",
            };
            // Actions name a status `workflow / job (event)`
            let (workflow, name) = match s.context.split_once(" / ") {
                Some((w, job)) => (w.to_string(), job.to_string()),
                None => (String::new(), s.context.clone()),
            };
            let link = if s.target_url.starts_with('/') { format!("https://{host}{}", s.target_url) } else { s.target_url };
            PrCheck {
                name,
                state: s.status.to_ascii_uppercase(),
                bucket: bucket.into(),
                link,
                workflow,
                description: s.description,
                started_at: s.created_at,
                completed_at: if bucket == "pending" { None } else { s.updated_at },
            }
        })
        .collect())
}

pub fn summary(checks: &[PrCheck]) -> CheckSummary {
    checks.iter().fold(CheckSummary::default(), |mut s, c| {
        match c.bucket.as_str() {
            "pass" => s.passed += 1,
            "pending" => s.pending += 1,
            _ => s.failed += 1,
        }
        s
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_of_a_commit() {
        assert!(parse(br#"{"state":"","sha":"","total_count":0,"statuses":null}"#, "h.org").unwrap().is_empty());
        let out = br#"{"state":"failure","statuses":[
            {"context":"CI / build (pull_request)","status":"success","target_url":"/Org/ui/actions/runs/4/jobs/0","description":"Successful in 1m","created_at":"2026-12-13T02:28:00Z","updated_at":"2026-12-13T02:29:00Z"},
            {"context":"lint","status":"pending","target_url":"https://ci.example.org/7","description":"","created_at":"2026-12-13T02:28:00Z","updated_at":"2026-12-13T02:28:30Z"},
            {"context":"CI / test (pull_request)","status":"failure","target_url":"","description":"Failing after 2m"}]}"#;
        let checks = parse(out, "h.org").unwrap();
        assert_eq!((checks[0].workflow.as_str(), checks[0].name.as_str(), checks[0].bucket.as_str()), ("CI", "build (pull_request)", "pass"));
        assert_eq!(checks[0].link, "https://h.org/Org/ui/actions/runs/4/jobs/0");
        assert_eq!((checks[1].bucket.as_str(), checks[1].completed_at.as_deref()), ("pending", None));
        assert_eq!(checks[2].state, "FAILURE");
        assert_eq!(summary(&checks), CheckSummary { passed: 1, failed: 1, pending: 1 });
    }
}
