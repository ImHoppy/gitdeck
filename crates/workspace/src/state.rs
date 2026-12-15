use gitcore::{
    commands::{ahead_behind, head, operation, status},
    model::{Head, Operation, StatusCounts, Tracking},
    GitRunner, RunError,
};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoState {
    pub head: Head,
    pub head_sha: Option<String>,
    pub gitdir: PathBuf,
    /// Where refs live: the main repo's gitdir for a linked worktree, else `gitdir`.
    pub common_dir: PathBuf,
    pub tracking: Tracking,
    pub status: StatusCounts,
    pub operation: Option<Operation>,
    /// A `git bisect` is running (it doesn't block other work, so it isn't an operation).
    pub bisecting: bool,
}

pub async fn load<R: GitRunner>(runner: &R, path: &Path) -> Result<RepoState, RunError> {
    let gitdir_fut = git_dirs(runner, path);
    let symbolic_fut = runner.run(path, head::SYMBOLIC_ARGS);
    let sha_fut = runner.run(path, head::SHA_ARGS);
    let status_fut = runner.run_ok(path, status::ARGS);
    let ((gitdir, common_dir), symbolic, sha, status_out) =
        futures::try_join!(gitdir_fut, symbolic_fut, sha_fut, status_fut)?;

    let sha_out = sha.ok().then_some(&sha.stdout[..]);
    let head = head::parse(symbolic.ok().then_some(&symbolic.stdout[..]), sha_out);
    let head_sha = sha_out.map(|s| String::from_utf8_lossy(s).trim().to_string());
    let tracking = match &head {
        Head::Branch { name } => {
            let args = ahead_behind::args(name);
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            ahead_behind::parse(&runner.run_ok(path, &args).await?)
        }
        _ => Tracking::default(),
    };
    Ok(RepoState {
        head,
        head_sha,
        tracking,
        status: status::parse(&status_out),
        operation: operation::detect(&gitdir),
        bisecting: gitdir.join("BISECT_LOG").exists(),
        gitdir,
        common_dir,
    })
}

const DIRS_ARGS: &[&str] = &["rev-parse", "--path-format=absolute", "--git-dir", "--git-common-dir"];

async fn git_dirs<R: GitRunner>(runner: &R, path: &Path) -> Result<(PathBuf, PathBuf), RunError> {
    Ok(parse_dirs(&runner.run_ok(path, DIRS_ARGS).await?))
}

fn parse_dirs(out: &[u8]) -> (PathBuf, PathBuf) {
    let text = String::from_utf8_lossy(out);
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let gitdir = PathBuf::from(lines.next().unwrap_or_default());
    let common = lines.next().map_or_else(|| gitdir.clone(), PathBuf::from);
    (gitdir, common)
}

pub(crate) async fn git_dir<R: GitRunner>(runner: &R, path: &Path) -> Result<PathBuf, RunError> {
    let out = runner.run_ok(path, &["rev-parse", "--absolute-git-dir"]).await?;
    Ok(PathBuf::from(String::from_utf8_lossy(&out).trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linked_worktree_dirs() {
        let (g, c) = parse_dirs(b"E:/r/.git/worktrees/feat\nE:/r/.git\n");
        assert_eq!((g, c), (PathBuf::from("E:/r/.git/worktrees/feat"), PathBuf::from("E:/r/.git")));
        let (g, c) = parse_dirs(b"/r/.git\n");
        assert_eq!(g, c);
    }
}
