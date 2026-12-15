//! Pull requests on Forgejo hosts, through the host's own `fj` login: the hosts fj is logged in
//! to are the Forgejo hosts gitdeck knows, and their token is read for one call at a time.

pub mod client;
mod pulls;

use crate::command_log::CommandLog;
use anyhow::{anyhow, bail};
use gitcore::{
    commands::forgejo::{auth::{self, ForgejoAvailability}, Method, Request},
    CommandRecord,
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const READY_TTL: Duration = Duration::from_secs(10 * 60);
/// After `fj auth login` on the host, the view comes alive without a restart.
const NOT_READY_TTL: Duration = Duration::from_secs(20);
const HOSTS_TTL: Duration = Duration::from_secs(20);

pub struct Forgejo {
    hosts: Mutex<Option<(Instant, Vec<String>)>>,
    availability: Mutex<HashMap<String, (Instant, ForgejoAvailability)>>,
    log: Arc<CommandLog>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Forgejo {
    pub fn new(log: Arc<CommandLog>) -> Self {
        Self { hosts: Mutex::default(), availability: Mutex::default(), log }
    }

    /// The hosts fj has a token for.
    pub async fn hosts(&self) -> Vec<String> {
        if let Some((at, known)) = lock(&self.hosts).clone() {
            if at.elapsed() < HOSTS_TTL {
                return known;
            }
        }
        let found: Vec<String> = client::logins().await.into_iter().map(|l| l.host).collect();
        *lock(&self.hosts) = Some((Instant::now(), found.clone()));
        found
    }

    pub async fn availability(&self, host: &str, recheck: bool) -> ForgejoAvailability {
        if let Some((at, known)) = lock(&self.availability).get(host).cloned() {
            let ttl = if matches!(known, ForgejoAvailability::Ready { .. }) { READY_TTL } else { NOT_READY_TTL };
            if !recheck && at.elapsed() < ttl {
                return known;
            }
        }
        let found = match self.call(host, Request::get(auth::USER_PATH.into())).await.and_then(|b| auth::parse_user(&b).map_err(|e| anyhow!("{e}"))) {
            Ok(login) => ForgejoAvailability::Ready { host: host.into(), login },
            Err(e) => ForgejoAvailability::Failed { host: host.into(), message: e.to_string() },
        };
        lock(&self.availability).insert(host.into(), (Instant::now(), found.clone()));
        found
    }

    pub async fn all(&self, recheck: bool) -> Vec<ForgejoAvailability> {
        let mut out = Vec::new();
        for host in self.hosts().await {
            out.push(self.availability(&host, recheck).await);
        }
        out
    }

    /// The account fj is logged in as on `host`, or why there is none.
    pub async fn viewer(&self, host: &str) -> anyhow::Result<String> {
        match self.availability(host, false).await {
            ForgejoAvailability::Ready { login, .. } => Ok(login),
            ForgejoAvailability::Failed { message, .. } => bail!("{host}: {message} (run `fj -H {host} auth login` on the host)"),
        }
    }

    pub async fn call(&self, host: &str, req: Request) -> anyhow::Result<Vec<u8>> {
        self.send(host, req, None).await
    }

    /// Uploads one file; answers what Forgejo answered.
    pub async fn upload(&self, host: &str, path: String, name: String, bytes: Vec<u8>) -> anyhow::Result<Vec<u8>> {
        let req = Request { method: Method::Post, path, body: None };
        self.send(host, req, Some(client::Payload::File { name, bytes })).await
    }

    async fn send(&self, host: &str, req: Request, file: Option<client::Payload>) -> anyhow::Result<Vec<u8>> {
        let Some(token) = client::token(host).await else {
            bail!("fj is not logged in to {host}: run `fj -H {host} auth login` on the host");
        };
        let started = Instant::now();
        let args = vec![format!("{:?}", req.method).to_uppercase(), req.path.clone()];
        let answer = client::send(host, token, req, file).await;
        let (code, output) = match &answer {
            Ok(a) if a.ok() => (a.status as i32, String::new()),
            Ok(a) => (a.status as i32, a.error()),
            Err(e) => (-1, e.clone()),
        };
        self.log.push(CommandRecord {
            program: "forgejo",
            cwd: host.into(),
            args,
            code,
            millis: started.elapsed().as_millis() as u64,
            at: SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()),
            output: output.clone(),
        });
        match answer {
            Ok(a) if a.ok() => Ok(a.body),
            Ok(_) => bail!("{host}: {output}"),
            Err(e) => bail!("{host}: {e}"),
        }
    }

    /// Every page of a list endpoint, `page` → path, until a short page.
    pub async fn all_pages<T>(&self, host: &str, size: u32, path: impl Fn(u32) -> String, parse: impl Fn(&[u8]) -> Result<Vec<T>, serde_json::Error>) -> anyhow::Result<Vec<T>> {
        let mut all = Vec::new();
        for page in 1..=MAX_PAGES {
            let items = parse(&self.call(host, Request::get(path(page))).await?)?;
            let full = items.len() as u32 >= size;
            all.extend(items);
            if !full {
                break;
            }
        }
        Ok(all)
    }
}

/// 2,500 rows at 50 a page: past it a PR is better read on the host.
const MAX_PAGES: u32 = 50;
