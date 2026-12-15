pub const LIST_ARGS: &[&str] = &["remote", "-v"];

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Remote {
    pub name: String,
    pub fetch_url: String,
    pub push_url: String,
}

/// `origin\turl (fetch)` / `origin\turl (push)` lines, one remote per name in listed order.
pub fn parse(out: &[u8]) -> Vec<Remote> {
    let mut remotes: Vec<Remote> = Vec::new();
    for line in String::from_utf8_lossy(out).lines() {
        let Some((name, rest)) = line.split_once('\t') else { continue };
        let (url, kind) = rest.rsplit_once(' ').unwrap_or((rest, "(fetch)"));
        let i = match remotes.iter().position(|r| r.name == name) {
            Some(i) => i,
            None => {
                remotes.push(Remote { name: name.into(), fetch_url: String::new(), push_url: String::new() });
                remotes.len() - 1
            }
        };
        if kind == "(push)" {
            remotes[i].push_url = url.into();
        } else {
            remotes[i].fetch_url = url.into();
        }
    }
    remotes
}

/// A hosted repository, the `owner/name` of its URL: on github.com, or on a Forgejo `host`.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GithubRepo {
    pub owner: String,
    pub name: String,
    /// The Forgejo instance; None is github.com.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
}

fn valid_segment(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

impl GithubRepo {
    /// `owner/name` on GitHub, `host/owner/name` on Forgejo.
    pub fn slug(&self) -> String {
        match &self.host {
            Some(host) => format!("{host}/{}/{}", self.owner, self.name),
            None => self.path(),
        }
    }

    /// `owner/name`, as the host's API and URLs name it.
    pub fn path(&self) -> String {
        format!("{}/{}", self.owner, self.name)
    }

    /// Both hosts ignore case in owner and repo names.
    pub fn is(&self, other: &GithubRepo) -> bool {
        self.host == other.host && self.owner.eq_ignore_ascii_case(&other.owner) && self.name.eq_ignore_ascii_case(&other.name)
    }

    pub fn parse_slug(slug: &str) -> Option<Self> {
        let mut parts = slug.rsplitn(3, '/');
        let (name, owner, host) = (parts.next()?, parts.next()?, parts.next());
        let host = match host {
            Some(h) if valid_segment(h) && h.contains('.') => Some(h.to_ascii_lowercase()),
            Some(_) => return None,
            None => None,
        };
        (valid_segment(owner) && valid_segment(name)).then(|| Self { owner: owner.into(), name: name.into(), host })
    }
}

/// The host and the path of a clone URL, of either form (`scheme://[user@]host[:port]/path` or
/// scp-like `[user@]host:path`).
fn host_and_path(url: &str) -> Option<(String, &str)> {
    let url = url.trim();
    let (host, path) = match url.split_once("://") {
        Some((_, rest)) => {
            let (authority, path) = rest.split_once('/')?;
            (authority.rsplit('@').next()?.split(':').next()?, path)
        }
        None => {
            let (authority, path) = url.split_once(':')?;
            (authority.rsplit('@').next()?, path)
        }
    };
    let path = path.trim_matches('/');
    Some((host.to_ascii_lowercase(), path.strip_suffix(".git").unwrap_or(path)))
}

/// `https://github.com/o/r.git`, `ssh://git@github.com:22/o/r`, `git@github.com:o/r.git`, and SSH
/// host aliases such as `git@github.com-work:o/r` (one key per account).
pub fn github_repo(url: &str) -> Option<GithubRepo> {
    let (host, path) = host_and_path(url)?;
    let github = matches!(host.as_str(), "github.com" | "www.github.com" | "ssh.github.com") || host.starts_with("github.com-");
    if !github {
        return None;
    }
    GithubRepo::parse_slug(path).filter(|r| r.host.is_none())
}

/// The repo behind `url` on GitHub, or on one of the Forgejo `hosts` (`ssh://git@host:2222/o/r`
/// as well as `https://host/o/r`).
pub fn hosted_repo(url: &str, forgejo_hosts: &[String]) -> Option<GithubRepo> {
    if let Some(repo) = github_repo(url) {
        return Some(repo);
    }
    let (host, path) = host_and_path(url)?;
    let host = forgejo_hosts.iter().find(|h| h.eq_ignore_ascii_case(&host))?;
    GithubRepo::parse_slug(path).filter(|r| r.host.is_none()).map(|r| GithubRepo { host: Some(host.to_ascii_lowercase()), ..r })
}

/// `owner/name` of any clone URL, whatever its host.
pub fn url_path_repo(url: &str) -> Option<GithubRepo> {
    GithubRepo::parse_slug(host_and_path(url)?.1).filter(|r| r.host.is_none())
}

/// A clone URL for `repo` in the same style (HTTPS or SSH) as `like`, so the same credentials work.
pub fn github_url(repo: &GithubRepo, like: &str) -> String {
    if like.trim_start().starts_with("http") {
        format!("https://github.com/{}.git", repo.path())
    } else {
        format!("git@github.com:{}.git", repo.path())
    }
}

/// `like` with its `owner/name` swapped for `repo`'s: same host, port, user and scheme.
pub fn sibling_url(repo: &GithubRepo, like: &str) -> String {
    let like = like.trim();
    let start = match like.split_once("://") {
        Some((scheme, rest)) => rest.find('/').map(|i| scheme.len() + 3 + i + 1),
        None => like.find(':').map(|i| i + 1),
    };
    match start {
        Some(i) => format!("{}{}.git", &like[..i], repo.path()),
        None => github_url(repo, like),
    }
}

/// The hosted repo behind `origin`, else behind the first remote on GitHub or a Forgejo host.
pub fn hosted_remote(remotes: &[Remote], forgejo_hosts: &[String]) -> Option<(String, GithubRepo)> {
    let hosted = |r: &Remote| hosted_repo(&r.fetch_url, forgejo_hosts).map(|g| (r.name.clone(), g));
    remotes.iter().find(|r| r.name == "origin").and_then(hosted).or_else(|| remotes.iter().find_map(hosted))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_urls_of_every_form() {
        let r = |owner: &str, name: &str| Some(GithubRepo { owner: owner.into(), name: name.into(), host: None });
        assert_eq!(github_repo("https://github.com/AvaCreation/ui.git"), r("AvaCreation", "ui"));
        assert_eq!(github_repo("https://user@github.com/a/b/"), r("a", "b"));
        assert_eq!(github_repo("http://www.github.com/a/b"), r("a", "b"));
        assert_eq!(github_repo("git@github.com:ImHoppy/gitdeck.git"), r("ImHoppy", "gitdeck"));
        assert_eq!(github_repo("ssh://git@github.com:22/a/b.git"), r("a", "b"));
        assert_eq!(github_repo("ssh://git@ssh.github.com:443/a/b.git"), r("a", "b"));
        assert_eq!(github_repo("git@github.com-work:a/b.git"), r("a", "b"));
        assert_eq!(github_repo("git://github.com/a/my.repo.git"), r("a", "my.repo"));
    }

    #[test]
    fn other_hosts_and_paths_are_not_github() {
        assert_eq!(github_repo("https://gitlab.com/a/b.git"), None);
        assert_eq!(github_repo("https://github.com.evil.io/a/b"), None);
        assert_eq!(github_repo("E:/repos/a"), None);
        assert_eq!(github_repo("https://github.com/a"), None);
        assert_eq!(github_repo("https://github.com/a/b/c"), None);
        assert_eq!(github_repo("/home/me/github.com:a/b"), None);
    }

    #[test]
    fn origin_wins_over_other_github_remotes() {
        let remote = |name: &str, url: &str| Remote { name: name.into(), fetch_url: url.into(), push_url: url.into() };
        let remotes = [remote("upstream", "git@github.com:up/x.git"), remote("origin", "https://github.com/me/x")];
        assert_eq!(hosted_remote(&remotes, &[]).map(|(n, g)| (n, g.slug())), Some(("origin".into(), "me/x".into())));
        let remotes = [remote("origin", "E:/x"), remote("hub", "git@github.com:up/x.git")];
        assert_eq!(hosted_remote(&remotes, &[]).map(|(n, _)| n), Some("hub".into()));
        assert!(GithubRepo::parse_slug("Up/X").unwrap().is(&GithubRepo::parse_slug("up/x").unwrap()));
        let fork = GithubRepo::parse_slug("alice/x").unwrap();
        assert_eq!(github_url(&fork, "https://github.com/me/x"), "https://github.com/alice/x.git");
        assert_eq!(github_url(&fork, "git@github.com:me/x.git"), "git@github.com:alice/x.git");
    }

    #[test]
    fn forgejo_remotes_on_a_known_host() {
        let hosts = ["git.example.org".to_string()];
        let repo = hosted_repo("ssh://git@git.example.org:2222/Org/Server.git", &hosts).unwrap();
        assert_eq!(repo.slug(), "git.example.org/Org/Server");
        assert_eq!(repo.path(), "Org/Server");
        assert_eq!(hosted_repo("https://Git.Example.org/Org/cfg.git", &hosts).unwrap().host.as_deref(), Some("git.example.org"));
        assert_eq!(hosted_repo("https://git.example.org/Org/cfg.git", &[]), None);
        assert_eq!(hosted_repo("https://other.org/Org/cfg.git", &hosts), None);
        assert_eq!(GithubRepo::parse_slug("git.example.org/Org/cfg"), Some(GithubRepo { owner: "Org".into(), name: "cfg".into(), host: Some("git.example.org".into()) }));
        assert_eq!(GithubRepo::parse_slug("nodot/Org/cfg"), None);
        assert!(!repo.is(&GithubRepo::parse_slug("Org/Server").unwrap()));
        let remotes = [Remote { name: "origin".into(), fetch_url: "git@git.example.org:o/r.git".into(), push_url: String::new() }];
        assert_eq!(hosted_remote(&remotes, &hosts).map(|(_, g)| g.slug()), Some("git.example.org/o/r".into()));
    }

    #[test]
    fn sibling_urls_keep_host_port_and_scheme() {
        let fork = GithubRepo::parse_slug("alice/x").unwrap();
        assert_eq!(sibling_url(&fork, "ssh://git@git.example.org:2222/Org/x.git"), "ssh://git@git.example.org:2222/alice/x.git");
        assert_eq!(sibling_url(&fork, "https://git.example.org/Org/x"), "https://git.example.org/alice/x.git");
        assert_eq!(sibling_url(&fork, "git@git.example.org:Org/x.git"), "git@git.example.org:alice/x.git");
        assert_eq!(url_path_repo("ssh://git@h.org:2222/a/b.git"), GithubRepo::parse_slug("a/b"));
    }

    #[test]
    fn fetch_and_push_urls() {
        let out = b"origin\thttps://x/a.git (fetch)\norigin\tgit@x:a.git (push)\nfork\tE:/repos/a (fetch)\nfork\tE:/repos/a (push)\n";
        let r = parse(out);
        assert_eq!(r.len(), 2);
        assert_eq!((r[0].fetch_url.as_str(), r[0].push_url.as_str()), ("https://x/a.git", "git@x:a.git"));
        assert_eq!(r[1].name, "fork");
    }
}
