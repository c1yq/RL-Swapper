# Releasing RL Swapper

Run this from the project's `main` branch on Windows when you're ready to publish.

```powershell
.\publish.cmd
```

The command **commits release files, pushes main and the version tag, and publishes a public GitHub release**. It includes local commits that haven't reached `origin/main` yet.

The launcher runs `python release.py publish`. It uploads your checked Windows executable directly when the app files and executable checksum match the saved build. Documentation and screenshot edits go into the release without recompiling. If a matching package is unavailable, the same command runs the checks and builds it first.

## Setup

Use Python 3.11 or later, Git, Rust with Cargo, the Windows build tools and the GitHub CLI (`gh`). Sign in with `gh auth login` using an account that can push to [c1yq/RL-Swapper](https://github.com/c1yq/RL-Swapper) and publish its releases. Both the fetch and push URL of `origin` must point to that repository.

- Set the **package version** in [Cargo.toml](../Cargo.toml) to the next stable version and run `cargo check` to update `Cargo.lock` when the version changes. The script uses that version verbatim and adds the `v` tag prefix.
- Add a matching heading such as `## 5.6.4` to [CHANGELOG.md](../CHANGELOG.md). The text up to the next version becomes the release notes. Without a matching heading, the script uses a short download message.
- Leave the Git staging area empty. The script takes the current commit plus changes to the Rust sources and tests, project metadata, icon and logo, release tooling, Markdown documentation and showcase images. The precise list is in [release.py](../release.py). The local check prints the files it includes and skips. Explicitly commit any additional required inputs before running it.

## Local rehearsal

```powershell
python release.py check
```

With no argument the script also runs this local check. It uses a temporary Git index and a clean copy of the proposed release tree. It runs the release tests with a disposable local Git remote, checks all Rust targets with the locked dependencies, runs the library and desktop unit tests, then builds the optimized Windows binary. It leaves the project's Git history, staging area and GitHub releases alone.

Look under `target\dist\v<version>\` for `RL.Swapper.exe`, `RL.Swapper.exe.sha256` and `notes.md`. The local `build.json` records the build inputs and executable checksum. Only the executable and checksum become GitHub release assets. The script refreshes the release notes from the current changelog each time.

## Publishing and recovery

The script compares the files with the tested tree, commits any changes, then pushes the commit and tag together. It uploads the portable executable and checksum to a draft. It checks the names, sizes, upload state and SHA-256 digests of both assets before marking the release as latest.

If a step fails, read the last error before retrying.

- **Before the push**, resolve any working tree or build errors. If a local release commit or tag already exists, inspect it first.
- **After the push**, the commit and tag stay on GitHub. If there's no draft yet, you can rerun the same command with the same commit and clean release tree. The script refuses to move a conflicting tag.
- **If a draft exists**, inspect it on [GitHub Releases](https://github.com/c1yq/RL-Swapper/releases). Check the tag and both assets against your local files before publishing it manually. To rebuild an incomplete upload, discard only the incomplete draft and retry with the same tree. The script never overwrites an existing release or draft.
