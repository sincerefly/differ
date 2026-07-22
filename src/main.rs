use std::path::{Path, PathBuf};
use std::process;
use std::time;

use colored::*;
use differ::diff;
use differ::scan;
use differ::util::{normalize_dir_path, validate_directory};
use differ::{Config, DiffEntry, HashAlgorithm, Result, scan_with_entries};

fn print_usage(program: &str) {
    println!(
        "Usage: {program} <dirx> <diry> [--hash <md5|xxhash>] [--output-dir <dir>] [--output-zip <file>] [--info-file <file>]"
    );
    println!();
    println!("Arguments:");
    println!("  <dirx>              Base directory (old version)");
    println!("  <diry>              Target directory (new version)");
    println!("  --hash <algorithm>  Hash algorithm: md5 or xxhash (default: xxhash)");
    println!("  --output-dir <dir>  Temporary package directory (default: __package)");
    println!("  --output-zip <file> Output zip file (default: package.zip)");
    println!("  --info-file <file>  Output metadata file (default: info.json)");
    println!();
    println!("Examples:");
    println!("  {program} test01 test02");
    println!("  {program} test01 test02 --hash md5");
    println!("  {program} test01 test02 --hash xxhash");
}

fn parse_config(args: &[String]) -> Result<Config> {
    if args.len() < 3 {
        print_usage(&args[0]);
        process::exit(1);
    }

    let mut config = Config {
        dirx: normalize_dir_path(&args[1]),
        diry: normalize_dir_path(&args[2]),
        ..Config::default()
    };

    let mut index = 3;
    while index < args.len() {
        match args[index].as_str() {
            "--hash" => {
                let value = args.get(index + 1).ok_or_else(|| {
                    differ::DifferError::InvalidPath("--hash requires a value".to_string())
                })?;
                config.algorithm = HashAlgorithm::parse(value).ok_or_else(|| {
                    differ::DifferError::InvalidPath(format!("invalid hash algorithm: {value}"))
                })?;
                index += 2;
            }
            "--output-dir" => {
                let value = args.get(index + 1).ok_or_else(|| {
                    differ::DifferError::InvalidPath("--output-dir requires a value".to_string())
                })?;
                config.output_dir = PathBuf::from(value);
                index += 2;
            }
            "--output-zip" => {
                let value = args.get(index + 1).ok_or_else(|| {
                    differ::DifferError::InvalidPath("--output-zip requires a value".to_string())
                })?;
                config.output_zip = PathBuf::from(value);
                index += 2;
            }
            "--info-file" => {
                let value = args.get(index + 1).ok_or_else(|| {
                    differ::DifferError::InvalidPath("--info-file requires a value".to_string())
                })?;
                config.info_file = PathBuf::from(value);
                index += 2;
            }
            unknown => {
                return Err(differ::DifferError::InvalidPath(format!(
                    "unknown argument: {unknown}"
                )));
            }
        }
    }

    Ok(config)
}

fn print_scan(base_dir: &Path, algorithm: HashAlgorithm) -> Result<()> {
    for entry in scan_with_entries(base_dir, algorithm)? {
        if entry.is_dir {
            println!(
                " {}                                  {}",
                "DIR".green(),
                entry.full_path
            );
        } else if let Some(hash) = entry.hash {
            println!("{} {} {}", "FILE".green(), hash, entry.full_path);
        }
    }
    Ok(())
}

fn print_diff(entries: &[DiffEntry]) {
    for entry in entries {
        match entry {
            DiffEntry::NewDir(path) => println!(" {} {}", "d".green(), path),
            DiffEntry::NewFile { hash, path } => {
                println!(" {} {} {}", "+".green(), hash, path);
            }
            DiffEntry::UpdatedFile { hash, path } => {
                println!(" {} {} {}", "u".yellow(), hash, path);
            }
        }
    }
}

