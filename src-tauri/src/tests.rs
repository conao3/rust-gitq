use super::{build_schema, graphql};
use git2::{Oid, Repository, Signature};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};
use tauri::{
    WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets},
    webview::InvokeRequest,
};

static NEXT_FIXTURE: AtomicUsize = AtomicUsize::new(0);

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-fixtures");
        fs::create_dir_all(&base).unwrap();
        loop {
            let n = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
            let path = base.join(format!("repo-{}-{n}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => panic!("could not create fixture: {error}"),
            }
        }
    }

    fn repo(&self) -> Repository {
        Repository::init(&self.0).unwrap()
    }

    fn path(&self) -> &str {
        self.0.to_str().unwrap()
    }

    fn write(&self, name: impl AsRef<Path>, value: &[u8]) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, value).unwrap();
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn commit(repo: &Repository, updates: &[(&Path, bool)], message: &str) -> Oid {
    let mut index = repo.index().unwrap();
    for &(name, add) in updates {
        if add {
            index.add_path(name).unwrap();
        } else {
            index.remove_path(name).unwrap();
        }
    }
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let parent = repo.head().ok().and_then(|head| head.peel_to_commit().ok());
    let parents: Vec<_> = parent.iter().collect();
    let author = Signature::new(
        "Fixture Author",
        "author@example.invalid",
        &git2::Time::new(1_700_000_000, 0),
    )
    .unwrap();
    repo.commit(Some("HEAD"), &author, &author, message, &tree, &parents)
        .unwrap()
}

fn with_ipc(test: impl FnOnce(&WebviewWindow<MockRuntime>)) {
    let app = mock_builder()
        .manage(build_schema())
        .invoke_handler(tauri::generate_handler![graphql])
        .build(mock_context(noop_assets()))
        .unwrap();
    let window = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    test(&window);
}

fn invoke(
    window: &WebviewWindow<MockRuntime>,
    query: &str,
    variables: Option<String>,
) -> Result<Value, Value> {
    let response = get_ipc_response(
        window,
        InvokeRequest {
            cmd: "graphql".to_owned(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: if cfg!(any(windows, target_os = "android")) {
                "http://tauri.localhost"
            } else {
                "tauri://localhost"
            }
            .parse()
            .unwrap(),
            body: InvokeBody::Json(json!({ "query": query, "variables": variables })),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_owned(),
        },
    )?;
    Ok(serde_json::from_str(&response.deserialize::<String>().unwrap()).unwrap())
}

fn query(window: &WebviewWindow<MockRuntime>, request: &str, vars: Value) -> Value {
    invoke(window, request, Some(vars.to_string())).unwrap()
}

fn successful(response: &Value) -> &Value {
    assert!(response.get("errors").is_none(), "{response}");
    &response["data"]["repository"]
}

#[test]
fn ipc_scopes_repositories_and_distinguishes_empty_missing_and_invalid_requests() {
    let empty = Fixture::new();
    let _empty = empty.repo();
    let populated = Fixture::new();
    let repo = populated.repo();
    populated.write("one.txt", b"one\n");
    commit(&repo, &[(Path::new("one.txt"), true)], "First commit");
    with_ipc(|window| {
        const BROWSE: &str = r#"query($repo: String!) {
            repository(path: $repo) {
                currentBranch
                tree { name }
                log(ref: "HEAD") { commits { message } hasMore }
                file(path: "absent.txt") { content }
            }
        }"#;
        let response = query(window, BROWSE, json!({ "repo": populated.path() }));
        assert_eq!(
            successful(&response)["tree"],
            json!([{ "name": "one.txt" }])
        );
        assert_eq!(successful(&response)["file"], Value::Null);
        let response = query(window, BROWSE, json!({ "repo": empty.path() }));
        assert_eq!(successful(&response)["currentBranch"], "HEAD");
        assert_eq!(successful(&response)["tree"], json!([]));
        assert_eq!(
            successful(&response)["log"],
            json!({"commits": [], "hasMore": false})
        );
        let response = query(window, BROWSE, json!({ "repo": populated.path() }));
        assert_eq!(
            successful(&response)["log"]["commits"][0]["message"],
            "First commit"
        );
        for variables in ["{}", "[]", "broken JSON", "null"] {
            let result = invoke(window, "{ homePath }", Some(variables.to_owned()));
            if variables == "{}" {
                assert!(result.is_ok());
            } else {
                assert!(result.is_err(), "{result:?}");
            }
        }
        let bad_ref = query(
            window,
            r#"query($repo: String!) {
            repository(path: $repo) { file(path: "one.txt", ref: "refs/heads/nonexistent") { content } }
        }"#,
            json!({"repo": populated.path()}),
        );
        assert!(bad_ref["errors"].is_array(), "{bad_ref}");
    });
}

