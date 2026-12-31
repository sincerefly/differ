import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


SCRIPT = Path(__file__).with_name("release.py").resolve()
BRANCH = "release/default"
TAG = "v1.10.0"


class ReleaseTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.repo = self.root / "work"
        self.repo.mkdir()
        self.output = self.root / "github-output"
        self.env = dict(os.environ, GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1")
        origin = self.root / "origin.git"
        self.git("init", "-q", "--bare", str(origin))
        self.git("init", "-q", "--initial-branch", BRANCH)
        self.git("config", "user.name", "Release Test")
        self.git("config", "user.email", "release-test@example.invalid")
        self.git("remote", "add", "origin", str(origin))
        self.before = self.commit('version = "1.9.0"')
        self.bump = self.commit("version = '1.10.0' # bump")
        self.git("push", "-q", "origin", BRANCH)

        # A local Git origin exercises real ancestry and tag lookups. Only the GitHub API is simulated.
        gh = self.root / "gh"
        gh.write_text(
            "#!/bin/sh\n"
            'if [ "$1 $2" != "api --paginate" ]; then\n'
            '  echo "unexpected GitHub write" >&2\n'
            "  exit 2\n"
            "fi\n"
            'if [ "$RELEASE_LOOKUP_FAIL" = 1 ]; then exit 1; fi\n'
            'printf "%s\\n" "$EXISTING_RELEASE"\n'
        )
        gh.chmod(0o755)
        self.env.update(
            PATH=f"{self.root}{os.pathsep}{self.env['PATH']}",
            DEFAULT_BRANCH=BRANCH,
            GITHUB_EVENT_NAME="push",
            GITHUB_REF=f"refs/heads/{BRANCH}",
            GITHUB_REPOSITORY="test/differ",
            GITHUB_SHA=self.bump,
            GITHUB_OUTPUT=str(self.output),
            PREVIOUS_SHA=self.before,
            RELEASE_VERSION=TAG,
            EXISTING_RELEASE="",
            RELEASE_LOOKUP_FAIL="0",
        )

    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.repo, env=self.env, text=True).strip()

    def commit(self, version_line, extra=""):
        (self.repo / "Cargo.toml").write_text(f'[package]\nname = "differ"\n{version_line}\n{extra}')
        self.git("add", "Cargo.toml")
        self.git("commit", "-qm", "Manifest change")
        return self.git("rev-parse", "HEAD")

    def release(self, *args, expected="", error=None, **env):
        self.output.write_text("")
        result = subprocess.run(
            [sys.executable, str(SCRIPT), *args], cwd=self.repo, env=self.env | env,
            capture_output=True, text=True, check=False,
        )
        if error is None:
            self.assertEqual(result.returncode, 0, result.stderr)
        else:
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(error, result.stderr)
            self.assertNotIn("unexpected GitHub write", result.stderr)
        self.assertEqual(self.output.read_text(), expected)

    def test_detects_only_explicit_increase_on_default_branch(self):
        self.release("detect", expected=f"version={TAG}\n")
        self.release("detect", GITHUB_EVENT_NAME="pull_request")
        self.release("detect", GITHUB_REF="refs/heads/master")
        self.release("detect", GITHUB_REF=f"refs/tags/{TAG}")
        self.release("detect", PREVIOUS_SHA="0" * 40)
        dependency = self.commit('version = "1.10.0"', '[dependencies.example]\nversion = "9.9.9"')
        self.release("detect", GITHUB_SHA=dependency, PREVIOUS_SHA=self.bump)
        self.release("detect", GITHUB_SHA=self.before, PREVIOUS_SHA=self.bump)

    def test_validate_default_branch_and_reject_bad_version(self):
        self.release("prepare", expected=f"commit={self.bump}\n")
        self.release("prepare", RELEASE_VERSION="v1.010.0", error="vMAJOR.MINOR.PATCH")
        self.release("prepare", RELEASE_VERSION="v1.11.0", error="does not match [package].version")
        self.release("prepare", GITHUB_REF="refs/heads/master", error="target the default branch")
        self.release("prepare", GITHUB_SHA=self.before, error="Checkout does not match")

    def test_rejects_workspace_inherited_version(self):
        inherited = self.commit("version.workspace = true", '[workspace.package]\nversion = "1.10.0"')
        self.git("push", "-q", "origin", BRANCH)
        self.release("detect", GITHUB_SHA=inherited, error="explicit [package].version")
        self.release("prepare", GITHUB_SHA=inherited, error="explicit [package].version")

    def test_validates_remote_tags_including_annotated_tags(self):
        ref = f"refs/tags/{TAG}"
        self.release("prepare", GITHUB_REF=ref, error="missing on origin")
        self.git("tag", TAG, self.before)
        self.git("push", "-q", "origin", ref)
        self.release("prepare", error="points to a different commit")
        self.git("tag", "-af", TAG, "-m", "Release", self.bump)
        self.git("push", "-qf", "origin", ref)
        tag_object = self.git("rev-parse", ref)
        self.release("prepare", GITHUB_REF=ref, GITHUB_SHA=tag_object, expected=f"commit={self.bump}\n")

    def test_rejects_tags_outside_default_branch_history(self):
        self.git("checkout", "-qb", "unmerged", self.before)
        unmerged = self.commit('version = "1.10.0"')
        self.git("tag", TAG)
        self.git("push", "-q", "origin", f"refs/tags/{TAG}")
        self.release("prepare", GITHUB_SHA=unmerged, GITHUB_REF=f"refs/tags/{TAG}", error="must be in the history")

    def test_refuses_existing_releases_or_failed_lookups(self):
        for command in (("prepare",), ("publish", "SHA256SUMS")):
            with self.subTest(command=command):
                self.release(*command, EXISTING_RELEASE=TAG, error="refusing to overwrite")
                self.release(*command, RELEASE_LOOKUP_FAIL="1", error="returned non-zero exit status")
        self.git("remote", "set-url", "origin", str(self.root / "missing.git"))
        self.release("publish", "SHA256SUMS", error="returned non-zero exit status")


if __name__ == "__main__":
    unittest.main()
