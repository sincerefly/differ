#!/usr/bin/env python3
import os
from pathlib import Path
import re
import subprocess
import sys
import tomllib


VERSION = re.compile(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)")


def run(*args: str) -> str:
    return subprocess.check_output(args, text=True).strip()


def output(name: str, value: str) -> None:
    with Path(os.environ["GITHUB_OUTPUT"]).open("a", encoding="utf-8") as stream:
        print(f"{name}={value}", file=stream)


def package_version(commit: str) -> str:
    manifest = tomllib.loads(run("git", "show", f"{commit}:Cargo.toml"))
    version = manifest.get("package", {}).get("version")
    if not isinstance(version, str):
        raise ValueError(f"Cargo.toml at {commit} must set an explicit [package].version string.")
    return version


def version_number(version: str) -> tuple[int, ...]:
    if not VERSION.fullmatch(version):
        raise ValueError(f"Expected a MAJOR.MINOR.PATCH package version, got {version!r}.")
    return tuple(map(int, version.split(".")))


def detect() -> None:
    default_ref = f"refs/heads/{os.environ['DEFAULT_BRANCH']}"
    if os.environ["GITHUB_EVENT_NAME"] != "push" or os.environ["GITHUB_REF"] != default_ref:
        return

    before = os.environ["PREVIOUS_SHA"]
    if not before.strip("0"):  # A newly created branch has no prior package version.
        return
    previous = package_version(before)
    version = package_version(os.environ["GITHUB_SHA"])
    if version != previous and version_number(version) > version_number(previous):
        output("version", f"v{version}")


def has_remote_tag(tag: str, commit: str) -> bool:
    ref = f"refs/tags/{tag}"
    peeled = f"{ref}^{{}}"
    listing = run("git", "ls-remote", "--tags", "origin", ref, peeled)
    refs = {name: sha for sha, name in (line.split() for line in listing.splitlines())}
    if ref not in refs:
        return False
    if refs.get(peeled, refs[ref]) != commit:
        raise ValueError(f"Tag {tag} points to a different commit; refusing to overwrite it.")
    return True


def validate_target(tag: str) -> tuple[str, bool]:
    if not tag.startswith("v") or not VERSION.fullmatch(tag[1:]):
        raise ValueError("Release version must be vMAJOR.MINOR.PATCH.")
    branch = os.environ["DEFAULT_BRANCH"]
    ref = os.environ["GITHUB_REF"]
    tag_ref = f"refs/tags/{tag}"
    if ref not in (f"refs/heads/{branch}", tag_ref):
        raise ValueError(f"Release must target the default branch ({branch}) or the matching tag ({tag}).")

    sha = os.environ["GITHUB_SHA"]
    commit = run("git", "rev-parse", "--verify", "--end-of-options", f"{sha}^{{commit}}")
    if run("git", "rev-parse", "HEAD") != commit:
        raise ValueError("Checkout does not match the triggering commit.")
    ancestry = subprocess.run(
        ["git", "merge-base", "--is-ancestor", commit, f"refs/remotes/origin/{branch}"],
        check=False,
    )
    if ancestry.returncode == 1:
        raise ValueError(f"Release commit must be in the history of the default branch ({branch}).")
    ancestry.check_returncode()

    version = package_version(commit)
    if tag != f"v{version}":
        raise ValueError(f"Release version {tag} does not match [package].version ({version}).")
    tag_exists = has_remote_tag(tag, commit)
    if ref == tag_ref and not tag_exists:
        raise ValueError(f"Release tag {tag} is missing on origin.")
    return commit, tag_exists


def release_must_not_exist(repository: str, tag: str) -> None:
    # Listing also finds drafts visible to the token, and API failures are not treated as absence.
    tags = run("gh", "api", "--paginate", f"repos/{repository}/releases?per_page=100", "--jq", ".[].tag_name")
    if tag in tags.splitlines():
        raise ValueError(f"Release {tag} already exists; refusing to overwrite it.")


def main() -> None:
    match sys.argv[1:]:
        case ["detect"]:
            detect()
        case ["prepare"] | ["publish", *_]:
            tag = os.environ["RELEASE_VERSION"]
            commit, tag_exists = validate_target(tag)
            repository = os.environ["GITHUB_REPOSITORY"]
            release_must_not_exist(repository, tag)
            if sys.argv[1] == "prepare":
                output("commit", commit)
            else:
                if not tag_exists:
                    run("gh", "api", "--method", "POST", f"repos/{repository}/git/refs", "-f", f"ref=refs/tags/{tag}", "-f", f"sha={commit}")
                    if not has_remote_tag(tag, commit):
                        raise ValueError(f"Created tag {tag} could not be verified.")
                subprocess.run(
                    ["gh", "release", "create", tag, *sys.argv[2:], "--repo", repository, "--verify-tag", "--generate-notes"],
                    check=True,
                )
        case _:
            raise ValueError("Usage: release.py detect | prepare | publish ASSET...")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, subprocess.CalledProcessError) as err:
        sys.exit(str(err))