#[test]
fn ipc_diffs_initial_commit_binary_rename_and_literal_paths() {
    let fixture = Fixture::new();
    let repo = fixture.repo();
    fixture.write("old.txt", b"rename this file\n");
    fixture.write("data.bin", b"\0\x01\x02");
    fixture.write("a[1].txt", b"literal\n");
    fixture.write("a1.txt", b"other\n");
    let first = commit(
        &repo,
        &[
            (Path::new("old.txt"), true),
            (Path::new("data.bin"), true),
            (Path::new("a[1].txt"), true),
            (Path::new("a1.txt"), true),
        ],
        "Initial",
    );
    fs::rename(fixture.0.join("old.txt"), fixture.0.join("new.txt")).unwrap();
    fixture.write("a[1].txt", b"literal addition\n");
    fixture.write("a1.txt", b"unrelated addition\n");
    let second = commit(
        &repo,
        &[
            (Path::new("old.txt"), false),
            (Path::new("new.txt"), true),
            (Path::new("a[1].txt"), true),
            (Path::new("a1.txt"), true),
        ],
        "Modify",
    );
    with_ipc(|window| {
        const DIFF: &str = r#"query($repo: String!, $base: String, $head: String!, $path: String!) {
            repository(path: $repo) {
                diff(base: $base, head: $head) { path status oldPath additions deletions }
                diffFile(base: $base, head: $head, path: $path) {
                    isBinary hunks { lines { content } }
                }
            }
        }"#;
        let response = query(
            window,
            DIFF,
            json!({ "repo": fixture.path(), "head": first.to_string(), "path": "data.bin" }),
        );
        let data = successful(&response);
        assert_eq!(data["diff"].as_array().unwrap().len(), 4);
        assert_eq!(data["diffFile"], json!({ "isBinary": true, "hunks": [] }));
        let binary = data["diff"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["path"] == "data.bin")
            .unwrap();
        assert_eq!(binary["additions"], 0);

        let response = query(
            window,
            DIFF,
            json!({
                "repo": fixture.path(), "base": first.to_string(), "head": second.to_string(), "path": "a[1].txt",
            }),
        );
        let data = successful(&response);
        assert!(data["diff"].as_array().unwrap().iter().any(|entry| {
            entry["status"] == "RENAMED"
                && entry["oldPath"] == "old.txt"
                && entry["path"] == "new.txt"
        }));
        let lines = &data["diffFile"]["hunks"][0]["lines"];
        assert_eq!(
            lines,
            &json!([{ "content": "literal\n" }, { "content": "literal addition\n" }])
        );
    });
}

