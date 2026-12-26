use git2::{ErrorCode, Oid, Patch, Repository};
use std::{
    fmt::Write as _,
    fs,
    hash::{BuildHasher, RandomState},
    io::ErrorKind,
    path::{Component, Path, PathBuf},
};

pub fn open(path: &str) -> Result<Repository, String> {
    Repository::open(path).map_err(git_error)
}

fn git_error(error: git2::Error) -> String {
    error.message().to_owned()
}

pub struct DirEntry {
    pub name: String,
    pub path: String,
    pub is_git_repo: bool,
}

pub fn list_directory(path: &str) -> Result<Vec<DirEntry>, String> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(path).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        // Repository roots are currently passed as UTF-8 filesystem paths, not Git path keys.
        let Some(full_path) = path.to_str() else {
            continue;
        };
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if name.starts_with('.') || !entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            continue;
        }
        let is_git_repo = (path.join(".git").exists() || path.join("HEAD").is_file())
            && Repository::open(&path).is_ok();
        entries.push(DirEntry {
            name: name.to_owned(),
            path: full_path.to_owned(),
            is_git_repo,
        });
    }
    entries.sort_by(|a, b| {
        b.is_git_repo
            .cmp(&a.is_git_repo)
            .then_with(|| compare_names(&a.name, &b.name))
    });
    Ok(entries)
}

fn compare_names(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_lowercase()
        .cmp(&b.to_lowercase())
        .then_with(|| a.cmp(b))
}

pub fn home_path() -> String {
    std::env::var("HOME").unwrap_or_else(|_| "/".to_string())
}

fn is_unborn(error: &git2::Error) -> bool {
    error.code() == ErrorCode::UnbornBranch
}

pub fn current_branch(repo: &Repository) -> Result<String, String> {
    match repo.head() {
        Ok(head) if head.is_branch() => Ok(head.shorthand().unwrap_or("HEAD").to_owned()),
        Ok(_) => Ok("HEAD".to_owned()),
        Err(error) if is_unborn(&error) => Ok("HEAD".to_owned()),
        Err(error) => Err(git_error(error)),
    }
}

pub struct BranchInfo {
    pub name: String,
    pub reference: String,
    pub is_head: bool,
    pub remote: Option<String>,
}

pub fn branches(repo: &Repository) -> Result<Vec<BranchInfo>, String> {
    let mut result = Vec::new();
    for branch in repo.branches(None).map_err(git_error)? {
        let (branch, kind) = branch.map_err(git_error)?;
        let raw = branch.get();
        // A lossy branch name cannot be resolved by libgit2's UTF-8 ref APIs.
        let (Ok(reference), Ok(name)) = (raw.name(), branch.name()) else {
            continue;
        };
        let remote = match kind {
            git2::BranchType::Remote => {
                if raw.symbolic_target_bytes().is_some() {
                    continue;
                }
                Some(
                    repo.branch_remote_name(reference)
                        .ok()
                        .and_then(|buf| buf.as_str().ok().map(str::to_owned))
                        .unwrap_or_else(|| name.split('/').next().unwrap_or(name).to_owned()),
                )
            }
            git2::BranchType::Local => None,
        };
        result.push(BranchInfo {
            name: name.to_owned(),
            reference: reference.to_owned(),
            is_head: branch.is_head(),
            remote,
        });
    }
    result.sort_by(|a, b| {
        a.remote
            .is_some()
            .cmp(&b.remote.is_some())
            .then_with(|| compare_names(&a.name, &b.name))
    });
    Ok(result)
}

// Ordinary UTF-8 paths keep their existing IPC spelling. Since Git paths never
// contain NUL, a NUL prefix can mark escaped raw bytes without aliasing a real name.
const RAW_PATH_PREFIX: &str = "\0gitq:";

fn path_key(bytes: &[u8]) -> String {
    if let Ok(path) = std::str::from_utf8(bytes) {
        return path.to_owned();
    }
    let mut key = String::from(RAW_PATH_PREFIX);
    for byte in bytes {
        write!(key, "{byte:02x}").expect("writing to a String cannot fail");
    }
    key
}

