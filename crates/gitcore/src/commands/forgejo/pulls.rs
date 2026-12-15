//! The PR list, page by page. Forgejo filters by open/closed, author and label ids; "merged",
//! "review requested" and "no label" are kept from each page here, so a page can come back short
//! while the list goes on.

use super::{encode, pull, repo_path};
use crate::commands::{
    gh::{
        pr_list::{ListState, Page, Scope},
        pr_query::{Order, Query, Sort},
    },
    remote::GithubRepo,
};

/// Rows per request: a screenful, back within a second.
pub const PAGE_SIZE: u32 = 25;

/// `labels` are the ids of the query's labels; `page` counts from 1.
pub fn path(repo: &GithubRepo, query: &Query, viewer: &str, labels: &[u64], page: u32) -> String {
    let state = match query.state {
        ListState::Open => "open",
        ListState::Closed | ListState::Merged => "closed",
    };
    let mut q = vec![format!("state={state}"), format!("limit={PAGE_SIZE}"), format!("page={page}")];
    let sort = match (query.sort, query.order) {
        (Sort::Updated, Order::Desc) => Some("recentupdate"),
        (Sort::Updated, Order::Asc) => Some("leastupdate"),
        (Sort::Comments, Order::Desc) => Some("mostcomment"),
        (Sort::Comments, Order::Asc) => Some("leastcomment"),
        (Sort::Created, Order::Asc) => Some("oldest"),
        (Sort::Created, Order::Desc) | (Sort::BestMatch, _) => None,
    };
    q.extend(sort.map(|s| format!("sort={s}")));
    if query.scope == Scope::Mine {
        q.push(format!("poster={}", encode(viewer)));
    }
    q.extend(labels.iter().map(|id| format!("labels={id}")));
    repo_path(repo, &format!("pulls?{}", q.join("&")))
}

/// One page; `next` is the following page number while this one was full.
pub fn parse(out: &[u8], query: &Query, viewer: &str, page: u32) -> Result<Page, serde_json::Error> {
    let raw: Vec<pull::Pull> = serde_json::from_slice(out)?;
    let full = raw.len() as u32 >= PAGE_SIZE;
    let prs = raw
        .into_iter()
        .filter(|p| query.state != ListState::Merged || p.merged)
        .filter(|p| query.scope != Scope::Review || p.review_requests().iter().any(|r| r.eq_ignore_ascii_case(viewer)))
        .filter(|p| !query.no_label || p.labels().is_empty())
        .map(|p| p.summary())
        .collect();
    Ok(Page { prs, next: full.then(|| (page + 1).to_string()) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> GithubRepo {
        GithubRepo { owner: "Org".into(), name: "ui".into(), host: Some("git.example.org".into()) }
    }

    #[test]
    fn query_to_path() {
        assert_eq!(path(&repo(), &Query::open(), "me", &[], 1), "repos/Org/ui/pulls?state=open&limit=25&page=1&sort=recentupdate");
        let q = Query { state: ListState::Merged, scope: Scope::Mine, sort: Sort::Created, order: Order::Desc, ..Query::open() };
        assert_eq!(path(&repo(), &q, "a b", &[3, 9], 2), "repos/Org/ui/pulls?state=closed&limit=25&page=2&poster=a%20b&labels=3&labels=9");
    }

    #[test]
    fn real_page() {
        let page = parse(include_bytes!("testdata/pulls.json"), &Query::open(), "me", 1).unwrap();
        assert_eq!(page.prs.len(), 3);
        assert_eq!(page.next, None);
        let first = &page.prs[0];
        assert_eq!((first.number, first.state.as_str(), first.author.as_str()), (145, "OPEN", "alice"));
        assert_eq!(first.head_ref_name, "feat/ems-bed-care-all");
        assert_eq!(first.labels.len(), 3);
        assert_eq!(first.labels[0].color, "a2eeef");
        assert!(!first.is_cross_repository);
        let merged = Query { state: ListState::Merged, ..Query::open() };
        assert!(parse(include_bytes!("testdata/pulls.json"), &merged, "me", 1).unwrap().prs.is_empty());
        let unlabeled = Query { no_label: true, ..Query::open() };
        assert!(parse(include_bytes!("testdata/pulls.json"), &unlabeled, "me", 1).unwrap().prs.iter().all(|p| p.labels.is_empty()));
    }
}