#[test]
fn ipc_log_peels_tags_validates_paging_and_marks_detached_head() {
    let fixture = Fixture::new();
    let repo = fixture.repo();
    fixture.write("a", b"first\n");
    let first = commit(&repo, &[(Path::new("a"), true)], "First");
    fixture.write("a", b"second\n");
    let second = commit(&repo, &[(Path::new("a"), true)], "Second");
    let object = repo.find_object(second, None).unwrap();
    let author = Signature::now("Fixture Author", "author@example.invalid").unwrap();
    repo.tag("release", &object, &author, "Annotated tag", false)
        .unwrap();
    repo.set_head_detached(second).unwrap();
    with_ipc(|window| {
        const LOG: &str = r#"query($repo: String!, $skip: Int!, $limit: Int!) {
            repository(path: $repo) {
                log(ref: "refs/tags/release", skip: $skip, limit: $limit) {
                    hasMore commits { oid decorations { kind } }
                }
            }
        }"#;
        let response = query(
            window,
            LOG,
            json!({"repo": fixture.path(), "skip": 0, "limit": 1}),
        );
        let data = successful(&response);
        assert_eq!(data["log"]["hasMore"], true);
        let commit = &data["log"]["commits"][0];
        assert_eq!(commit["oid"], second.to_string());
        assert!(
            commit["decorations"]
                .as_array()
                .unwrap()
                .iter()
                .any(|d| d["kind"] == "HEAD")
        );
        let response = query(
            window,
            LOG,
            json!({"repo": fixture.path(), "skip": 1, "limit": 1}),
        );
        let data = successful(&response);
        assert_eq!(data["log"]["hasMore"], false);
        assert_eq!(data["log"]["commits"][0]["oid"], first.to_string());
        for (skip, limit) in [(-1, 1), (0, 0), (0, 201)] {
            let response = query(
                window,
                LOG,
                json!({"repo": fixture.path(), "skip": skip, "limit": limit}),
            );
            assert!(response["errors"].is_array(), "{response}");
        }
    });
}

#[test]
fn ipc_browses_bare_repositories_and_compares_tracked_working_changes() {
    let bare = Fixture::new();
    let _repo = Repository::init_bare(&bare.0).unwrap();
    let working = Fixture::new();
    let repo = working.repo();
    working.write(".gitignore", b"scratch/\n");
    working.write("tracked.txt", b"before\n");
    commit(
        &repo,
        &[
            (Path::new(".gitignore"), true),
            (Path::new("tracked.txt"), true),
        ],
        "First",
    );
    working.write("tracked.txt", b"after\n");
    working.write("untracked.txt", b"not staged\n");

    with_ipc(|window| {
        const WORKING: &str = r#"query($repo: String!) {
            repository(path: $repo) {
                hasWorkingTree
                tree(ref: "__working__") { name }
                diff(base: "HEAD", head: "__working__") { path status additions deletions }
            }
        }"#;
        let response = query(window, WORKING, json!({"repo": working.path()}));
        let data = successful(&response);
        assert_eq!(data["hasWorkingTree"], true);
        assert_eq!(data["tree"][0]["name"], ".gitignore");
        assert_eq!(
            data["diff"],
            json!([{"path":"tracked.txt","status":"MODIFIED","additions":1,"deletions":1}])
        );
        let response = query(
            window,
            r#"query($repo: String!) {
            repository(path: $repo) { hasWorkingTree tree { path } }
        }"#,
            json!({"repo": bare.path()}),
        );
        assert_eq!(
            successful(&response),
            &json!({ "hasWorkingTree": false, "tree": [] })
        );
    });
}