// Different invalid bytes stay distinguishable, unlike with U+FFFD replacement.
fn escape_invalid_utf8(bytes: &[u8]) -> String {
    let mut display = String::new();
    for chunk in bytes.utf8_chunks() {
        display.push_str(chunk.valid());
        for byte in chunk.invalid() {
            write!(display, "\\x{byte:02x}").expect("writing to a String cannot fail");
        }
    }
    display
}

#[cfg(unix)]
fn path_from_bytes(bytes: &[u8]) -> Result<PathBuf, String> {
    use std::os::unix::ffi::OsStrExt;
    Ok(PathBuf::from(std::ffi::OsStr::from_bytes(bytes)))
}

#[cfg(not(unix))]
fn path_from_bytes(bytes: &[u8]) -> Result<PathBuf, String> {
    std::str::from_utf8(bytes)
        .map(PathBuf::from)
        .map_err(|_| "This platform cannot open a non-UTF-8 path".to_owned())
}

fn repo_relative(key: &str) -> Result<(Vec<u8>, PathBuf), String> {
    let bytes = if let Some(raw) = key.strip_prefix(RAW_PATH_PREFIX) {
        if !raw.bytes().all(|b| b.is_ascii_hexdigit()) || !raw.len().is_multiple_of(2) {
            return Err("Invalid repository path key".to_owned());
        }
        (0..raw.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&raw[i..i + 2], 16))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "Invalid repository path key".to_owned())?
    } else {
        key.as_bytes().to_vec()
    };
    let path = path_from_bytes(&bytes)?;
    if bytes.contains(&0)
        || bytes.split(|b| *b == b'/').any(|component| {
            component.is_empty()
                || component == b"."
                || component == b".."
                || component.eq_ignore_ascii_case(b".git")
        })
        || path.components().any(
            |part| !matches!(part, Component::Normal(name) if !name.eq_ignore_ascii_case(".git")),
        )
    {
        return Err("Expected a relative repository path outside Git metadata".to_owned());
    }
    Ok((bytes, path))
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub enum EntryType {
    Tree,
    Blob,
}

pub struct TreeEntry {
    pub name: String,
    pub path: String,
    pub entry_type: EntryType,
}

fn joined_path(parent: &[u8], name: &[u8]) -> String {
    if parent.is_empty() {
        return path_key(name);
    }
    let mut full = parent.to_vec();
    full.push(b'/');
    full.extend(name);
    path_key(&full)
}

fn sort_tree(entries: &mut [TreeEntry]) {
    entries.sort_by(|a, b| {
        a.entry_type
            .cmp(&b.entry_type)
            .then_with(|| compare_names(&a.name, &b.name))
            .then_with(|| a.path.cmp(&b.path))
    });
}

fn resolve_tree<'a>(repo: &'a Repository, git_ref: &str) -> Result<Option<git2::Tree<'a>>, String> {
    let object = if git_ref == "HEAD" {
        match repo.head() {
            Ok(head) => head.peel(git2::ObjectType::Any),
            Err(error) if is_unborn(&error) => return Ok(None),
            Err(error) => return Err(git_error(error)),
        }
    } else {
        repo.revparse_single(git_ref)
    };
    object
        .and_then(|obj| obj.peel_to_tree())
        .map(Some)
        .map_err(git_error)
}

pub fn tree(
    repo: &Repository,
    path: Option<&str>,
    git_ref: Option<&str>,
) -> Result<Vec<TreeEntry>, String> {
    let target = path
        .filter(|p| !p.is_empty())
        .map(repo_relative)
        .transpose()?;
    let Some(root) = resolve_tree(repo, git_ref.unwrap_or("HEAD"))? else {
        return Ok(Vec::new());
    };

    let target_tree = if let Some((_, relative)) = &target {
        let entry = root.get_path(relative).map_err(git_error)?;
        repo.find_tree(entry.id()).map_err(git_error)?
    } else {
        root
    };
    let parent = target.as_ref().map_or(&[][..], |(bytes, _)| bytes);
    let mut entries: Vec<_> = target_tree
        .iter()
        .filter_map(|entry| {
            let entry_type = match entry.kind()? {
                git2::ObjectType::Blob => EntryType::Blob,
                git2::ObjectType::Tree => EntryType::Tree,
                _ => return None,
            };
            let name = entry.name_bytes();
            Some(TreeEntry {
                name: escape_invalid_utf8(name),
                path: joined_path(parent, name),
                entry_type,
            })
        })
        .collect();

    sort_tree(&mut entries);
    Ok(entries)
}

