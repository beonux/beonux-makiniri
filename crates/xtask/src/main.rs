// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The makiniri repository gate.
//!
//! `cargo xtask ci` runs every check CI runs, in one place, so CI and a
//! contributor's machine cannot disagree (`~/Code/AGENTS.md` section 2).
//! Every decision is a pure function in a tested module; this file only
//! runs the tools, which is why it is the one file the coverage rule
//! exempts (`coverage::EXEMPT`).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod bench;
mod checks;
mod coverage;
mod markdown;
mod perf;
mod perf_run;
mod readme;
mod sbom;
mod walk;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

const USAGE: &str = "usage: cargo xtask <ci|shared|source|swift|standards|coverage|bench|perf|sbom|parity>
  ci         every gate: Rust, coverage, speed, sources, Swift, licences
  shared     all of these that need no Mac
  source     the source checks only (fast, no build)
  swift      Swift tests, instrumented (every file at 100%), and lint
  standards  fail when a newer standards release exists (network)
  coverage   Rust tests, instrumented; every file at 100%
  bench      the engine budget, on a release build
  perf       real apps against .perf-budgets, on this Mac only (moves
             your windows and puts them back; PERF_APPS, PERF_ROUNDS)
  sbom       write the SPDX bill of materials to target/sbom/
  parity     write docs/PARITY.md from the action registry";

fn main() -> ExitCode {
    let root = repo_root();
    let task = std::env::args().nth(1).unwrap_or_default();
    match dispatch(&root, task.as_str()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("xtask: {message}");
            ExitCode::FAILURE
        }
    }
}

fn dispatch(root: &Path, task: &str) -> Result<(), String> {
    match task {
        "ci" => ci(root),
        "shared" => shared(root),
        "source" => source(root),
        "swift" => swift(root),
        "standards" => standards(root),
        "coverage" => rust_coverage(root),
        _ => dispatch_aux(root, task),
    }
}

fn dispatch_aux(root: &Path, task: &str) -> Result<(), String> {
    match task {
        "bench" => run_bench(root),
        "bench-run" => bench_run(),
        "perf" => perf_gate(root),
        "sbom" => write_sbom(root),
        "parity" => std::fs::write(root.join("docs/PARITY.md"), makiniri_layout::actions::parity())
            .map_err(|e| format!("docs/PARITY.md: {e}")),
        _ => Err(USAGE.to_owned()),
    }
}

fn run_bench(root: &Path) -> Result<(), String> {
    let args = [
        "run",
        "--quiet",
        "--release",
        "--locked",
        "-p",
        "xtask",
        "--",
        "bench-run",
    ];
    run(root, "cargo", &args)
}

fn repo_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest
        .ancestors()
        .nth(2)
        .map_or_else(|| manifest.clone(), Path::to_path_buf)
}

fn ci(root: &Path) -> Result<(), String> {
    shared(root)?;
    swift(root)?;
    println!("xtask ci: all gates passed");
    Ok(())
}

/// The gates that any computer can run.
fn shared(root: &Path) -> Result<(), String> {
    run(root, "cargo", &["fmt", "--all", "--check"])?;
    let clippy = [
        "clippy",
        "--workspace",
        "--all-targets",
        "--locked",
        "--",
        "-D",
        "warnings",
    ];
    run(root, "cargo", &clippy)?;
    rust_coverage(root)?;
    run_bench(root)?;
    source(root)?;
    run(root, "reuse", &["lint", "--quiet"])?;
    run(root, "typos", &[])
}

/// Tracked and new (not ignored) files under `pathspec` that exist.
fn git_files(root: &Path, pathspec: &str) -> Result<Vec<String>, String> {
    let out = Command::new("git")
        .args(["ls-files", "--cached", "--others", "--exclude-standard", "--", pathspec])
        .current_dir(root)
        .output()
        .map_err(|e| format!("git ls-files: {e}"))?;
    if !out.status.success() {
        return Err("git ls-files failed".to_owned());
    }
    Ok(walk::existing_files(root, &String::from_utf8_lossy(&out.stdout)))
}

/// What the packages in the lockfile of `folder` get wrong.
fn packages(root: &Path, folder: &str) -> Result<Vec<String>, String> {
    let name = format!("{folder}Cargo.lock");
    let lock = std::fs::read_to_string(root.join(&name)).map_err(|e| format!("{name}: {e}"))?;
    let baseline = std::fs::read_to_string(root.join(format!("{folder}.dependency-baseline"))).unwrap_or_default();
    Ok(checks::dependency_baseline(folder, &lock, &baseline))
}

