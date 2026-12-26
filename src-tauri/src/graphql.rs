use async_graphql::{
    Context, EmptyMutation, EmptySubscription, Enum, Object, Schema, SimpleObject,
};
use std::collections::HashMap;
use std::sync::RwLock;

const MAX_LOG_PAGE: i32 = 200;

use crate::git;

pub type GitqSchema = Schema<QueryRoot, EmptyMutation, EmptySubscription>;

const WORKING_SENTINEL: &str = "__working__";

pub struct AppState {
    pub repo_path: RwLock<Option<String>>,
}

pub struct QueryRoot;

#[Object]
impl QueryRoot {
    async fn home_path(&self) -> String {
        git::home_path()
    }

    async fn list_directory(&self, path: String) -> async_graphql::Result<Vec<FsEntry>> {
        Ok(git::list_directory(&path)?
            .into_iter()
            .map(|e| FsEntry {
                name: e.name,
                path: e.path,
                is_git_repo: e.is_git_repo,
            })
            .collect())
    }

    async fn repository(
        &self,
        ctx: &Context<'_>,
        path: Option<String>,
    ) -> async_graphql::Result<Option<RepositoryObject>> {
        if let Some(path) = path {
            git::open(&path)?;
            return Ok(Some(RepositoryObject { path }));
        }
        let state = ctx.data::<AppState>()?;
        let path = state
            .repo_path
            .read()
            .map_err(|_| "Repository state is unavailable")?
            .clone();
        Ok(path.map(|path| RepositoryObject { path }))
    }

    async fn open_repository(
        &self,
        ctx: &Context<'_>,
        path: String,
    ) -> async_graphql::Result<RepositoryObject> {
        git::open(&path)?;
        let state = ctx.data::<AppState>()?;
        *state
            .repo_path
            .write()
            .map_err(|_| "Repository state is unavailable")? = Some(path.clone());
        Ok(RepositoryObject { path })
    }
}

pub struct RepositoryObject {
    path: String,
}

#[Object]
impl RepositoryObject {
    async fn path(&self) -> &str {
        &self.path
    }

    async fn has_working_tree(&self) -> async_graphql::Result<bool> {
        Ok(git::open(&self.path)?.workdir().is_some())
    }

    async fn current_branch(&self) -> async_graphql::Result<String> {
        let repo = git::open(&self.path)?;
        Ok(git::current_branch(&repo)?)
    }

    async fn branches(&self) -> async_graphql::Result<Vec<Branch>> {
        let repo = git::open(&self.path)?;
        Ok(git::branches(&repo)?
            .into_iter()
            .map(|b| Branch {
                name: b.name,
                reference: b.reference,
                is_head: b.is_head,
                remote: b.remote,
            })
            .collect())
    }

    async fn tree(
        &self,
        path: Option<String>,
        r#ref: Option<String>,
    ) -> async_graphql::Result<Vec<TreeEntry>> {
        let repo = git::open(&self.path)?;
        let entries = if r#ref.as_deref() == Some(WORKING_SENTINEL) {
            git::working_tree(&repo, path.as_deref())?
        } else {
            git::tree(&repo, path.as_deref(), r#ref.as_deref())?
        };
        Ok(entries
            .into_iter()
            .map(|e| TreeEntry {
                name: e.name,
                path: e.path,
                entry_type: match e.entry_type {
                    git::EntryType::Blob => EntryKind::Blob,
                    git::EntryType::Tree => EntryKind::Tree,
                },
            })
            .collect())
    }

    async fn file(
        &self,
        path: String,
        r#ref: Option<String>,
    ) -> async_graphql::Result<Option<FileContent>> {
        let repo = git::open(&self.path)?;
        let result = if r#ref.as_deref() == Some(WORKING_SENTINEL) {
            git::working_file(&repo, &path)?
        } else {
            git::file(&repo, &path, r#ref.as_deref())?
        };
        Ok(result.map(|f| FileContent {
            path: f.path,
            display_path: f.display_path,
            content: f.content,
            size: i32::try_from(f.size).unwrap_or(i32::MAX),
            is_binary: f.is_binary,
        }))
    }