pub struct FileContent {
    pub path: String,
    pub display_path: String,
    pub content: String,
    pub size: usize,
    pub is_binary: bool,
}

// Matches the NUL check that Git and libgit2 use to pick binary diffs, so that
// file views and diffs agree.
fn is_binary(content: &[u8]) -> bool {
    const BYTES_TO_CHECK: usize = 8000;
    content.iter().take(BYTES_TO_CHECK).any(|byte| *byte == 0)
}

fn file_content(path: &[u8], content: &[u8]) -> FileContent {
    let is_binary = is_binary(content);
    FileContent {
        path: path_key(path),
        display_path: escape_invalid_utf8(path),
        content: if is_binary {
            String::new()
        } else {
            escape_invalid_utf8(content)
        },
        size: content.len(),
        is_binary,
    }
}

fn workdir(repo: &Repository) -> Result<PathBuf, String> {
    repo.workdir()
        .ok_or_else(|| "This repository has no working tree".to_owned())?
        .canonicalize()
        .map_err(|err| err.to_string())
}

fn working_path(
    repo: &Repository,
    root: &Path,
    relative: &Path,
) -> Result<Option<(PathBuf, fs::Metadata)>, String> {
    let mut path = root.to_owned();
    for part in relative.components() {
        path.push(part);
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_symlink() => {
                return Err("Previewing working-tree symlinks is not supported".to_owned());
            }
            Ok(_) => {}
            Err(err) if matches!(err.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
                return Ok(None);
            }
            Err(err) => return Err(err.to_string()),
        }
    }
    let path = path.canonicalize().map_err(|err| err.to_string())?;
    if !path.starts_with(root)
        || [repo.path(), repo.commondir()].iter().any(|admin| {
            admin
                .canonicalize()
                .is_ok_and(|admin| path.starts_with(admin))
        })
    {
        return Err("Path is outside the working tree or inside Git metadata".to_owned());
    }
    let metadata = path.symlink_metadata().map_err(|err| err.to_string())?;
    Ok(Some((path, metadata)))
}

pub fn working_tree(repo: &Repository, subpath: Option<&str>) -> Result<Vec<TreeEntry>, String> {
    let root = workdir(repo)?;
    let target = subpath
        .filter(|p| !p.is_empty())
        .map(repo_relative)
        .transpose()?;
    let (parent, relative) = target
        .as_ref()
        .map_or((&[][..], Path::new("")), |(bytes, path)| {
            (bytes.as_slice(), path.as_path())
        });
    let Some((dir, metadata)) = working_path(repo, &root, relative)? else {
        return Err("Working-tree directory no longer exists".to_owned());
    };
    if !metadata.is_dir() {
        return Err("Expected a working-tree directory".to_owned());
    }

    let admin_paths = [repo.path(), repo.commondir()].map(|p| p.canonicalize().ok());
    let mut entries = Vec::new();
    for entry in fs::read_dir(dir).map_err(|err| err.to_string())? {
        let entry = entry.map_err(|err| err.to_string())?;
        let name = entry.file_name();
        let name = name.as_encoded_bytes();
        if name.eq_ignore_ascii_case(b".git")
            || admin_paths
                .iter()
                .flatten()
                .any(|path| *path == entry.path())
        {
            continue;
        }
        let file_type = entry.file_type().map_err(|err| err.to_string())?;
        let entry_type = if file_type.is_dir() {
            EntryType::Tree
        } else if file_type.is_file() {
            EntryType::Blob
        } else {
            continue;
        };
        entries.push(TreeEntry {
            name: escape_invalid_utf8(name),
            path: joined_path(parent, name),
            entry_type,
        });
    }
    sort_tree(&mut entries);
    Ok(entries)
}