fn source(root: &Path) -> Result<(), String> {
    let mut failures = check_tracked_files(root)?;
    failures.extend(packages(root, "")?);
    failures.extend(packages(root, "linux/")?);
    let readme = std::fs::read_to_string(root.join("README.md")).map_err(|e| format!("README.md: {e}"))?;
    failures.extend(readme::check(&readme));
    let parity = std::fs::read_to_string(root.join("docs/PARITY.md")).ok();
    failures.extend(checks::parity_drift(
        parity.as_deref(),
        &makiniri_layout::actions::parity(),
    ));
    let names: Vec<&str> = makiniri_layout::actions::ACTIONS.iter().map(|a| a.name).collect();
    let hotkeys = std::fs::read_to_string(root.join("app/Sources/Tiling/Hotkeys.swift")).unwrap_or_default();
    failures.extend(checks::unbound_keys(&hotkeys, &names));
    report("source", &failures)
}

fn check_tracked_files(root: &Path) -> Result<Vec<String>, String> {
    let mut failures = Vec::new();
    for rel in git_files(root, ".")? {
        let Ok(text) = std::fs::read_to_string(root.join(&rel)) else {
            continue; // binary files carry their licence in REUSE.toml
        };
        failures.extend(checks::check_file(&rel, &text));
        // Recorded observations are never edited (AGENTS.md).
        let markdown = Path::new(&rel)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("md"));
        if markdown && !rel.starts_with("docs/research/baseline/") {
            failures.extend(markdown::check(&rel, &text));
        }
    }
    Ok(failures)
}

fn swift(root: &Path) -> Result<(), String> {
    let app = root.join("app");
    swift_coverage(root, &app)?;
    run(&app, "swift", &["build", "-Xswiftc", "-DMAKINIRI_NO_PRIVATE_SYMBOLS"])?;
    run(root, "swiftlint", &["lint", "--strict", "--quiet", "app"])
}

/// The Swift tests with `SwiftPM`'s coverage, which instruments every
/// target, executables included. The window tests launch those
/// executables, which write their profiles beside the test's, so one
/// report covers the libraries and every `main.swift`.
fn swift_coverage(root: &Path, app: &Path) -> Result<(), String> {
    // The strip preview tests drive the Rust model, from target/debug.
    let build = ["build", "--locked", "-p", "makiniri-layout", "--bin", "makiniri-strip"];
    run(root, "cargo", &build)?;
    let bin = PathBuf::from(output_text(app, "swift", &["build", "--show-bin-path"])?);
    let prof = bin.join("codecov");
    let _ = std::fs::remove_dir_all(&prof);
    run(
        app,
        "swift",
        &[
            "test",
            "--enable-code-coverage",
            "-Xswiftc",
            "-Xllvm",
            "-Xswiftc",
            "-instrprof-atomic-counter-update-all",
        ],
    )?;
    let merged = merge_profiles(app, "xcrun", &["llvm-profdata"], &prof.join("all.profdata"), &prof)?;
    let table = swift_cov_table(&bin, &merged)?;
    print!("{table}");
    let files = coverage::parse_report(&table, "swift");
    // A git wildcard matches across folders: every Swift source.
    let swift = git_files(root, "app/Sources/*.swift")?;
    let mut failures = coverage::shortfalls(&files);
    failures.extend(coverage::unreported(&swift, &files));
    report("swift coverage", &failures)
}

fn merge_profiles(dir: &Path, program: &str, prefix: &[&str], out: &Path, prof: &Path) -> Result<String, String> {
    let merged = out.display().to_string();
    let mut args: Vec<String> = prefix.iter().map(|s| (*s).to_owned()).collect();
    args.extend(["merge", "-sparse", "-o"].into_iter().map(str::to_owned));
    args.push(merged.clone());
    args.extend(paths_with_extension(prof, "profraw")?);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run(dir, program, &refs)?;
    Ok(merged)
}

fn swift_cov_table(bin: &Path, merged: &str) -> Result<String, String> {
    let mut args = vec![
        "llvm-cov".to_owned(),
        "report".to_owned(),
        format!("-instr-profile={merged}"),
        "-ignore-filename-regex=/app/(\\.build|Tests)/".to_owned(),
        test_bundle(bin)?,
    ];
    for exe in executables_in(bin)? {
        args.extend(["-object".to_owned(), exe]);
    }
    llvm_cov(Command::new("xcrun").args(&args))
}