#[cfg(unix)]
#[test]
fn ipc_round_trips_non_utf8_paths_and_restricts_working_tree_previews() {
    use std::os::unix::{ffi::OsStrExt, fs::symlink};
    let fixture = Fixture::new();
    let repo = fixture.repo();
    let raw = Path::new(std::ffi::OsStr::from_bytes(b"example-\xff.txt"));
    let other = Path::new("example-�.txt");
    fixture.write(raw, b"raw path\n");
    fixture.write(other, b"utf8 path\n");
    fixture.write(".gitignore", b"fixture\n");
    symlink(".git", fixture.0.join("metadata-link")).unwrap();
    commit(&repo, &[(raw, true), (other, true)], "File names");
    with_ipc(|window| {
        const TREE: &str = r#"query($repo: String!, $ref: String) {
            repository(path: $repo) { tree(ref: $ref) { path name } }
        }"#;
        const FILE: &str = r#"query($repo: String!, $path: String!, $ref: String) {
            repository(path: $repo) { file(path: $path, ref: $ref) { content } }
        }"#;
        for reference in ["HEAD", "__working__"] {
            let response = query(
                window,
                TREE,
                json!({"repo": fixture.path(), "ref": reference}),
            );
            let entries = successful(&response)["tree"].as_array().unwrap();
            assert!(
                entries
                    .iter()
                    .all(|e| e["name"] != ".git" && e["name"] != "metadata-link")
            );
            let raw = entries
                .iter()
                .find(|e| e["name"] == "example-\\xff.txt")
                .unwrap();
            let response = query(
                window,
                FILE,
                json!({"repo": fixture.path(), "path": raw["path"], "ref": reference}),
            );
            assert_eq!(successful(&response)["file"]["content"], "raw path\n");
        }
        for path in [".git/HEAD", "metadata-link/HEAD", "./ignored"] {
            let response = query(
                window,
                FILE,
                json!({"repo": fixture.path(), "path": path, "ref": "__working__"}),
            );
            assert!(response["errors"].is_array(), "{response}");
        }
    });
}

const FILE_CONTENT: &str = r#"query($repo: String!, $path: String!, $ref: String) {
    repository(path: $repo) { file(path: $path, ref: $ref) { content isBinary size } }
}"#;

const FILE_DIFF: &str = r#"query($repo: String!, $base: String, $head: String!, $path: String!) {
    repository(path: $repo) {
        diff(base: $base, head: $head) { path displayPath oldPath status additions deletions }
        diffFile(base: $base, head: $head, path: $path) {
            isBinary hunks { lines { origin content } }
        }
    }
}"#;

#[test]
fn ipc_classifies_binary_content_like_git_in_every_view() {
    let mut late_nul = b"text line\n".repeat(900);
    late_nul.extend(b"\0\n");
    let mut nul_at_limit = vec![b'a'; 8000];
    nul_at_limit.push(0);
    let mut nul_before_limit = vec![b'a'; 7999];
    nul_before_limit.push(0);
    let cases: [(&str, &[u8], bool); 6] = [
        ("fields.log", b"8=FIX\x0135=A\x01\n", false),
        ("late-nul.txt", &late_nul, false),
        ("nul-at-limit.txt", &nul_at_limit, false),
        ("nul-before-limit.bin", &nul_before_limit, true),
        ("nul.bin", b"\0\x01\x02", true),
        ("empty.txt", b"", false),
    ];
    let fixture = Fixture::new();
    let repo = fixture.repo();
    for (name, content, _) in &cases {
        fixture.write(name, content);
    }
    let updates: Vec<_> = cases.iter().map(|c| (Path::new(c.0), true)).collect();
    commit(&repo, &updates, "Content kinds");
    with_ipc(|window| {
        let mut mismatches = Vec::new();
        for (name, content, binary) in &cases {
            let response = query(
                window,
                FILE_DIFF,
                json!({"repo": fixture.path(), "head": "HEAD", "path": name}),
            );
            assert_eq!(
                successful(&response)["diffFile"]["isBinary"],
                *binary,
                "diff of {name}"
            );
            for reference in ["HEAD", "__working__"] {
                let response = query(
                    window,
                    FILE_CONTENT,
                    json!({"repo": fixture.path(), "path": name, "ref": reference}),
                );
                let file = &successful(&response)["file"];
                assert_eq!(file["size"], content.len());
                if file["isBinary"] != *binary {
                    mismatches.push(format!("{name} at {reference}"));
                }
            }
        }
        assert!(mismatches.is_empty(), "{mismatches:?}");
    });
}