pub fn working_file(repo: &Repository, path: &str) -> Result<Option<FileContent>, String> {
    let (bytes, relative) = repo_relative(path)?;
    let root = workdir(repo)?;
    let Some((file, metadata)) = working_path(repo, &root, &relative)? else {
        return Ok(None);
    };
    if metadata.is_dir() {
        return Ok(None);
    }
    if !metadata.is_file() {
        return Err("Expected a regular working-tree file".to_owned());
    }
    let content = fs::read(file).map_err(|err| err.to_string())?;
    Ok(Some(file_content(&bytes, &content)))
}

pub fn file(
    repo: &Repository,
    path: &str,
    git_ref: Option<&str>,
) -> Result<Option<FileContent>, String> {
    let (bytes, relative) = repo_relative(path)?;
    let Some(tree) = resolve_tree(repo, git_ref.unwrap_or("HEAD"))? else {
        return Ok(None);
    };
    let entry = match tree.get_path(&relative) {
        Ok(entry) => entry,
        Err(error) if error.code() == ErrorCode::NotFound => return Ok(None),
        Err(error) => return Err(git_error(error)),
    };
    if entry.kind() != Some(git2::ObjectType::Blob) {
        return Ok(None);
    }
    let blob = repo.find_blob(entry.id()).map_err(git_error)?;
    Ok(Some(file_content(&bytes, blob.content())))
}

#[derive(Copy, Clone)]
pub enum DiffStatus {
    Added,
    Deleted,
    Modified,
    Renamed,
}

pub struct DiffFileEntry {
    pub path: String,
    pub display_path: String,
    pub old_path: Option<String>,
    pub old_display_path: Option<String>,
    pub status: DiffStatus,
    pub additions: usize,
    pub deletions: usize,
}

pub struct DiffLineInfo {
    pub origin: char,
    pub old_lineno: Option<u32>,
    pub new_lineno: Option<u32>,
    pub content: String,
}

pub struct DiffHunkInfo {
    pub header: String,
    pub old_start: u32,
    pub old_lines: u32,
    pub new_start: u32,
    pub new_lines: u32,
    pub lines: Vec<DiffLineInfo>,
}

pub struct FileDiffInfo {
    pub path: String,
    pub status: DiffStatus,
    pub is_binary: bool,
    pub hunks: Vec<DiffHunkInfo>,
}

fn resolve_commit(repo: &Repository, git_ref: &str) -> Result<Oid, String> {
    repo.revparse_single(git_ref)
        .and_then(|obj| obj.peel_to_commit())
        .map(|commit| commit.id())
        .map_err(git_error)
}

pub fn merge_base(repo: &Repository, ref1: &str, ref2: &str) -> Result<String, String> {
    repo.merge_base(resolve_commit(repo, ref1)?, resolve_commit(repo, ref2)?)
        .map(|oid| oid.to_string())
        .map_err(git_error)
}

fn delta_to_status(delta: git2::Delta) -> DiffStatus {
    match delta {
        git2::Delta::Added | git2::Delta::Untracked => DiffStatus::Added,
        git2::Delta::Deleted => DiffStatus::Deleted,
        git2::Delta::Renamed => DiffStatus::Renamed,
        _ => DiffStatus::Modified,
    }
}

fn changed_path<'a>(delta: &git2::DiffDelta<'a>) -> Option<&'a [u8]> {
    if delta.status() == git2::Delta::Deleted {
        delta.old_file().path_bytes()
    } else {
        delta
            .new_file()
            .path_bytes()
            .or_else(|| delta.old_file().path_bytes())
    }
}

