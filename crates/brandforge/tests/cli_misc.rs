//! `agent-help` and `frames` print and write what the Python CLI does (vectors: `tests/cli_cases.py`).

#![allow(clippy::unwrap_used, reason = "test file")]

use crate::temp_folder::TempFolder;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn brandforge(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_brandforge"))
        .args(args)
        .output()
        .unwrap()
}

fn stdout(args: &[&str]) -> String {
    let output = brandforge(args);
    assert!(output.status.success(), "{args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn agent_help_matches_python() {
    assert_eq!(
        stdout(&["agent-help"]),
        include_str!("../../../tests/data/parity/agent-help.txt")
    );
}

#[test]
fn frames_match_python_and_are_idempotent() {
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/sample-kit");
    let root = TempFolder::new("frames-cli").unwrap();
    let kit = root.join("kit");
    for name in ["book", "fonts", "legal", "masters"] {
        copy_dir(&golden.join(name), &kit.join(name));
    }
    fs::copy(golden.join("brand.yaml"), kit.join("brand.yaml")).unwrap();
    let kit_arg = kit.to_str().unwrap();
    let runs: [(&str, &str, &str, &str); 3] = [
        (
            "12",
            include_str!("../../../tests/data/parity/frames-12.txt"),
            include_str!("../../../tests/data/parity/frames-12-animated.html"),
            "out12",
        ),
        (
            "2",
            include_str!("../../../tests/data/parity/frames-2.txt"),
            include_str!("../../../tests/data/parity/frames-2-animated.html"),
            "out2",
        ),
        (
            "5",
            include_str!("../../../tests/data/parity/frames-5.txt"),
            include_str!("../../../tests/data/parity/frames-5-animated.html"),
            "out5",
        ),
    ];
    for (count, summary, sheet, folder) in runs {
        let out = root.join(folder);
        let out_arg = out.to_str().unwrap();
        let args = ["frames", kit_arg, "--out", out_arg, "--count", count];
        let first = stdout(&args);
        let second = stdout(&args);
        let last = |text: &str| text.lines().last().unwrap().to_owned();
        assert_eq!(format!("{}\n{}\n", last(&first), last(&second)), summary);
        assert!(first.starts_with(&format!("wrote {out_arg}/animated.html\n")));
        assert_eq!(
            fs::read_to_string(out.join("animated.html")).unwrap(),
            sheet
        );
    }
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn frames_exit_codes() {
    let empty = TempFolder::new("frames-none").unwrap();
    let dir = empty.to_str().unwrap();
    // No kit: usage error, as in Python. A count outside 2..=60: usage error too.
    assert_eq!(brandforge(&["frames", dir]).status.code(), Some(2));
    for count in ["1", "61"] {
        let output = brandforge(&["frames", dir, "--count", count]);
        assert_eq!(output.status.code(), Some(2));
        let err = String::from_utf8_lossy(&output.stderr);
        assert!(err.contains("--count"), "{count}: {err}");
    }
    fs::remove_dir_all(&empty).unwrap();
}

/// Every command the `next:` line of `init` prints runs as printed.
#[test]
fn the_next_step_of_init_runs_as_printed() {
    let root = TempFolder::new("init-next").unwrap();
    let full: &[&str] = &[];
    let light: &[&str] = &[
        "--light",
        "--name",
        "Example Co",
        "--tagline",
        "Finds mistakes",
        "--colour",
        "#0B7285",
    ];
    for (name, flags) in [("full", full), ("light", light)] {
        let dir = root.join(name);
        let mut args = vec!["init", dir.to_str().unwrap()];
        args.extend_from_slice(flags);
        let printed = stdout(&args);
        let next = printed
            .lines()
            .find(|line| line.starts_with("next:"))
            .unwrap();
        let commands: Vec<&str> = next.split('`').skip(1).step_by(2).collect();
        assert!(!commands.is_empty(), "{next}");
        for command in commands {
            let words: Vec<&str> = command.split_whitespace().collect();
            assert_eq!(words.first(), Some(&"brandforge"), "{command}");
            stdout(&words[1..]);
        }
    }
    fs::remove_dir_all(&root).unwrap();
}