#[test]
fn ipc_keeps_non_utf8_content_changes_visible() {
    let fixture = Fixture::new();
    let repo = fixture.repo();
    fixture.write("latin1.txt", b"caf\xe9 \xe6\x97\xa5\n");
    let first = commit(&repo, &[(Path::new("latin1.txt"), true)], "Before");
    fixture.write("latin1.txt", b"caf\xe8 \xe6\x97\xa5\n");
    let second = commit(&repo, &[(Path::new("latin1.txt"), true)], "After");
    with_ipc(|window| {
        for (reference, expected) in [
            (first.to_string(), "caf\\xe9 日\n"),
            (second.to_string(), "caf\\xe8 日\n"),
            ("__working__".to_owned(), "caf\\xe8 日\n"),
        ] {
            let response = query(
                window,
                FILE_CONTENT,
                json!({"repo": fixture.path(), "path": "latin1.txt", "ref": reference}),
            );
            assert_eq!(successful(&response)["file"]["content"], expected);
        }
        let response = query(
            window,
            FILE_DIFF,
            json!({
                "repo": fixture.path(), "base": first.to_string(),
                "head": second.to_string(), "path": "latin1.txt",
            }),
        );
        assert_eq!(
            successful(&response)["diffFile"]["hunks"][0]["lines"],
            json!([
                {"origin": "-", "content": "caf\\xe9 日\n"},
                {"origin": "+", "content": "caf\\xe8 日\n"},
            ])
        );
    });
}

#[test]
fn ipc_rejects_malformed_raw_path_keys() {
    let fixture = Fixture::new();
    let repo = fixture.repo();
    fixture.write("\u{f}", b"control name\n");
    commit(&repo, &[(Path::new("\u{f}"), true)], "Control name");
    with_ipc(|window| {
        for key in ["\0gitq:+f", "\0gitq:f", "\0gitq:zz", "\0gitq:", "\0other"] {
            let response = query(
                window,
                FILE_CONTENT,
                json!({"repo": fixture.path(), "path": key, "ref": "HEAD"}),
            );
            assert!(response["errors"].is_array(), "{key:?}: {response}");
        }
    });
}

#[cfg(unix)]
#[test]
fn ipc_diffs_renamed_non_utf8_paths() {
    use std::os::unix::ffi::OsStrExt;
    let fixture = Fixture::new();
    let repo = fixture.repo();
    let old = Path::new(std::ffi::OsStr::from_bytes(b"dir-\xfe/old.txt"));
    let new = Path::new(std::ffi::OsStr::from_bytes(b"dir-\xfe/new.txt"));
    fixture.write(old, b"one\ntwo\nthree\nfour\n");
    let first = commit(&repo, &[(old, true)], "Before");
    fs::rename(fixture.0.join(old), fixture.0.join(new)).unwrap();
    fixture.write(new, b"one\ntwo\nthree\nfour\nfive\n");
    let second = commit(&repo, &[(old, false), (new, true)], "Rename");
    with_ipc(|window| {
        let key = "\0gitq:6469722dfe2f6e65772e747874";
        let response = query(
            window,
            FILE_DIFF,
            json!({
                "repo": fixture.path(), "base": first.to_string(),
                "head": second.to_string(), "path": key,
            }),
        );
        let data = successful(&response);
        assert_eq!(
            data["diff"],
            json!([{
                "path": key, "displayPath": "dir-\\xfe/new.txt",
                "oldPath": "\0gitq:6469722dfe2f6f6c642e747874",
                "status": "RENAMED", "additions": 1, "deletions": 0,
            }])
        );
        let lines = data["diffFile"]["hunks"][0]["lines"].as_array().unwrap();
        assert_eq!(
            lines.last().unwrap(),
            &json!({"origin": "+", "content": "five\n"})
        );
    });
}

