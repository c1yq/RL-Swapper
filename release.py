"""Check a build locally or publish it to GitHub, reusing a matching executable."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parent
REPO = "c1yq/RL-Swapper"
ASSET = "RL.Swapper.exe"
# Stage intentional project paths only. Local utilities and runtime data stay local.
FILES = {
    ".gitignore", "Cargo.toml", "Cargo.lock", "build.rs", "LICENSE",
    "README.md", "CONTRIBUTING.md", "CHANGELOG.md", "release.py", "publish.cmd",
    "assets/logo.png", "assets/icon.ico", "tests/test_release.py",
}


def included(path):
    return path in FILES or (
        path.startswith(("src/", "tests/")) and path.endswith(".rs")
    ) or (
        path.startswith("assets/showcase/") and path.endswith((".png", ".svg"))
    ) or (path.startswith("docs/") and path.endswith(".md"))


def run(*args, cwd=None, env=None, capture=True):
    result = subprocess.run(
        args, cwd=cwd or ROOT, env=env, check=True, encoding="utf-8",
        stdout=subprocess.PIPE if capture else None,
    )
    return result.stdout.rstrip("\r\n") if capture else None


def git(*args, env=None):
    return run("git", *args, env=env)


def gh(*args):
    return run("gh", "release", *args, "--repo", REPO)


def stable(version):
    if not re.fullmatch(r"(?:0|[1-9]\d*)(?:\.(?:0|[1-9]\d*)){2}", version):
        raise ValueError(f"Expected a stable version like 5.6.4, got {version!r}")
    return tuple(map(int, version.split(".")))


def preflight(tag, head, tree):
    if git("branch", "--show-current") != "main":
        raise RuntimeError("Publish from main.")
    urls = {f"https://github.com/{REPO}", f"git@github.com:{REPO}"}
    for options in [(), ("--push",)]:
        url = git("remote", "get-url", *options, "--all", "origin")
        if url.removesuffix(".git") not in urls:
            raise RuntimeError(f"Expected a single origin pointing to github.com/{REPO}.")

    latest = json.loads(gh("view", "--json", "tagName"))["tagName"]
    if stable(tag[1:]) <= stable(latest.removeprefix("v")):
        raise RuntimeError(f"{tag} must be newer than {latest}. Check Cargo.toml.")
    releases = json.loads(gh("list", "--limit", "100", "--json", "tagName"))
    if any(item["tagName"] == tag for item in releases):
        raise RuntimeError(f"{tag} already exists. Inspect the release or draft on GitHub.")

    ref = f"refs/tags/{tag}"
    remote = {}
    for line in git("ls-remote", "--refs", "origin", "refs/heads/main", ref).splitlines():
        sha, name = line.split()
        remote[name] = sha
    branch = remote.get("refs/heads/main")
    if not branch or git("merge-base", head, branch) != branch:
        raise RuntimeError("Update main from origin before publishing.")
    local = git("tag", "--list", tag)
    # Allow retry after an interrupted push only for precisely the same snapshot.
    if ref in remote or local:
        if (git("rev-parse", "HEAD^{tree}") != tree
                or remote.get(ref, head) != head
                or (local and git("rev-parse", ref) != head)):
            raise RuntimeError(f"{tag} points to a different snapshot. No tag will be moved.")


def snapshot(tmp, *, checkout=True, verbose=True):
    if any(os.environ.get(key) for key in ("GIT_INDEX_FILE", "GIT_DIR", "GIT_WORK_TREE")) or git("diff", "--cached", "--name-only"):
        raise RuntimeError("The Git index must be clean. Commit or unstage staged changes first.")
    head = git("rev-parse", "HEAD")
    paths = sorted(set(git("ls-files", "-m", "-d", "-o", "--exclude-standard", "-z").split("\0")) - {""})
    changes = [p for p in paths if included(p)]
    if checkout and verbose:
        for p in paths:
            print("  include  " + p if p in changes else "  skip     " + p)

    # A private index makes the check path independent of the user's staging area.
    env = dict(os.environ, GIT_INDEX_FILE=str(tmp / "index"))
    git("read-tree", head, env=env)
    if changes:
        git("-c", "core.safecrlf=false", "--literal-pathspecs", "add", "-A", "--", *changes, env=env)
    run("git", "diff", "--cached", "--check", env=env, capture=False)
    tree = git("write-tree", env=env)
    source = tmp / "source"
    if checkout:
        source.mkdir()
        git("checkout-index", "--all", f"--prefix={source.as_posix()}/", env=env)
    return head, changes, tree, source


def build_inputs(tree):
    """Include all Git paths except documentation, screenshots and release tooling."""
    excluded = {"README.md", "CONTRIBUTING.md", "CHANGELOG.md", "release.py",
                "publish.cmd", "tests/test_release.py"}
    inputs = hashlib.sha256()
    for entry in git("ls-tree", "-r", "-z", tree).split("\0"):
        if entry:
            path = entry.split("\t", 1)[1]
            if path not in excluded and not path.startswith(("docs/", "assets/showcase/")):
                inputs.update((entry + "\0").encode("utf-8"))
    return inputs.hexdigest()


def build(source, tmp):
    target = ROOT / "target"
    temp = tmp / "temp"
    temp.mkdir()
    env = dict(os.environ, CARGO_TARGET_DIR=str(target), TEMP=str(temp), TMP=str(temp),
               RL_SWAPPER_HUB_OVERRIDE=str(tmp / "hub"))
    print("Testing the release workflow against a local Git repository...", flush=True)
    run(sys.executable, "-B", "-m", "unittest", "discover", "-s", "tests",
        "-p", "test_release.py", cwd=source, env=env, capture=False)
    print("Checking all Rust targets and running library and desktop tests...", flush=True)
    run("cargo", "check", "--locked", "--all-targets", cwd=source, env=env, capture=False)
    run("cargo", "test", "--locked", "--lib", "--bin", "RL_Swapper", "--quiet",
        cwd=source, env=env, capture=False)
    print("Building the Windows release...", flush=True)
    messages = run("cargo", "build", "--locked", "--release", "--bin", "RL_Swapper",
                   "--message-format=json-render-diagnostics", cwd=source, env=env)
    # Cargo reports the executable path even when a custom target triple is configured.
    artifacts = [m["executable"] for m in map(json.loads, messages.splitlines())
                 if m.get("executable") and m["target"]["name"] == "RL_Swapper"]
    if len(artifacts) != 1 or not artifacts[0].endswith(".exe"):
        raise RuntimeError("Expected one Windows RL_Swapper executable.")
    return Path(artifacts[0])


def package(source, tmp, version, tree, *, reuse=False):
    folder = ROOT / "target" / "dist" / f"v{version}"
    folder.mkdir(parents=True, exist_ok=True)
    exe = folder / ASSET
    record = folder / "build.json"
    inputs = build_inputs(tree)
    previous = {}
    if reuse and record.is_file() and exe.is_file():
        try:
            previous = json.loads(record.read_text(encoding="utf-8"))
        except ValueError:
            pass
    if previous and previous == {"inputs": inputs, "sha256": digest(exe)}:
        print(f"Using verified {ASSET} v{version}. Skipping the build.", flush=True)
        sha = previous["sha256"]
    else:
        if reuse:
            print("No matching package. Building this version first.", flush=True)
        binary = build(source, tmp)
        sha = digest(binary)
        shutil.copyfile(binary, exe)
        if digest(exe) != sha:
            raise RuntimeError("The packaged executable differs from the build.")
        record.write_text(json.dumps({"inputs": inputs, "sha256": sha}), encoding="utf-8")
    checksum = folder / (ASSET + ".sha256")
    checksum.write_text(f"{sha}  {ASSET}\n", encoding="ascii", newline="\n")
    changelog = (source / "CHANGELOG.md").read_text(encoding="utf-8")
    section = re.search(rf"^## {re.escape(version)}\s*$\n(.*?)(?=^## |\Z)", changelog, re.M | re.S)
    notes = folder / "notes.md"
    summary = section[1].strip() if section else f"RL Swapper v{version} for Windows."
    notes.write_text(f"{summary}\n\nDownload **{ASSET}** below. Close RL Swapper before replacing an older copy.\n", encoding="utf-8")
    return exe, checksum, notes


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def publish(tag, head, changes, tree, exe, checksum, notes):
    preflight(tag, head, tree)
    with tempfile.TemporaryDirectory(prefix="rl-verify-") as work:
        current, paths, latest_tree, _ = snapshot(Path(work), checkout=False)
    if (head, changes, tree) != (current, paths, latest_tree):
        raise RuntimeError("Source changed during the build. Review and retry.")
    if checksum.read_text(encoding="ascii") != f"{digest(exe)}  {ASSET}\n":
        raise RuntimeError("The executable or its checksum changed. Review and retry.")
    if tree != git("rev-parse", "HEAD^{tree}"):
        git("-c", "core.safecrlf=false", "--literal-pathspecs", "add", "-A", "--", *changes)
        if git("write-tree") != tree:
            raise RuntimeError("Files changed while building. Review the staged files before retrying.")
        git("commit", "-m", f"Release RL Swapper {tag}")
    if git("rev-parse", "HEAD^{tree}") != tree:
        raise RuntimeError("The commit differs from the tested tree. Nothing pushed.")
    commit = git("rev-parse", "HEAD")
    if not git("tag", "--list", tag):
        git("tag", tag, commit)
    if git("rev-parse", f"refs/tags/{tag}^{{commit}}") != commit:
        raise RuntimeError(f"Local tag {tag} changed. Nothing pushed.")
    git("push", "--atomic", "origin", f"{commit}:refs/heads/main", f"refs/tags/{tag}")
    print(f"Creating a draft for {tag} and verifying both uploads...", flush=True)
    gh("create", tag, str(exe), str(checksum), "--draft", "--verify-tag",
       "--title", f"RL Swapper {tag}", "--notes-file", str(notes))
    draft = json.loads(gh("view", tag, "--json", "isDraft,assets"))
    assets = {asset["name"]: asset for asset in draft["assets"]}
    if not draft["isDraft"] or set(assets) != {ASSET, checksum.name}:
        raise RuntimeError("Unexpected draft or assets. Inspect the release on GitHub.")
    for path in (exe, checksum):
        asset = assets[path.name]
        if (asset["size"] != path.stat().st_size or asset["state"] != "uploaded"
                or asset.get("digest") != "sha256:" + digest(path)):
            raise RuntimeError(f"Could not verify {path.name}. The release remains a draft.")
    gh("edit", tag, "--draft=false", "--latest")
    print(f"Published https://github.com/{REPO}/releases/tag/{tag}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["check", "publish"], nargs="?", default="check")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="rl-release-") as work:
        tmp = Path(work)
        publishing = args.mode == "publish"
        head, changes, tree, source = snapshot(tmp, verbose=not publishing)
        version = tomllib.loads((source / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
        stable(version)
        tag = f"v{version}"
        if publishing:
            print(f"Checking main and GitHub for RL Swapper {tag}...", flush=True)
            preflight(tag, head, tree)
        else:
            print(f"\nRL Swapper {tag} | check | tree {tree}", flush=True)
        files = package(source, tmp, version, tree, reuse=publishing)
        if publishing:
            publish(tag, head, changes, tree, *files)
        else:
            print(f"Built {files[0]}\nSHA-256 {digest(files[0])}", flush=True)
            print("Local check complete. No commit, tag, push or GitHub release.")


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(f"Release stopped. {error}")
