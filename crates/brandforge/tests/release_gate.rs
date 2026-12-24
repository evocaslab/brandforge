//! `scripts/release/gate_passed.sh`: what counts as a gate pass before a release tag.
//!
//! The stand-ins in `tests/release_gate/` are committed executables, linked rather than written at run time, so
//! parallel tests cannot hit "text file busy".

use std::error::Error;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

type TestResult = Result<(), Box<dyn Error>>;

const URL: &str = "https://example.invalid/run/1";

struct Repo {
    base: PathBuf,
    root: PathBuf,
    head: String,
}

fn git(root: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let done = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .current_dir(root)
        .output()?;
    if !done.status.success() {
        return Err(String::from_utf8(done.stderr)?.into());
    }
    Ok(String::from_utf8(done.stdout)?.trim().to_owned())
}

/// A one-commit repository holding the script, without a local pass record.
fn repo(test: &str) -> Result<Repo, Box<dyn Error>> {
    let base = std::env::temp_dir().join(format!("brandforge-gate-{test}-{}", std::process::id()));
    if base.exists() {
        fs::remove_dir_all(&base)?;
    }
    let root = base.join("repo");
    fs::create_dir_all(root.join("scripts/release"))?;
    fs::create_dir_all(root.join("scripts/quality"))?;
    fs::create_dir_all(base.join("bin"))?;
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    fs::copy(
        manifest.join("../../scripts/release/gate_passed.sh"),
        root.join("scripts/release/gate_passed.sh"),
    )?;
    symlink(
        manifest.join("tests/release_gate/gate.sh"),
        root.join("scripts/quality/gate.sh"),
    )?;
    symlink(manifest.join("tests/release_gate/gh"), base.join("bin/gh"))?;
    git(&root, &["init", "-q"])?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "start"])?;
    let head = git(&root, &["rev-parse", "HEAD"])?;
    Ok(Repo { base, root, head })
}

/// Run the script with the stand-in `gh` first on PATH.
fn check(repo: &Repo, env: &[(&str, &str)]) -> Result<Output, Box<dyn Error>> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let dirs = std::iter::once(repo.base.join("bin")).chain(std::env::split_paths(&path));
    Ok(Command::new("bash")
        .arg("scripts/release/gate_passed.sh")
        .current_dir(&repo.root)
        .env("PATH", std::env::join_paths(dirs)?)
        .env("FAKE_GH_ARGS", repo.base.join("gh.args"))
        .envs(env.iter().copied())
        .output()?)
}

#[test]
fn a_green_main_run_of_this_commit_counts() -> TestResult {
    let repo = repo("green")?;
    let answer = format!("{} completed success {URL}", repo.head);
    let done = check(&repo, &[("FAKE_GH_ANSWER", &answer)])?;
    assert!(done.status.success(), "{done:?}");
    assert!(String::from_utf8(done.stdout)?.contains(URL));
    let asked = fs::read_to_string(repo.base.join("gh.args"))?;
    let commit = format!("--commit {}", repo.head);
    for part in [
        "--workflow check.yml",
        "--branch main",
        "--event push",
        &commit,
    ] {
        assert!(asked.contains(part), "{part} not in {asked}");
    }
    Ok(())
}

#[test]
fn a_run_that_is_not_green_does_not_count() -> TestResult {
    let repo = repo("red")?;
    for state in [
        "completed failure",
        "completed cancelled",
        "completed skipped",
        "in_progress",
    ] {
        let answer = format!("{} {state} {URL}", repo.head);
        let done = check(&repo, &[("FAKE_GH_ANSWER", &answer)])?;
        assert_eq!(done.status.code(), Some(1), "{state}");
    }
    Ok(())
}

#[test]
fn another_commit_no_run_or_no_answer_does_not_count() -> TestResult {
    let repo = repo("none")?;
    let other = format!("{} completed success {URL}", "0".repeat(40));
    let green = format!("{} completed success {URL}", repo.head);
    for env in [
        vec![("FAKE_GH_ANSWER", other.as_str())],
        vec![],
        vec![("FAKE_GH_ANSWER", green.as_str()), ("FAKE_GH_EXIT", "1")],
    ] {
        let done = check(&repo, &env)?;
        assert_eq!(done.status.code(), Some(1), "{env:?}");
    }
    Ok(())
}

#[test]
fn uncommitted_changes_are_no_pass() -> TestResult {
    let repo = repo("dirty")?;
    fs::write(repo.root.join("new.txt"), "x")?;
    let answer = format!("{} completed success {URL}", repo.head);
    let done = check(&repo, &[("FAKE_GH_ANSWER", &answer)])?;
    assert_eq!(done.status.code(), Some(1));
    assert!(String::from_utf8(done.stderr)?.contains("uncommitted"));
    Ok(())
}

#[test]
fn the_local_record_counts_without_gh() -> TestResult {
    let repo = repo("local")?;
    let done = check(&repo, &[("FAKE_LOCAL_EXIT", "0"), ("FAKE_GH_EXIT", "1")])?;
    assert!(done.status.success(), "{done:?}");
    assert!(String::from_utf8(done.stdout)?.contains("local record"));
    Ok(())
}