#[test]
fn ipc_resolves_branch_names_literally() {
    let fixture = Fixture::new();
    let repo = fixture.repo();
    fixture.write("a", b"first\n");
    let first = commit(&repo, &[(Path::new("a"), true)], "First");
    fixture.write("a", b"second\n");
    commit(&repo, &[(Path::new("a"), true)], "Second");
    let target = repo.find_commit(first).unwrap();
    let names = [
        "@",
        "$(touch);'\"&|",
        "100%",
        "__working__",
        "v1-g1234567",
        "日本語",
    ];
    for name in names {
        repo.reference(&format!("refs/heads/{name}"), target.id(), false, "")
            .unwrap();
    }
    with_ipc(|window| {
        let response = query(
            window,
            "query($repo: String!) { repository(path: $repo) { branches { name reference } } }",
            json!({"repo": fixture.path()}),
        );
        let branches = successful(&response)["branches"].as_array().unwrap();
        for name in names {
            let branch = branches.iter().find(|b| b["name"] == name).unwrap();
            let response = query(
                window,
                r#"query($repo: String!, $ref: String!) { repository(path: $repo) {
                    file(path: "a", ref: $ref) { content }
                    log(ref: $ref) { commits { oid } }
                    mergeBase(ref1: $ref, ref2: "HEAD")
                    diff(base: $ref, head: "HEAD") { path }
                } }"#,
                json!({"repo": fixture.path(), "ref": branch["reference"]}),
            );
            assert_eq!(
                successful(&response),
                &json!({
                    "file": {"content": "first\n"},
                    "log": {"commits": [{"oid": first.to_string()}]},
                    "mergeBase": first.to_string(),
                    "diff": [{"path": "a"}],
                }),
                "{name}"
            );
        }
    });
}

#[test]
fn blame_groups_selected_lines_and_includes_the_entire_commit_patch() {
    let fixture = Fixture::new();
    let repo = fixture.repo();
    let path = Path::new("-file name");
    fixture.write(path, b"one\ntwo\nthree");
    let first = commit(&repo, &[(path, true)], "Root");
    fixture.write(path, b"one\nchanged\nthree");
    fixture.write("other", b"also changed\n");
    let second = commit(&repo, &[(path, true), (Path::new("other"), true)], "Update");
    fixture.write(path, b"local\nchanged\nthree");
    with_ipc(|window| {
        let response = query(
            window,
            r#"query($repo: String!, $first: String!) {
          repository(path: $repo) {
            blame(path: "-file name", start: 1, end: 3) {
              lines commit { oid message authorName authorEmail authorTime parentIds } patch
            }
            historical: blame(path: "-file name", ref: $first, start: 2, end: 2) { lines commit { oid } }
            working: blame(path: "-file name", ref: "__working__", start: 1, end: 2) { lines commit { oid } patch }
          }
        }"#,
            json!({"repo":fixture.path(), "first":first.to_string()}),
        );
        let result = successful(&response);
        let origins = result["blame"].as_array().unwrap();
        assert_eq!(origins.len(), 2);
        assert_eq!(origins[0]["lines"], json!([1, 3]));
        assert_eq!(origins[0]["commit"]["oid"], first.to_string());
        assert!(origins[0]["patch"].as_str().unwrap().contains("+two"));
        assert_eq!(origins[1]["lines"], json!([2]));
        assert_eq!(
            origins[1]["commit"],
            json!({
              "oid":second.to_string(), "message":"Update", "authorName":"Fixture Author",
              "authorEmail":"author@example.invalid", "authorTime":1700000000, "parentIds":[first.to_string()]
            })
        );
        let patch = origins[1]["patch"].as_str().unwrap();
        assert!(patch.contains("-two\n+changed") && patch.contains("+also changed"));
        assert_eq!(
            result["historical"],
            json!([{"lines":[2],"commit":{"oid":first.to_string()}}])
        );
        assert_eq!(
            result["working"][0],
            json!({"lines":[1],"commit":null,"patch":""})
        );
        assert_eq!(result["working"][1]["commit"]["oid"], second.to_string());
    });
}

#[test]
fn blame_rejects_invalid_ranges_paths_revisions_and_binary_files() {
    use crate::git::blame;
    let fixture = Fixture::new();
    let repo = fixture.repo();
    fixture.write("text", b"line\n");
    fixture.write("binary", b"x\0y");
    commit(
        &repo,
        &[(Path::new("text"), true), (Path::new("binary"), true)],
        "Files",
    );
    for (start, end) in [(0, 1), (-1, 1), (2, 1), (1, 2), (1, 101), (1, i32::MAX)] {
        assert!(blame(&repo, "text", None, start, end).is_err());
    }
    for name in ["missing", "binary", "../text", ".git/config", "/text"] {
        assert!(blame(&repo, name, None, 1, 1).is_err());
    }
    assert!(blame(&repo, "text", Some("--help"), 1, 1).is_err());
}