fn diff_between<'a>(
    repo: &'a Repository,
    base: Option<&str>,
    head: &str,
    ignore_whitespace: bool,
) -> Result<git2::Diff<'a>, String> {
    if base == Some("__working__") {
        return Err("The base must be a Git ref or the empty tree".to_owned());
    }
    let base_tree = base
        .map(|reference| resolve_tree(repo, reference))
        .transpose()?
        .flatten();
    let mut opts = git2::DiffOptions::new();
    opts.ignore_whitespace(ignore_whitespace)
        .include_typechange(true);
    let mut diff = if head == "__working__" {
        repo.diff_tree_to_workdir_with_index(base_tree.as_ref(), Some(&mut opts))
    } else {
        let head_tree = resolve_tree(repo, head)?;
        repo.diff_tree_to_tree(base_tree.as_ref(), head_tree.as_ref(), Some(&mut opts))
    }
    .map_err(git_error)?;
    diff.find_similar(Some(git2::DiffFindOptions::new().renames(true)))
        .map_err(git_error)?;
    Ok(diff)
}

pub fn compare(
    repo: &Repository,
    base: Option<&str>,
    head: &str,
    ignore_whitespace: bool,
) -> Result<Vec<DiffFileEntry>, String> {
    let diff = diff_between(repo, base, head, ignore_whitespace)?;
    diff.deltas()
        .enumerate()
        .map(|(index, delta)| {
            let path = changed_path(&delta).ok_or_else(|| "Change has no file path".to_owned())?;
            let old = delta.old_file().path_bytes().filter(|old| *old != path);
            let (_, additions, deletions) =
                match Patch::from_diff(&diff, index).map_err(git_error)? {
                    Some(patch) => patch.line_stats().map_err(git_error)?,
                    None => (0, 0, 0),
                };
            Ok(DiffFileEntry {
                path: path_key(path),
                display_path: escape_invalid_utf8(path),
                old_path: old.map(path_key),
                old_display_path: old.map(escape_invalid_utf8),
                status: delta_to_status(delta.status()),
                additions,
                deletions,
            })
        })
        .collect()
}

pub fn diff_file(
    repo: &Repository,
    base: Option<&str>,
    head: &str,
    path: &str,
    ignore_whitespace: bool,
) -> Result<FileDiffInfo, String> {
    let (path, _) = repo_relative(path)?;
    let diff = diff_between(repo, base, head, ignore_whitespace)?;
    let (index, delta) = diff
        .deltas()
        .enumerate()
        .find(|(_, delta)| changed_path(delta) == Some(&path))
        .ok_or_else(|| "File is not changed in this comparison".to_owned())?;
    let patch = Patch::from_diff(&diff, index).map_err(git_error)?;
    let is_binary = delta.old_file().is_binary() || delta.new_file().is_binary();
    let mut hunks = Vec::new();
    if let Some(patch) = patch {
        for index in 0..patch.num_hunks() {
            let (hunk, len) = patch.hunk(index).map_err(git_error)?;
            let mut lines = Vec::with_capacity(len);
            for line in 0..len {
                let line = patch.line_in_hunk(index, line).map_err(git_error)?;
                lines.push(DiffLineInfo {
                    origin: line.origin(),
                    old_lineno: line.old_lineno(),
                    new_lineno: line.new_lineno(),
                    content: escape_invalid_utf8(line.content()),
                });
            }
            hunks.push(DiffHunkInfo {
                header: escape_invalid_utf8(hunk.header()).trim_end().to_owned(),
                old_start: hunk.old_start(),
                old_lines: hunk.old_lines(),
                new_start: hunk.new_start(),
                new_lines: hunk.new_lines(),
                lines,
            });
        }
    }
    Ok(FileDiffInfo {
        path: path_key(&path),
        status: delta_to_status(delta.status()),
        is_binary,
        hunks,
    })
}

#[derive(async_graphql::SimpleObject)]
pub struct CommitInfo {
    pub oid: String,
    pub short_id: String,
    pub message: String,
    pub author_name: String,
    pub author_email: String,
    pub author_time: i64,
    pub parent_ids: Vec<String>,
}

#[derive(Copy, Clone)]
pub enum DecorKind {
    LocalBranch,
    RemoteBranch,
    Tag,
    Head,
}

pub struct Decoration {
    pub oid: String,
    pub name: String,
    pub kind: DecorKind,
}

