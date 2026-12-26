<p align="center"><img src="docs/assets/banner.png" alt="gitq: Desktop app to browse local Git repositories with a GitHub-like UI" width="880"></p>

<p align="center"><strong>Desktop app to browse local Git repositories with a GitHub-like UI</strong></p>

<p align="center"><a href="https://github.com/conao3/rust-gitq/actions/workflows/ci.yml"><img src="https://github.com/conao3/rust-gitq/actions/workflows/ci.yml/badge.svg?branch=master" alt="CI"></a> <a href="https://github.com/conao3/rust-gitq/stargazers"><img src="https://img.shields.io/github/stars/conao3/rust-gitq?style=flat" alt="GitHub stars"></a></p>

<p align="center"><a href="#features">Features</a> | <a href="#getting-started">Getting Started</a> | <a href="#development">Development</a> | <a href="#license">License</a></p>

<h1>gitq</h1>

A modern [cgit](https://git.zx2c4.com/cgit/about/) — browse local git repositories with a GitHub-like UI.

gitq is a desktop application that lets you discover and explore your local git repositories through a clean, modern interface inspired by GitHub. Think of it as cgit rebuilt for the desktop era: launch the app, navigate your filesystem to find repositories, and instantly get a familiar code browsing experience.

## Features

- **Filesystem navigator** — Browse your filesystem starting from `$HOME`, with git repositories automatically detected and highlighted
- **Repository view** — GitHub-like UI with file tree and file viewer once you open a repository
- **File tree** — Expandable/collapsible directory tree, sorted directories-first
- **File viewer** — View file contents with line numbers
- **Branch switching** — Switch between HEAD, local or remote branches, and the working tree without checking anything out
- **Binary detection**: Files with a NUL byte in their first 8000 bytes are identified as binary instead of displayed as text, as in Git diffs
- **Non-UTF-8 content**: Bytes that are not valid UTF-8 are shown as `\xNN` in file names, files, and diffs
- **Changed-file filtering** — Narrow History and Compare by current or previous file path

### Find the commit that introduced a line

In a file or on either side of a split diff, place the cursor on a line or select up to 100 consecutive lines. Click **Blame** or choose **Show originating commit diff** from the editor context menu. Use split view to select deleted lines.

The dialog shows the author and the full patch across all files, relative to the first parent for merge commits. If several commits contributed to the selection, use the line list to switch between them. Uncommitted changes have no patch. Click **Back** or press Escape to return to the same editor position.

## Screens

The screenshots in this section also show made-up demo repositories.

### Filesystem navigator

![Directory list with git repositories highlighted](images/repositories.png)

Directories that are git repositories are marked with a `repo` badge. Click one to open it.

### History

![Commit graph with the diff of the selected commit](images/history.png)

The History tab shows the commit graph with branches and tags. Select a commit to see its changed files and diff. The initial commit is compared against an empty tree.

### Compare

![Diff between the main branch and the working tree](images/compare.png)

The Compare tab shows the changes between two refs, including the working tree, as a unified or split diff. The changed-file filter is case-insensitive and also matches old paths when a file was renamed.

## Architecture

```
Frontend (React + Tailwind)          Backend (Rust + Tauri 2)
┌──────────────────────┐            ┌──────────────────────┐
│                      │  invoke()  │ #[tauri::command]     │
│  graphql() helper    │ ────────>  │ fn graphql(query)     │
│                      │            │   → async-graphql     │
│  React components    │   JSON     │   → git2 (libgit2)    │
│                      │ <────────  │                       │
└──────────────────────┘            └──────────────────────┘
```

- Single `invoke("graphql")` command relays all queries to the async-graphql backend
- Repository operations powered by [git2](https://github.com/rust-lang/git2-rs) (libgit2 bindings)
- Built-in filesystem navigator discovers git repositories without OS dialogs

## Prerequisites

- [Nix](https://nixos.org/) with flakes enabled (provides all build dependencies)
- Or manually: Rust, Node.js, pnpm, and on Linux the system libraries installed by [the CI workflow](.github/workflows/ci.yml)
- Git on the runtime `PATH` for `git blame` and `git show`
- Network access to `cdn.jsdelivr.net` at run time, from which the file and diff viewers load Monaco Editor

## Getting Started

```sh
make install   # install frontend dependencies
make dev       # launch in development mode
```

![gitq showing the file tree and a Rust source file of a repository](images/browse.png)

Screenshots show made-up demo repositories in the built-in dark theme.

## Development

```sh
make dev       # run with hot-reload
make dev-web   # run frontend only (in browser)
make build     # production build
make fmt       # format with treefmt (via nix)
make clean     # remove build artifacts
pnpm test      # test frontend helpers
(cd src-tauri && cargo test) # test the GraphQL IPC command with synthetic Git repositories
```

## License

Apache-2.0