#[cfg(unix)]
#[test]
fn blame_follows_renames_and_preserves_invalid_bytes_in_patches() {
    use std::os::unix::ffi::OsStrExt;
    let fixture = Fixture::new();
    let repo = fixture.repo();
    let old = Path::new("old");
    let new = Path::new(std::ffi::OsStr::from_bytes(b"new-\xff"));
    fixture.write(old, b"\tvalue\xfe\n");
    let first = commit(&repo, &[(old, true)], "Create");
    fs::rename(fixture.0.join(old), fixture.0.join(new)).unwrap();
    commit(&repo, &[(old, false), (new, true)], "Rename");
    let origins = crate::git::blame(&repo, "\0gitq:6e65772dff", None, 1, 1).unwrap();
    assert_eq!(origins[0].commit.as_ref().unwrap().oid, first.to_string());
    assert!(origins[0].patch.contains("+\tvalue\\xfe"));
}

#[test]
fn blame_pairs_each_commit_with_its_own_patch() {
    let fixture = Fixture::new();
    let repo = fixture.repo();
    let text = Path::new("text");
    let data = Path::new("data");
    fixture.write(".gitattributes", b"data diff\n");
    fixture.write(text, b"root\ntwo\nthree\nfour\n");
    fixture.write(data, b"plain\n");
    commit(
        &repo,
        &[
            (Path::new(".gitattributes"), true),
            (text, true),
            (data, true),
        ],
        "Root",
    );
    fixture.write(text, b"root\nnul\nthree\nfour\n");
    fixture.write(data, b"a\0b\0\n\0\n");
    let nul = commit(&repo, &[(text, true), (data, true)], "NUL");
    fixture.write(text, b"root\nnul\ninvalid\nfour\n");
    fixture.write(data, b"\xff\xfe no newline");
    let invalid = commit(&repo, &[(text, true), (data, true)], "Invalid UTF-8");
    fixture.write(text, b"root\nnul\ninvalid\nmerge\n");
    let mut index = repo.index().unwrap();
    index.add_path(text).unwrap();
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let parents = [invalid, nul].map(|oid| repo.find_commit(oid).unwrap());
    let author = parents[0].author();
    repo.commit(
        Some("HEAD"),
        &author,
        &author,
        "Merge",
        &tree,
        &[&parents[0], &parents[1]],
    )
    .unwrap();

    let origins = crate::git::blame(&repo, "text", None, 1, 4).unwrap();
    assert_eq!(origins.len(), 4);
    for (origin, message) in origins
        .iter()
        .zip(["Root", "NUL", "Invalid UTF-8", "Merge"])
    {
        let commit = origin.commit.as_ref().unwrap();
        assert_eq!(commit.message, message);
        let output = std::process::Command::new("git")
            .current_dir(&fixture.0)
            .args([
                "show",
                "--format=",
                "--root",
                "--diff-merges=first-parent",
                "--no-color",
                &commit.oid,
            ])
            .output()
            .unwrap();
        assert!(output.status.success());
        let expected: String = output
            .stdout
            .utf8_chunks()
            .flat_map(|chunk| {
                let invalid = chunk.invalid().iter().map(|byte| format!("\\x{byte:02x}"));
                std::iter::once(chunk.valid().to_owned()).chain(invalid)
            })
            .collect();
        assert_eq!(origin.patch, expected, "{message}");
    }
    assert!(origins[1].patch.contains("+a\0b\0\n+\0\n"));
    assert!(
        origins[2]
            .patch
            .contains("+\\xff\\xfe no newline\n\\ No newline")
    );
    assert!(origins[3].patch.contains("-four\n+merge"));
}
