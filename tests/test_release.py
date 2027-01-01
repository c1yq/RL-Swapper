"""Exercise the release flow against disposable repositories. No network or real tags."""
from contextlib import redirect_stdout
import io
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import release


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        self.enterContext(redirect_stdout(io.StringIO()))
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.tmp = Path(work.name)
        self.root = self.tmp / "checkout"
        self.root.mkdir()
        self.origin = self.tmp / "origin.git"
        self.enterContext(patch.object(release, "ROOT", self.root))
        self.enterContext(patch.dict(os.environ, {
            "GIT_ALLOW_PROTOCOL": "file", "GIT_CONFIG_GLOBAL": os.devnull,
            "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_COUNT": "0",
        }))
        self.gh = self.enterContext(patch.object(release, "gh", side_effect=self.fake_gh))
        git = release.git
        git("init", "--quiet", "-b", "main")
        git("config", "user.email", "test@example.invalid")
        git("config", "user.name", "Release test")
        git("config", "core.autocrlf", "true")
        git("init", "--quiet", "--bare", "-b", "main", str(self.origin))
        git("remote", "add", "origin", str(self.origin))
        (self.root / "README.md").write_text("original\n")
        git("add", "README.md")
        git("commit", "-qm", "initial")
        git("push", "--quiet", "origin", "main")
        self.base = git("rev-parse", "HEAD")
        (self.root / "README.md").write_text("changes\n")
        (self.root / "src").mkdir()
        (self.root / "src/new.rs").write_text("fn main() {}\n")
        (self.root / "local.py").write_text("private\n")
        self.exe = self.tmp / release.ASSET
        self.exe.write_bytes(b"test executable")
        self.checksum = self.tmp / (release.ASSET + ".sha256")
        self.checksum.write_text(f"{release.digest(self.exe)}  {release.ASSET}\n")
        self.notes = self.tmp / "notes.md"
        self.notes.write_text("Test notes")
        self.corrupt = False
        self.existing = []

        def local_git(*args, **kwargs):
            if args[:2] == ("remote", "get-url"):
                return f"https://github.com/{release.REPO}.git"
            if args[0] == "push":
                return git("push", "--quiet", *args[1:], **kwargs)
            return git(*args, **kwargs)

        self.enterContext(patch.object(release, "git", side_effect=local_git))

    def fake_gh(self, action, *args):
        if action == "list":
            return json.dumps(self.existing)
        if action == "view" and args[-1] == "tagName":
            return '{"tagName":"v1.9.9"}'
        if action == "view":
            return json.dumps({"isDraft": True, "assets": [
                {"name": file.name, "size": file.stat().st_size, "state": "uploaded",
                 "digest": "sha256:" + ("wrong" if self.corrupt else release.digest(file))}
                for file in (self.exe, self.checksum)
            ]})
        self.assertIn(action, ("create", "edit"))

    def prepare(self):
        head, paths, tree, source = release.snapshot(self.tmp)
        self.assertEqual(paths, ["README.md", "src/new.rs"])
        self.assertFalse((source / "local.py").exists())
        self.assertTrue((source / "src/new.rs").exists())
        self.assertEqual(release.git("diff", "--cached", "--name-only"), "")
        return "v1.10.0", head, paths, tree, self.exe, self.checksum, self.notes

    def test_release_pushes_exact_tested_tree_and_verifies_draft(self):
        args = self.prepare()
        release.publish(*args)
        remote = release.git("ls-remote", "--refs", "origin")
        commit = release.git("rev-parse", "HEAD")
        self.assertIn(f"{commit}\trefs/heads/main", remote)
        self.assertIn(f"{commit}\trefs/tags/v1.10.0", remote)
        self.assertEqual(release.git("rev-parse", "HEAD^{tree}"), args[3])
        self.assertEqual(release.git("status", "--porcelain"), "?? local.py")
        self.gh.assert_any_call("create", args[0], str(self.exe), str(self.checksum),
                                 "--draft", "--verify-tag", "--title", "RL Swapper v1.10.0",
                                 "--notes-file", str(self.notes))
        self.gh.assert_called_with("edit", args[0], "--draft=false", "--latest")

    def test_rejects_staged_files(self):
        release.git("add", "local.py")
        with self.assertRaisesRegex(RuntimeError, "index"):
            release.snapshot(self.tmp)
        self.assertEqual(release.git("diff", "--cached", "--name-only"), "local.py")

    def test_refuses_mid_build_edits_without_staging(self):
        args = self.prepare()
        (self.root / "src/new.rs").write_text("changed\n")
        with self.assertRaisesRegex(RuntimeError, "Source changed"):
            release.publish(*args)
        self.assertEqual(release.git("rev-parse", "HEAD"), self.base)
        self.assertEqual(release.git("diff", "--cached", "--name-only"), "")

    def test_rejects_old_versions_and_existing_drafts(self):
        args = self.prepare()
        with self.assertRaisesRegex(RuntimeError, "newer"):
            release.preflight("v1.9.9", args[1], args[3])
        self.existing = [{"tagName": args[0]}]
        with self.assertRaisesRegex(RuntimeError, "already exists"):
            release.publish(*args)
        self.assertEqual(release.git("rev-parse", "HEAD"), self.base)

    def test_corrupt_upload_stays_a_draft(self):
        self.corrupt = True
        with self.assertRaisesRegex(RuntimeError, "remains a draft"):
            release.publish(*self.prepare())
        self.assertNotIn("edit", [call.args[0] for call in self.gh.call_args_list])

    def test_artifact_change_stops_before_commit(self):
        args = self.prepare()
        self.exe.write_bytes(b"modified")
        with self.assertRaisesRegex(RuntimeError, "checksum changed"):
            release.publish(*args)
        self.assertEqual(release.git("rev-parse", "HEAD"), self.base)

    def test_retry_after_push_only_allows_the_same_tree(self):
        args = self.prepare()
        release.publish(*args)
        head = release.git("rev-parse", "HEAD")
        release.preflight(args[0], head, args[3])
        with self.assertRaisesRegex(RuntimeError, "different snapshot"):
            release.preflight(args[0], head, release.git("rev-parse", "HEAD~1^{tree}"))

    def test_publish_reuses_checked_exe_with_new_docs_and_notes(self):
        (self.root / "Cargo.toml").write_text('[package]\nversion = "1.10.0"\n')
        notes = self.root / "CHANGELOG.md"
        notes.write_text("## 1.10.0\n\nOriginal notes\n")
        with patch.object(release, "build", return_value=self.exe) as build:
            with patch("sys.argv", ["release.py", "check"]):
                release.main()
            build.assert_called_once()
            folder = self.root / "target/dist/v1.10.0"
            self.exe = folder / release.ASSET
            self.checksum = folder / (release.ASSET + ".sha256")
            notes.write_text("## 1.10.0\n\nUpdated notes\n")
            (self.root / "README.md").write_text("New FAQ\n")
            (self.root / "publish.cmd").write_text("@echo off\n")
            with patch("sys.argv", ["release.py", "publish"]):
                release.main()
            build.assert_called_once()
            self.assertIn("Updated notes", (folder / "notes.md").read_text(encoding="utf-8"))
            self.assertEqual(release.git("show", "v1.10.0:README.md"), "New FAQ")
            self.assertIn("publish.cmd", release.git("ls-tree", "--name-only", "HEAD"))
            self.gh.assert_called_with("edit", "v1.10.0", "--draft=false", "--latest")

    def test_publish_rebuilds_after_code_or_executable_changes(self):
        (self.root / "CHANGELOG.md").write_text("## 1.10.0\n\nNotes\n")
        with patch.object(release, "build", return_value=self.exe) as build:
            for attempt in range(3):
                with tempfile.TemporaryDirectory() as work:
                    tmp = Path(work)
                    _, _, tree, source = release.snapshot(tmp)
                    exe, _, _ = release.package(source, tmp, "1.10.0", tree, reuse=True)
                    self.assertEqual(build.call_count, attempt + 1)
                    self.assertEqual(exe.read_bytes(), self.exe.read_bytes())
                    if attempt == 0:
                        (self.root / "src/new.rs").write_text("fn main() { return; }\n")
                    elif attempt == 1:
                        exe.write_bytes(b"unexpected replacement")
