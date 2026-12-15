//! The pull request view's hosted side, opt-in (`github_prs`). Every call goes through the host's
//! own login (`gh` for GitHub, `fj` for Forgejo hosts), so gitdeck never holds or asks for a token.

pub mod cache;
pub mod http;
pub mod drafts;
pub mod image;
mod lists;

pub use lists::PrList;

use crate::{command_log::CommandLog, events::Event, forgejo::Forgejo};
use anyhow::bail;
use gitcore::{
    commands::{
        gh::{auth::{self, GhAvailability}, pr_query::Query},
        remote::{self, GithubRepo},
    },
    GhRunner, GitRunner, ProcessRunner, RunError,
};
use serde::Serialize;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::sync::broadcast;
use workspace::throttle::Throttle;

/// A working login is asked again now and then: it can be revoked on the host.
const READY_TTL: Duration = Duration::from_secs(10 * 60);
/// After `gh auth login` on the host, the view comes alive without a restart.
const NOT_READY_TTL: Duration = Duration::from_secs(20);
const BACKGROUND_GAP: Duration = Duration::from_secs(120);
const MANUAL_GAP: Duration = Duration::from_secs(5);
pub struct Github {
    enabled: AtomicBool,
    availability: Mutex<Option<(Instant, GhAvailability)>>,
    remotes: Mutex<HashMap<PathBuf, Option<(String, GithubRepo)>>>,
    lists: Mutex<HashMap<lists::ListKey, PrList>>,
    /// One fetch at a time per list: the next page waits for a refresh instead of racing it.
    gates: Mutex<HashMap<lists::ListKey, Arc<tokio::sync::Mutex<()>>>>,
    throttle: Mutex<Throttle>,
    pub cache: cache::Cache,
    /// Per clone: the branch left by "Switch to this branch" and the stash made then.
    switched: Mutex<HashMap<PathBuf, SwitchedFrom>>,
    events: broadcast::Sender<Event>,
    pub forgejo: Forgejo,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchedFrom {
    pub previous: String,
    pub stash: Option<String>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn key(repo: &GithubRepo) -> String {
    repo.slug().to_lowercase()
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// gh's own message, or what to do when it isn't there.
pub fn gh_error(e: RunError) -> anyhow::Error {
    match e {
        RunError::Spawn(e) if e.kind() == std::io::ErrorKind::NotFound => anyhow::anyhow!("gh is not installed on the host"),
        RunError::Failed { stderr, .. } => anyhow::anyhow!("{}", stderr.trim_start_matches("gh: ")),
        e => e.into(),
    }
}

impl Github {
    pub fn new(enabled: bool, events: broadcast::Sender<Event>, log: Arc<CommandLog>) -> Self {
        Self {
            enabled: AtomicBool::new(enabled),
            availability: Mutex::new(None),
            remotes: Mutex::default(),
            lists: Mutex::default(),
            gates: Mutex::default(),
            throttle: Mutex::new(Throttle::new(BACKGROUND_GAP, MANUAL_GAP)),
            cache: cache::Cache::default(),
            switched: Mutex::default(),
            events,
            forgejo: Forgejo::new(log),
        }
    }

    pub fn enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::Relaxed);
    }

    pub async fn availability(&self, runner: &ProcessRunner, recheck: bool) -> GhAvailability {
        if let Some((at, known)) = lock(&self.availability).clone() {
            let ttl = if matches!(known, GhAvailability::Ready { .. }) { READY_TTL } else { NOT_READY_TTL };
            if !recheck && at.elapsed() < ttl {
                return known;
            }
        }
        let found = match runner.gh(&std::env::temp_dir(), auth::STATUS_ARGS, None).await {
            Ok(out) => auth::parse(&out.stdout),
            Err(RunError::Spawn(e)) if e.kind() == std::io::ErrorKind::NotFound => GhAvailability::Missing,
            Err(e) => GhAvailability::Failed { message: e.to_string() },
        };
        *lock(&self.availability) = Some((Instant::now(), found.clone()));
        found
    }

    pub fn ensure_enabled(&self) -> anyhow::Result<()> {
        if !self.enabled() {
            bail!("pull requests are off (Settings)");
        }
        Ok(())
    }

    /// Refuses unless the feature is on and the repo's host has a login: gh's, or fj's.
    pub async fn ready_for(&self, runner: &ProcessRunner, repo: &GithubRepo) -> anyhow::Result<String> {
        match &repo.host {
            Some(host) => {
                self.ensure_enabled()?;
                self.forgejo.viewer(host).await
            }
            None => self.ready(runner).await,
        }
    }

    /// Refuses unless the feature is on and gh has a login.
    pub async fn ready(&self, runner: &ProcessRunner) -> anyhow::Result<String> {
        self.ensure_enabled()?;
        match self.availability(runner, false).await {
            GhAvailability::Ready { login } => Ok(login),
            GhAvailability::LoggedOut => bail!("gh is not logged in: run `gh auth login` on the host"),
            GhAvailability::Missing => bail!("gh is not installed on the host"),
            GhAvailability::Failed { message } => bail!("{message}"),
        }
    }

    /// The remote and hosted repo of the clone at `path`, if it has one on GitHub or a Forgejo host.
    pub async fn remote_of(&self, runner: &ProcessRunner, path: &Path, reload: bool) -> Option<(String, GithubRepo)> {
        if !reload {
            if let Some(known) = lock(&self.remotes).get(path) {
                return known.clone();
            }
        }
        let out = runner.run_ok(path, remote::LIST_ARGS).await.ok()?;
        let found = remote::hosted_remote(&remote::parse(&out), &self.forgejo.hosts().await);
        lock(&self.remotes).insert(path.to_path_buf(), found.clone());
        found
    }

    pub fn switched_from(&self, path: &Path) -> Option<SwitchedFrom> {
        lock(&self.switched).get(path).cloned()
    }

    pub fn set_switched_from(&self, path: &Path, from: Option<SwitchedFrom>) {
        match from {
            Some(f) => lock(&self.switched).insert(path.to_path_buf(), f),
            None => lock(&self.switched).remove(path),
        };
    }

    pub fn navigate(&self, target: serde_json::Value) {
        let _ = self.events.send(Event::Navigate(target));
    }

    /// After an auto fetch: the open PRs of each fetched repo, quietly, skipping what fails.
    pub fn refresh_after_fetch(self: &Arc<Self>, runner: ProcessRunner, paths: Vec<PathBuf>) {
        if !self.enabled() {
            return;
        }
        let gh = self.clone();
        tokio::spawn(async move {
            let mut seen = std::collections::HashSet::new();
            for path in paths {
                let Some((_, repo)) = gh.remote_of(&runner, &path, false).await else { continue };
                if seen.insert(key(&repo)) && gh.ready_for(&runner, &repo).await.is_ok() {
                    let _ = gh.list(&runner, &path, &repo, &Query::open(), false, None).await;
                }
            }
        });
    }
}
