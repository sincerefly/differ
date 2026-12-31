use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use colored::Colorize;
use differ::{Config, DiffEntry, HashAlgorithm, run};

const USAGE: &str = "Usage: differ <old-dir> <new-dir> [OPTIONS]

Options:
  --hash <md5|xxhash>   Hash algorithm (default: xxhash)
  --output-dir <dir>    Temporary directory, must not exist (default: __package)
  --output-zip <file>   Output archive (default: package.zip)
  --info-file <file>    Output metadata (default: info.json)
  -h, --help            Show usage
  -V, --version         Show version";

fn parse_config(mut args: impl Iterator<Item = OsString>) -> Result<Config, String> {
    let (Some(dirx), Some(diry)) = (args.next(), args.next()) else {
        return Err("expected <old-dir> and <new-dir>".into());
    };
    let mut config = Config {
        dirx: dirx.into(),
        diry: diry.into(),
        ..Config::default()
    };

    while let Some(flag) = args.next() {
        let flag = flag.to_string_lossy();
        let mut value = || {
            args.next()
                .filter(|value| !value.as_encoded_bytes().starts_with(b"--"))
                .ok_or_else(|| format!("{flag} requires a value"))
        };
        match flag.as_ref() {
            "--hash" => {
                let value = value()?;
                config.algorithm =
                    value
                        .to_str()
                        .and_then(HashAlgorithm::parse)
                        .ok_or_else(|| {
                            format!("invalid hash algorithm: {}", value.to_string_lossy())
                        })?;
            }
            "--output-dir" => config.output_dir = PathBuf::from(value()?),
            "--output-zip" => config.output_zip = PathBuf::from(value()?),
            "--info-file" => config.info_file = PathBuf::from(value()?),
            _ => return Err(format!("unknown argument: {flag}")),
        }
    }
    Ok(config)
}

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1).peekable();
    match args.peek().and_then(|arg| arg.to_str()) {
        Some("-h" | "--help") => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Some("-V" | "--version") => {
            println!("differ {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        _ => {}
    }

    let config = match parse_config(args) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("{} {error}\n\n{USAGE}", "Error:".red());
            return ExitCode::FAILURE;
        }
    };

    let started = Instant::now();
    match run(&config) {
        Ok(Some(package)) => {
            for entry in package.diff_entries {
                match entry {
                    DiffEntry::NewDir(path) => println!(" {} {path}", "d".green()),
                    DiffEntry::NewFile { hash, path } => println!(" {} {hash} {path}", "+".green()),
                    DiffEntry::UpdatedFile { hash, path } => {
                        println!(" {} {hash} {path}", "u".yellow())
                    }
                }
            }
            println!(
                "Wrote {} and {} in {:?}",
                package.package_zip.display(),
                package.info_file.display(),
                started.elapsed()
            );
        }
        Ok(None) => println!("No additions or updates"),
        Err(error) => {
            eprintln!("{} {error}", "Error:".red());
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
