# Differ

![differ](./differ.jpg)

Differ compares two directories and packages additions and changes as `package.zip` and `info.json`. It does not encode deletions. Identical inputs produce no package.

## Usage

```sh
cargo run -- test01 test02
cargo run -- test01 test02 --hash md5
```

| Option | Default | Description |
| --- | --- | --- |
| `--hash <md5\|xxhash>` | `xxhash` | Archive and file comparison hash |
| `--output-dir <dir>` | `__package` | Temporary staging directory; must not already exist |
| `--output-zip <file>` | `package.zip` | Archive path |
| `--info-file <file>` | `info.json` | Metadata path |

Archive and metadata paths must be distinct and outside the staging directory. ZIP entries use relative paths and include newly added empty directories. Symbolic links and other non-regular entries inside input directories are not supported.

`info.json` contains the archive's `hash`, `hash_algorithm` (`xxhash64` or `md5`), and byte `size`.

## Development and releases

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets --all-features
```

To publish a release, increase `[package].version` in `Cargo.toml`, run `cargo update --workspace` to refresh `Cargo.lock`, and commit both files. After the version bump lands on the default branch and CI passes, Actions publishes the matching `vMAJOR.MINOR.PATCH` GitHub Release with Linux and macOS binaries for x86_64 and arm64, plus `SHA256SUMS`.

For a manual release, dispatch the workflow from the default branch with the version in that branch's `Cargo.toml`, for example `gh workflow run release.yml --ref master -f version=v0.2.1`. A matching tag on a commit in the default branch's history can also trigger a release. Existing releases are never overwritten.