fn commit_info(commit: &git2::Commit) -> CommitInfo {
    let oid = commit.id().to_string();
    let author = commit.author();
    CommitInfo {
        short_id: oid[..7].to_owned(),
        oid,
        message: String::from_utf8_lossy(commit.summary_bytes().unwrap_or_default()).into_owned(),
        author_name: String::from_utf8_lossy(author.name_bytes()).into_owned(),
        author_email: String::from_utf8_lossy(author.email_bytes()).into_owned(),
        author_time: author.when().seconds(),
        parent_ids: commit.parent_ids().map(|id| id.to_string()).collect(),
    }
}

pub fn commit_log(
    repo: &Repository,
    git_ref: Option<&str>,
    skip: usize,
    limit: usize,
) -> Result<Vec<CommitInfo>, String> {
    let mut revwalk = repo.revwalk().map_err(git_error)?;
    revwalk
        .set_sorting(git2::Sort::TOPOLOGICAL | git2::Sort::TIME)
        .map_err(git_error)?;
    if let Some(r) = git_ref.filter(|r| *r != "HEAD") {
        revwalk.push(resolve_commit(repo, r)?).map_err(git_error)?;
    } else {
        match repo.head() {
            Ok(head) => revwalk
                .push(head.peel_to_commit().map_err(git_error)?.id())
                .map_err(git_error)?,
            Err(error) if is_unborn(&error) => return Ok(Vec::new()),
            Err(error) => return Err(git_error(error)),
        }
    }

    let mut commits = Vec::new();
    for (index, oid) in revwalk.enumerate() {
        let oid = oid.map_err(git_error)?;
        if index < skip {
            continue;
        }
        let commit = repo.find_commit(oid).map_err(git_error)?;
        commits.push(commit_info(&commit));
        if commits.len() == limit {
            break;
        }
    }
    Ok(commits)
}

pub fn decorations(repo: &Repository) -> Result<Vec<Decoration>, String> {
    let mut result = Vec::new();
    for reference in repo.references().map_err(git_error)? {
        let reference = reference.map_err(git_error)?;
        let name = String::from_utf8_lossy(reference.name_bytes());
        let (kind, display_name) = if let Some(rest) = name.strip_prefix("refs/heads/") {
            (DecorKind::LocalBranch, rest)
        } else if let Some(rest) = name.strip_prefix("refs/remotes/") {
            (DecorKind::RemoteBranch, rest)
        } else if let Some(rest) = name.strip_prefix("refs/tags/") {
            (DecorKind::Tag, rest)
        } else {
            continue;
        };
        if let Ok(commit) = reference.peel_to_commit() {
            result.push(Decoration {
                oid: commit.id().to_string(),
                name: display_name.to_owned(),
                kind,
            });
        }
    }
    if let Ok(head) = repo.head().and_then(|h| h.peel_to_commit()) {
        result.push(Decoration {
            oid: head.id().to_string(),
            name: "HEAD".to_owned(),
            kind: DecorKind::Head,
        });
    }
    Ok(result)
}

#[derive(async_graphql::SimpleObject)]
pub struct BlameOrigin {
    pub lines: Vec<i32>,
    pub commit: Option<CommitInfo>,
    pub patch: String,
}