/// The test bundle's executable. Swift packages name the bundle after the test
/// target or after the package, depending on the toolchain.
fn test_bundle(bin: &Path) -> Result<String, String> {
    let bundles = paths_with_extension(bin, "xctest")?;
    let [bundle] = &bundles[..] else {
        return Err(format!(
            "{}: expected one .xctest bundle, found {bundles:?}",
            bin.display()
        ));
    };
    let macos = Path::new(bundle).join("Contents/MacOS");
    let executables = executables_in(&macos)?;
    let [executable] = &executables[..] else {
        return Err(format!(
            "{}: expected one executable, found {executables:?}",
            macos.display()
        ));
    };
    Ok(executable.clone())
}

/// A coverage report, or the tool's own error: an empty report would
/// otherwise list no file below 100% and pass.
fn llvm_cov(command: &mut Command) -> Result<String, String> {
    let out = command.output().map_err(|e| format!("llvm-cov: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "llvm-cov report failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn paths_with_extension(dir: &Path, extension: &str) -> Result<Vec<String>, String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == extension))
        .map(|p| p.display().to_string())
        .collect())
}

/// The package's executables: files in the bin folder with no extension
/// and an execute bit.
fn executables_in(bin: &Path) -> Result<Vec<String>, String> {
    use std::os::unix::fs::PermissionsExt;
    let entries = std::fs::read_dir(bin).map_err(|e| format!("{}: {e}", bin.display()))?;
    Ok(entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.extension().is_none()
                && p.metadata()
                    .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
        .map(|p| p.display().to_string())
        .collect())
}

/// The SPDX document for this commit, in `target/sbom/`.
fn write_sbom(root: &Path) -> Result<(), String> {
    let lock = std::fs::read_to_string(root.join("Cargo.lock")).map_err(|e| format!("Cargo.lock: {e}"))?;
    let version = layout_version(&lock)?;
    let created = commit_timestamp(root)?;
    let dir = root.join("target/sbom");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join(format!("makiniri-{version}.spdx.json"));
    std::fs::write(&path, sbom::document(&version, &created, &lock)).map_err(|e| format!("{}: {e}", path.display()))?;
    println!("{}", path.display());
    Ok(())
}

fn layout_version(lock: &str) -> Result<String, String> {
    sbom::locked(lock)
        .into_iter()
        .find(|c| c.name == "makiniri-layout")
        .map(|c| c.version)
        .ok_or_else(|| "Cargo.lock: no makiniri-layout".to_owned())
}