fn print_collect(diff_paths: &[String], base_diry: &Path, outer_dir: &Path) {
    println!("\n> Collect\n");
    for relative_path in diff_paths {
        let output_path = outer_dir.join(relative_path);
        let source_path = base_diry.join(relative_path);
        if source_path.is_dir() {
            println!(" {} {}", "create".green(), output_path.display());
        } else {
            if let Some(parent) = output_path.parent()
                && !parent.exists()
            {
                println!(" {} {}", "create".green(), parent.display());
            }
            println!("   {} {}", "copy".green(), output_path.display());
        }
    }
}

fn print_package_created(outer_dir: &Path, outer_zip: &Path) {
    println!("\n> Create Package\n");
    if outer_dir.is_dir() {
        for entry in walkdir::WalkDir::new(outer_dir)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            let path = entry.path();
            if path.is_file()
                && let Ok(name) = path.strip_prefix(outer_dir)
            {
                println!(
                    " {} {} {} {}",
                    "adding".green(),
                    path.display(),
                    "as".green(),
                    name.to_string_lossy()
                );
            }
        }
    }
    println!(
        "   {} {} written to {}",
        "done".green(),
        outer_dir.display(),
        outer_zip.display()
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let started_at = time::SystemTime::now();

    let config = match parse_config(&args) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("{} {error}", "Error:".red());
            process::exit(1);
        }
    };

    if let Err(error) = validate_directory(&config.dirx) {
        eprintln!("{} {error}", "Error:".red());
        process::exit(1);
    }
    if let Err(error) = validate_directory(&config.diry) {
        eprintln!("{} {error}", "Error:".red());
        process::exit(1);
    }

    println!(
        "Generate update package from {} -> {}",
        config.dirx.display(),
        config.diry.display()
    );
    println!("Hash algorithm: {}\n", config.algorithm.name().yellow());

    if let Err(error) = print_scan(&config.dirx, config.algorithm) {
        eprintln!("{} {error}", "Error:".red());
        process::exit(1);
    }
    if let Err(error) = print_scan(&config.diry, config.algorithm) {
        eprintln!("{} {error}", "Error:".red());
        process::exit(1);
    }

    let dirx_info = match scan::scan_directory(&config.dirx, config.algorithm) {
        Ok(info) => info,
        Err(error) => {
            eprintln!("{} {error}", "Error:".red());
            process::exit(1);
        }
    };
    let diry_info = match scan::scan_directory(&config.diry, config.algorithm) {
        Ok(info) => info,
        Err(error) => {
            eprintln!("{} {error}", "Error:".red());
            process::exit(1);
        }
    };

    println!("\n> Diff Info\n");
    let diff_entries = diff::diff_directory(&dirx_info, &diry_info);
    if diff_entries.is_empty() {
        println!("{}", "diry has no update from dirx, maybe same".green());
        println!(
            "\ntime spend: {:?}",
            started_at.elapsed().unwrap_or_default()
        );
        return;
    }

    print_diff(&diff_entries);
    let diff_paths = diff::diff_paths(&diff_entries);
    print_collect(&diff_paths, &config.diry, &config.output_dir);

    if let Err(error) = diff::collect_diff(&diff_paths, &config.diry, &config.output_dir) {
        eprintln!("{} {error}", "Error:".red());
        process::exit(1);
    }

    if let Err(error) = diff::create_package(
        &config.output_dir,
        &config.output_zip,
        zip::CompressionMethod::Deflated,
    ) {
        eprintln!("{} {error}", "Error:".red());
        process::exit(1);
    }

    print_package_created(&config.output_dir, &config.output_zip);

    if let Err(error) = std::fs::remove_dir_all(&config.output_dir) {
        eprintln!("{} {error}", "Error:".red());
        process::exit(1);
    }

    if let Err(error) =
        diff::create_info_file(&config.output_zip, &config.info_file, config.algorithm)
    {
        eprintln!("{} {error}", "Error:".red());
        process::exit(1);
    }

    println!(
        "\ntime spend: {:?}",
        started_at.elapsed().unwrap_or_default()
    );
    println!("{}", "Success!".green().bold());
}