fn run_git(command: &mut std::process::Command) -> Result<Vec<u8>, String> {
    let output = command
        .output()
        .map_err(|e| format!("Could not run Git: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    Ok(output.stdout)
}

/// Returns one patch per commit, in the given order, from a single Git process.
fn commit_patches(root: &Path, oids: &[&str]) -> Result<Vec<String>, String> {
    // Without a revision, `git show` would show HEAD.
    if oids.is_empty() {
        return Ok(Vec::new());
    }
    // Patches can contain any bytes, so an unpredictable marker separates them.
    let marker = format!(
        "{:016x}{:016x}",
        RandomState::new().hash_one(0),
        RandomState::new().hash_one(1)
    );
    let output = run_git(
        std::process::Command::new("git")
            .current_dir(root)
            .args([
                "show",
                &format!("--format={marker} %H"),
                "--patch",
                "--root",
                "--diff-merges=first-parent",
                "--no-color",
                "--no-ext-diff",
                "--no-textconv",
                "--no-show-signature",
            ])
            .args(oids)
            .arg("--"),
    )?;
    let mut headers = oids
        .iter()
        .map(|oid| format!("{marker} {oid}\n").into_bytes())
        .peekable();
    let mut patches: Vec<Vec<u8>> = Vec::new();
    for line in output.split_inclusive(|&byte| byte == b'\n') {
        if headers.next_if(|header| header == line).is_some() {
            patches.push(Vec::new());
        } else {
            patches
                .last_mut()
                .ok_or("Unexpected show output")?
                .extend_from_slice(line);
        }
    }
    if headers.next().is_some() {
        return Err("Missing commit patch".into());
    }
    Ok(patches
        .iter()
        // Git puts a blank line between the header and a non-empty patch.
        .map(|patch| escape_invalid_utf8(patch.strip_prefix(b"\n").unwrap_or(patch)))
        .collect())
}

pub fn blame(
    repo: &Repository,
    path: &str,
    git_ref: Option<&str>,
    start: i32,
    end: i32,
) -> Result<Vec<BlameOrigin>, String> {
    if start < 1 || end < start || end - start >= 100 {
        return Err("Select between 1 and 100 consecutive lines".into());
    }
    let (_, relative) = repo_relative(path)?;
    let working = git_ref == Some("__working__");
    let root = if working {
        workdir(repo)?
    } else {
        repo.workdir().unwrap_or(repo.path()).to_owned()
    };
    let mut command = std::process::Command::new("git");
    command
        .current_dir(&root)
        .args([
            "--literal-pathspecs",
            "blame",
            "--porcelain",
            "--no-textconv",
            "-L",
        ])
        .arg(format!("{start},{end}"));
    let file = if working {
        working_file(repo, path)?
    } else {
        let oid = resolve_commit(repo, git_ref.unwrap_or("HEAD"))?.to_string();
        command.arg(&oid);
        file(repo, path, Some(&oid))?
    }
    .ok_or("File not found at this ref")?;
    if file.is_binary || file.content.lines().nth((end - 1) as usize).is_none() {
        return Err("Select existing lines in a text file".into());
    }
    let output = run_git(command.arg("--").arg(relative))?;
    let mut origins: Vec<BlameOrigin> = Vec::new();
    let mut groups = std::collections::HashMap::<Oid, usize>::new();
    let mut records = output.split(|&byte| byte == b'\n');
    for line in start..=end {
        // Each porcelain record has a header, optional metadata and a tab-prefixed source line.
        let header = records
            .next()
            .and_then(|s| std::str::from_utf8(s).ok())
            .ok_or("Missing blame header")?;
        let mut fields = header.split_ascii_whitespace();
        let oid = Oid::from_str(fields.next().ok_or("Missing blame commit")?).map_err(git_error)?;
        if fields.nth(1).and_then(|s| s.parse().ok()) != Some(line)
            || !records.any(|s| s.starts_with(b"\t"))
        {
            return Err("Unexpected blame output".into());
        }
        if let Some(&index) = groups.get(&oid) {
            origins[index].lines.push(line);
            continue;
        }
        let mut origin = BlameOrigin {
            lines: vec![line],
            commit: None,
            patch: String::new(),
        };
        // Git uses an all-zero object ID for uncommitted lines.
        if !oid.is_zero() {
            let commit = repo.find_commit(oid).map_err(git_error)?;
            origin.commit = Some(commit_info(&commit));
        }
        groups.insert(oid, origins.len());
        origins.push(origin);
    }
    let oids: Vec<_> = origins
        .iter()
        .filter_map(|origin| Some(origin.commit.as_ref()?.oid.as_str()))
        .collect();
    let patches = commit_patches(&root, &oids)?;
    let committed = origins.iter_mut().filter(|origin| origin.commit.is_some());
    for (origin, patch) in committed.zip(patches) {
        origin.patch = patch;
    }
    Ok(origins)
}