fn commit_timestamp(root: &Path) -> Result<String, String> {
    let out = Command::new("git")
        .args(["log", "-1", "--date=format-local:%Y-%m-%dT%H:%M:%SZ", "--format=%cd"])
        .env("TZ", "UTC")
        .current_dir(root)
        .output()
        .map_err(|e| format!("git log: {e}"))?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn standards(root: &Path) -> Result<(), String> {
    let pinned =
        std::fs::read_to_string(root.join(".standards-version")).map_err(|e| format!(".standards-version: {e}"))?;
    let out = Command::new("git")
        .args(["ls-remote", "--tags", "--refs", checks::STANDARDS_URL, "v*"])
        .output()
        .map_err(|e| format!("git ls-remote: {e}"))?;
    let listing = String::from_utf8_lossy(&out.stdout);
    match checks::standards_drift(&pinned, &listing) {
        None => Ok(()),
        Some(message) => Err(message),
    }
}

/// The Rust tests under rustc's coverage instrumentation, merged and
/// reported with the toolchain's own `llvm-tools`.
fn rust_coverage(root: &Path) -> Result<(), String> {
    let tools = llvm_tools()?;
    let dir = root.join("target").join("coverage");
    let prof = dir.join("prof");
    let _ = std::fs::remove_dir_all(&prof);
    let stdout = run_instrumented_tests(root, &dir, &prof)?;
    let profdata = tools.join("llvm-profdata").display().to_string();
    let merged = merge_profiles(root, &profdata, &[], &dir.join("merged.profdata"), &prof)?;
    let table = rust_cov_table(&tools, &merged, &stdout)?;
    print!("{table}");
    report("coverage", &coverage::shortfalls(&coverage::parse_report(&table, "rs")))
}

fn run_instrumented_tests(root: &Path, dir: &Path, prof: &Path) -> Result<String, String> {
    println!("$ cargo test --workspace --locked (instrumented)");
    let out = Command::new("cargo")
        .args(["test", "--workspace", "--locked", "--message-format=json"])
        .current_dir(root)
        .env("RUSTFLAGS", "-C instrument-coverage")
        .env("CARGO_TARGET_DIR", dir)
        .env("LLVM_PROFILE_FILE", prof.join("%p-%m.profraw"))
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("cargo test: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    stdout
        .lines()
        .filter(|l| !l.starts_with('{'))
        .for_each(|l| println!("{l}"));
    out.status
        .success()
        .then_some(stdout)
        .ok_or_else(|| "cargo test failed".into())
}

fn rust_cov_table(tools: &Path, merged: &str, stdout: &str) -> Result<String, String> {
    let mut args = vec![
        "report".to_owned(),
        format!("--instr-profile={merged}"),
        "--ignore-filename-regex=(/rustc/|/\\.cargo/|/rustlib/|/tests/)".to_owned(),
    ];
    for (n, object) in coverage::executables(stdout).into_iter().enumerate() {
        if n > 0 {
            args.push("-object".to_owned());
        }
        args.push(object);
    }
    llvm_cov(Command::new(tools.join("llvm-cov")).args(&args))
}

/// The `llvm-tools` component's binaries for the active toolchain.
fn llvm_tools() -> Result<PathBuf, String> {
    let sysroot = output_text(Path::new("."), "rustc", &["--print", "sysroot"])?;
    let verbose = output_text(Path::new("."), "rustc", &["-vV"])?;
    let host = verbose
        .lines()
        .find_map(|l| l.strip_prefix("host: "))
        .unwrap_or_default();
    let dir = Path::new(&sysroot).join("lib").join("rustlib").join(host).join("bin");
    dir.join("llvm-cov")
        .is_file()
        .then_some(dir)
        .ok_or_else(|| "llvm-cov not found: rustup component add llvm-tools".to_owned())
}

fn output_text(dir: &Path, program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program)
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|e| format!("{program}: {e}"))?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// The engine budget, measured in this (release) build.
fn bench_run() -> Result<(), String> {
    let stats: Vec<bench::Stats> = bench::SIZES.iter().map(|&n| bench::steady(n, 20_000, 5)).collect();
    let table = bench::verdict(&stats)?;
    println!("{table}");
    Ok(())
}

/// The real-app latency gate (`make perf`, plan P1.13): the signed build
/// against `.perf-budgets` (`perf_run`). It moves the owner's windows and
/// puts them back, so it runs on the trusted test machine, never in CI.
fn perf_gate(root: &Path) -> Result<(), String> {
    let path = root.join(".perf-budgets");
    let budgets = perf::parse_budgets(&perf_run::at(std::fs::read_to_string(&path), &path)?)?;
    let build = root.join("build");
    let bin = build.join("Makiniri.app/Contents/MacOS/Makiniri");
    if !bin.exists() {
        return Err("no build/Makiniri.app: run make bundle".to_owned());
    }
    if perf_run::quiet(Command::new("pgrep").args(["-x", "Makiniri"])) {
        return Err("Makiniri is running: quit it first, as the gate tiles with its own".to_owned());
    }
    let only = std::env::var("PERF_APPS").unwrap_or_default();
    let rounds = std::env::var("PERF_ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20);
    let apps: Vec<String> = perf::apps(&budgets)
        .into_iter()
        .filter(|a| only.is_empty() || only.split(',').any(|o| o == a))
        .collect();
    let out = root.join("target/perf");
    let step = std::time::Duration::from_millis(350);
    let run = perf_run::Run {
        bin: &bin,
        build: &build,
        out: &out,
        rounds,
        step,
        patience: 50,
    };
    report("perf", &perf_run::gate(&run, &budgets, &apps)?)
}

fn report(gate: &str, failures: &[String]) -> Result<(), String> {
    for failure in failures {
        eprintln!("  {failure}");
    }
    if failures.is_empty() {
        println!("xtask {gate}: ok");
        Ok(())
    } else {
        Err(format!("{gate}: {} problem(s)", failures.len()))
    }
}

fn run(dir: &Path, program: &str, args: &[&str]) -> Result<(), String> {
    println!("$ {program} {}", args.join(" "));
    let status = Command::new(program)
        .args(args)
        .current_dir(dir)
        .status()
        .map_err(|e| format!("{program}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program} {} failed: {status}", args.join(" ")))
    }
}