    async fn blame(
        &self,
        path: String,
        r#ref: Option<String>,
        start: i32,
        end: i32,
    ) -> async_graphql::Result<Vec<git::BlameOrigin>> {
        let repo = git::open(&self.path)?;
        Ok(git::blame(&repo, &path, r#ref.as_deref(), start, end)?)
    }

    async fn merge_base(&self, ref1: String, ref2: String) -> async_graphql::Result<String> {
        let repo = git::open(&self.path)?;
        Ok(git::merge_base(&repo, &ref1, &ref2)?)
    }

    async fn log(
        &self,
        r#ref: Option<String>,
        skip: Option<i32>,
        limit: Option<i32>,
    ) -> async_graphql::Result<CommitLog> {
        let repo = git::open(&self.path)?;
        let skip = skip.unwrap_or(0);
        let limit = limit.unwrap_or(50);
        if skip < 0 {
            return Err("Log skip must not be negative".into());
        }
        if !(1..=MAX_LOG_PAGE).contains(&limit) {
            return Err(format!("Log limit must be between 1 and {MAX_LOG_PAGE}").into());
        }
        let s = skip as usize;
        let l = limit as usize;
        let commits_raw = git::commit_log(&repo, r#ref.as_deref(), s, l + 1)?;
        let all_decorations = git::decorations(&repo)?;

        let mut decor_map: HashMap<String, Vec<CommitDecoration>> = HashMap::new();
        for d in all_decorations {
            decor_map.entry(d.oid).or_default().push(CommitDecoration {
                name: d.name,
                kind: match d.kind {
                    git::DecorKind::LocalBranch => DecorationKind::LocalBranch,
                    git::DecorKind::RemoteBranch => DecorationKind::RemoteBranch,
                    git::DecorKind::Tag => DecorationKind::Tag,
                    git::DecorKind::Head => DecorationKind::Head,
                },
            });
        }

        let has_more = commits_raw.len() > l;
        let commits = commits_raw
            .into_iter()
            .take(l)
            .map(|c| {
                let decorations = decor_map.remove(&c.oid).unwrap_or_default();
                CommitNode {
                    oid: c.oid,
                    short_id: c.short_id,
                    message: c.message,
                    author_name: c.author_name,
                    author_email: c.author_email,
                    author_time: c.author_time,
                    parent_ids: c.parent_ids,
                    decorations,
                }
            })
            .collect();

        Ok(CommitLog { commits, has_more })
    }

    async fn diff(
        &self,
        base: Option<String>,
        head: String,
        ignore_whitespace: Option<bool>,
    ) -> async_graphql::Result<Vec<DiffEntry>> {
        let repo = git::open(&self.path)?;
        let files = git::compare(
            &repo,
            base.as_deref(),
            &head,
            ignore_whitespace.unwrap_or(false),
        )?;
        Ok(files
            .into_iter()
            .map(|e| DiffEntry {
                path: e.path,
                display_path: e.display_path,
                old_path: e.old_path,
                old_display_path: e.old_display_path,
                status: diff_status(e.status),
                additions: i32::try_from(e.additions).unwrap_or(i32::MAX),
                deletions: i32::try_from(e.deletions).unwrap_or(i32::MAX),
            })
            .collect())
    }

    async fn diff_file(
        &self,
        base: Option<String>,
        head: String,
        path: String,
        ignore_whitespace: Option<bool>,
    ) -> async_graphql::Result<FileDiff> {
        let repo = git::open(&self.path)?;
        let info = git::diff_file(
            &repo,
            base.as_deref(),
            &head,
            &path,
            ignore_whitespace.unwrap_or(false),
        )?;
        Ok(FileDiff {
            path: info.path,
            status: diff_status(info.status),
            is_binary: info.is_binary,
            hunks: info
                .hunks
                .into_iter()
                .map(|h| DiffHunk {
                    header: h.header,
                    old_start: h.old_start as i32,
                    old_lines: h.old_lines as i32,
                    new_start: h.new_start as i32,
                    new_lines: h.new_lines as i32,
                    lines: h
                        .lines
                        .into_iter()
                        .map(|l| DiffLine {
                            origin: l.origin.to_string(),
                            old_lineno: l.old_lineno.map(|n| n as i32),
                            new_lineno: l.new_lineno.map(|n| n as i32),
                            content: l.content,
                        })
                        .collect(),
                })
                .collect(),
        })
    }
}

#[derive(SimpleObject)]
struct Branch {
    name: String,
    reference: String,
    is_head: bool,
    remote: Option<String>,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
enum EntryKind {
    Blob,
    Tree,
}

#[derive(SimpleObject)]
struct TreeEntry {
    name: String,
    path: String,
    entry_type: EntryKind,
}

#[derive(SimpleObject)]
struct FileContent {
    path: String,
    display_path: String,
    content: String,
    size: i32,
    is_binary: bool,
}

#[derive(SimpleObject)]
struct FsEntry {
    name: String,
    path: String,
    is_git_repo: bool,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
enum DiffStatusKind {
    Added,
    Deleted,
    Modified,
    Renamed,
}

fn diff_status(s: git::DiffStatus) -> DiffStatusKind {
    match s {
        git::DiffStatus::Added => DiffStatusKind::Added,
        git::DiffStatus::Deleted => DiffStatusKind::Deleted,
        git::DiffStatus::Modified => DiffStatusKind::Modified,
        git::DiffStatus::Renamed => DiffStatusKind::Renamed,
    }
}

#[derive(SimpleObject)]
struct DiffEntry {
    path: String,
    display_path: String,
    old_path: Option<String>,
    old_display_path: Option<String>,
    status: DiffStatusKind,
    additions: i32,
    deletions: i32,
}

#[derive(SimpleObject)]
struct DiffLine {
    origin: String,
    old_lineno: Option<i32>,
    new_lineno: Option<i32>,
    content: String,
}

#[derive(SimpleObject)]
struct DiffHunk {
    header: String,
    old_start: i32,
    old_lines: i32,
    new_start: i32,
    new_lines: i32,
    lines: Vec<DiffLine>,
}

#[derive(SimpleObject)]
struct FileDiff {
    path: String,
    status: DiffStatusKind,
    is_binary: bool,
    hunks: Vec<DiffHunk>,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
enum DecorationKind {
    LocalBranch,
    RemoteBranch,
    Tag,
    Head,
}

#[derive(SimpleObject)]
struct CommitDecoration {
    name: String,
    kind: DecorationKind,
}

#[derive(SimpleObject)]
struct CommitNode {
    oid: String,
    short_id: String,
    message: String,
    author_name: String,
    author_email: String,
    author_time: i64,
    parent_ids: Vec<String>,
    decorations: Vec<CommitDecoration>,
}

#[derive(SimpleObject)]
struct CommitLog {
    commits: Vec<CommitNode>,
    has_more: bool,
}
