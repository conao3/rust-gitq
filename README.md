<p align="center"><img src="docs/assets/banner.png" alt="gitq: Desktop app to browse local Git repositories with a GitHub-like UI" width="880"></p>
<p align="center"><strong>Desktop app to browse local Git repositories with a GitHub-like UI</strong></p>
<p align="center"><a href="https://github.com/conao3/rust-gitq/actions/workflows/ci.yml"><img src="https://github.com/conao3/rust-gitq/actions/workflows/ci.yml/badge.svg?branch=master" alt="CI"></a> <a href="https://github.com/conao3/rust-gitq/stargazers"><img src="https://img.shields.io/github/stars/conao3/rust-gitq?style=flat" alt="GitHub stars"></a></p>
<p align="center"><a href="#quick-start">Quick Start</a> | <a href="#features">Features</a> | <a href="#development">Development</a> | <a href="#license">License</a></p>
<h1>gitq</h1>

Inspecting branches, diffs, and line blame across local Git repositories often means switching between terminal pagers and hosted web UIs. `gitq` is a Tauri 2 desktop application ("modern cgit") that browses local repositories in a GitHub-like interface powered by `async-graphql` and `git2` (`libgit2`) over a single `invoke("graphql")` Tauri command.

## Quick Start

`gitq` is built from source. Ensure `git` is available on your `PATH` (used for `git blame` and `git show`) and that the app can reach `cdn.jsdelivr.net` for Monaco Editor assets.

```bash
make install
make dev
```

## Screenshots

<p align="center"><img src="images/repositories.png" alt="Repository list view" width="880"></p>
<p align="center"><img src="images/browse.png" alt="File tree and viewer" width="880"></p>
<p align="center"><img src="images/history.png" alt="Commit history view" width="880"></p>
<p align="center"><img src="images/compare.png" alt="Branch and commit compare view" width="880"></p>

## Features

- **Filesystem navigator**: starts at `$HOME` and highlights directories containing Git repositories.
- **Repository browser**: directories-first file tree and line-numbered file viewer.
- **Ref switching without checkout**: switch between `HEAD`, local branches, remote branches, and the working tree while leaving your working copy untouched.
- **Safe file rendering**: detects binary files by checking for NUL bytes in the first 8000 bytes and renders non-UTF-8 bytes as `\xNN`.
- **History and Compare**: filter changed files across commits and branches.
- **Line blame and originating diff**: run Blame and "Show originating commit diff" for a single line or up to 100 consecutive lines (merge commits are diffed relative to the first parent).

## Development

Common targets:

```bash
make dev-web   # Run frontend dev server
make build     # Build desktop bundle
make fmt       # Format sources
make clean     # Remove build artifacts
```

Run tests:

```bash
pnpm test
(cd src-tauri && cargo test)
```

## License

Licensed under the [Apache-2.0](LICENSE) license.
