//! End-to-end tests of the public API. Repositories are generated in temp dirs; every sample
//! secret is an inert value that is never executed.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use proptest::prelude::*;

// Its own import group: rustfmt sorts imports within a group, and the crate name varies per repository.
use technical_due_diligence::{Outcome, execute, run};

const OLD: &str = "2015-01-01T00:00:00+00:00";
const NEW: &str = "2024-03-01T00:00:00+00:00";
const ALL: [&str; 3] = ["Alice", "Bob", "Carol"];

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn run_cli(args: &[&str]) -> Outcome {
    let owned: Vec<String> = args.iter().map(ToString::to_string).collect();
    run(&owned)
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?} failed");
}

struct Repo {
    dir: PathBuf,
}

impl Repo {
    fn init(tag: &str) -> Option<Self> {
        if !Command::new("git")
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success())
        {
            return None;
        }
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("tdd-e2e-{tag}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q"]);
        Some(Self { dir })
    }

    fn path(&self) -> &str {
        self.dir.to_str().unwrap()
    }

    fn write(&self, rel: &str, body: &str) {
        let f = self.dir.join(rel);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(f, body).unwrap();
    }

    fn commit(&self, author: &str, date: &str) {
        git(&self.dir, &["add", "-A"]);
        let who = format!("{author} <{}@example.com>", author.to_lowercase());
        git(
            &self.dir,
            &[
                "-c",
                "user.name=Tester",
                "-c",
                "user.email=tester@example.com",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "m",
                "--author",
                &who,
                "--date",
                date,
            ],
        );
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn build(
    tag: &str,
    authors: &[&str],
    skip: &[&str],
    extra: &[(&str, &str)],
    first_date: &str,
) -> Option<Repo> {
    let r = Repo::init(tag)?;
    let base = [
        ("README.md", "# demo\n"),
        (
            "LICENSE",
            "MIT License\n\nPermission is hereby granted, free of charge\n",
        ),
        ("Makefile", "all:\n"),
        ("src/main.c", "int main(void) { return 0; }\n"),
        ("tests/test_main.c", "int t(void) { return 0; }\n"),
        ("codecov.yml", "coverage: {}\n"),
    ];
    for (p, b) in base.iter().chain(extra.iter()) {
        if !skip.contains(p) {
            r.write(p, b);
        }
    }
    for round in 0..2 {
        for (i, a) in authors.iter().enumerate() {
            r.write("notes.md", &format!("{a} {round}\n"));
            r.commit(
                a,
                if round == 0 && i == 0 {
                    first_date
                } else {
                    NEW
                },
            );
        }
    }
    Some(r)
}

fn healthy(tag: &str) -> Option<Repo> {
    build(tag, &ALL, &[], &[], NEW)
}

fn hit(o: &Outcome, id: &str) -> bool {
    o.stdout.contains(&format!("\"rule\": \"{id}\""))
}

fn num_after(out: &str, key: &str) -> u64 {
    let i = out.find(key).unwrap() + key.len();
    out[i..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap()
}

#[test]
fn healthy_repo_exits_zero() {
    let Some(r) = healthy("healthy") else { return };
    let o = run_cli(&["scan", r.path(), "--format", "json"]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert!(o.stdout.contains(r#""risks": []"#));
    assert!(o.stdout.contains(r#""verdict": "buy""#));
    assert_eq!(o.stderr, "");
    let md = run_cli(&["scan", r.path(), "--format", "md"]);
    assert_eq!(md.code, 0);
    assert!(md.stdout.contains("## Verdict"));
    assert!(md.stdout.contains("No risks found."));
}

#[test]
fn r01_single_author() {
    let Some(r) = build("r01", &["Alice"], &[], &[], NEW) else {
        return;
    };
    let o = run_cli(&["scan", r.path()]);
    assert_eq!(o.code, 1);
    assert!(hit(&o, "SK059-R01"));
    let Some(ok) = healthy("r01neg") else { return };
    assert!(!hit(&run_cli(&["scan", ok.path()]), "SK059-R01"));
}

#[test]
fn r02_without_tests() {
    let Some(r) = build("r02", &ALL, &["tests/test_main.c"], &[], NEW) else {
        return;
    };
    let o = run_cli(&["scan", r.path()]);
    assert_eq!(o.code, 1);
    assert!(hit(&o, "SK059-R02"));
    let Some(ok) = healthy("r02neg") else { return };
    assert!(!hit(&run_cli(&["scan", ok.path()]), "SK059-R02"));
}

#[test]
fn r03_old_dependencies() {
    let extra = [("package.json", "{}\n")];
    let Some(r) = build("r03", &ALL, &[], &extra, OLD) else {
        return;
    };
    let o = run_cli(&["scan", r.path()]);
    assert!(hit(&o, "SK059-R03"));
    assert!(o.stdout.contains(r#""path": "package.json""#));
    let Some(ok) = build("r03neg", &ALL, &[], &extra, NEW) else {
        return;
    };
    assert!(!hit(&run_cli(&["scan", ok.path()]), "SK059-R03"));
}

#[test]
fn r04_giant_file() {
    let big = "int x;\n".repeat(2100);
    let extra = [("src/big.c", big.as_str())];
    let Some(r) = build("r04", &ALL, &[], &extra, NEW) else {
        return;
    };
    let o = run_cli(&["scan", r.path()]);
    assert!(hit(&o, "SK059-R04"));
    assert!(o.stdout.contains("src/big.c"));
    let Some(ok) = healthy("r04neg") else { return };
    assert!(!hit(&run_cli(&["scan", ok.path()]), "SK059-R04"));
}

#[test]
fn r05_no_readme_no_build() {
    let Some(r) = build("r05", &ALL, &["README.md", "Makefile"], &[], NEW) else {
        return;
    };
    let o = run_cli(&["scan", r.path()]);
    assert!(hit(&o, "SK059-R05"));
    assert_eq!(o.code, 0);
    let Some(ok) = build("r05neg", &ALL, &["README.md"], &[], NEW) else {
        return;
    };
    assert!(!hit(&run_cli(&["scan", ok.path()]), "SK059-R05"));
}

#[test]
fn r06_secret_path_only() {
    let content = format!("key = {}{}\n", "AKIA", "IOSFODNN7EXAMPLE"); // inert sample, never used
    let extra = [("config.txt", content.as_str())];
    let Some(r) = build("r06", &ALL, &[], &extra, NEW) else {
        return;
    };
    let o = run_cli(&["scan", r.path()]);
    assert_eq!(o.code, 1);
    assert!(hit(&o, "SK059-R06"));
    assert!(o.stdout.contains(r#""path": "config.txt""#));
    assert!(!o.stdout.contains("IOSFODNN7EXAMPLE"));
    let md = run_cli(&["scan", r.path(), "--format", "md"]);
    assert!(!md.stdout.contains("IOSFODNN7EXAMPLE"));
    let near = [("config.txt", "key = AKIAshort\n")];
    let Some(ok) = build("r06neg", &ALL, &[], &near, NEW) else {
        return;
    };
    let o = run_cli(&["scan", ok.path()]);
    assert!(!hit(&o, "SK059-R06"));
    assert_eq!(o.code, 0);
}

#[test]
fn r07_no_license() {
    let Some(r) = build("r07", &ALL, &["LICENSE"], &[], NEW) else {
        return;
    };
    assert!(hit(&run_cli(&["scan", r.path()]), "SK059-R07"));
    let Some(ok) = healthy("r07neg") else { return };
    assert!(!hit(&run_cli(&["scan", ok.path()]), "SK059-R07"));
}

#[test]
fn custom_rate_changes_cost_range() {
    let Some(r) = build("cost", &["Alice"], &[], &[], NEW) else {
        return;
    };
    let file = r.dir.with_extension("yaml");
    fs::write(&file, "hourly_rate: 150\n").unwrap();
    let base = run_cli(&["scan", r.path()]);
    let custom = run_cli(&["scan", r.path(), "--assumptions", file.to_str().unwrap()]);
    assert!(custom.stdout.contains(r#""hourly_rate": 150"#));
    let key = r#""expected": "#;
    assert_eq!(
        num_after(&custom.stdout, key),
        num_after(&base.stdout, key) * 2
    );
    assert!(num_after(&base.stdout, r#""low": "#) < num_after(&base.stdout, key));
    assert!(num_after(&base.stdout, key) < num_after(&base.stdout, r#""high": "#));
    fs::write(&file, "bogus: 1\n").unwrap();
    let bad = run_cli(&["scan", r.path(), "--assumptions", file.to_str().unwrap()]);
    assert_eq!(bad.code, 2);
    assert!(bad.stderr.contains("assumptions"));
    let _ = fs::remove_file(&file);
    let missing = run_cli(&["scan", r.path(), "--assumptions=/nonexistent/none.yaml"]);
    assert_eq!(missing.code, 2);
}

#[test]
fn output_is_deterministic() {
    let Some(r) = build("det", &["Alice"], &[], &[], NEW) else {
        return;
    };
    for fmt in ["json", "md"] {
        let a = run_cli(&["scan", r.path(), "--format", fmt]);
        let b = run_cli(&["scan", r.path(), "--format", fmt]);
        assert_eq!(a, b);
    }
}

#[test]
fn busfactor_command() {
    let Some(r) = build("bus", &["Alice"], &[], &[], NEW) else {
        return;
    };
    let o = run_cli(&["busfactor", r.path(), "--format", "md"]);
    assert_eq!(o.code, 1);
    assert_eq!(
        o.stdout,
        "# Bus factor\n\n- Bus factor: 1\n- Commits: 2\n- Authors: 1\n- Top author share: 100%\n"
    );
    assert!(
        run_cli(&["busfactor", r.path()])
            .stdout
            .contains(r#""bus_factor": 1"#)
    );
    let Some(ok) = healthy("busneg") else { return };
    assert_eq!(run_cli(&["busfactor", ok.path()]).code, 0);
    assert_eq!(
        run_cli(&["busfactor", ok.path(), "--assumptions", "x"]).code,
        2
    );
}

#[test]
fn repository_without_commits() {
    let Some(r) = Repo::init("empty") else { return };
    let o = run_cli(&["busfactor", r.path()]);
    assert_eq!(o.code, 0);
    assert!(o.stdout.contains(r#""bus_factor": 0"#));
    let s = run_cli(&["scan", r.path()]);
    assert_eq!(s.code, 1);
    assert!(!hit(&s, "SK059-R01"));
}

#[test]
fn path_without_git_is_usage_error() {
    let dir = std::env::temp_dir().join(format!("tdd-nogit-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let o = run_cli(&["scan", dir.to_str().unwrap()]);
    assert_eq!(o.code, 2);
    assert!(o.stderr.contains("not_git"));
    assert_eq!(o.stdout, "");
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(run_cli(&["busfactor", "/nonexistent/repo"]).code, 2);
}

#[test]
fn usage_errors() {
    let cases: [&[&str]; 9] = [
        &[],
        &["scan"],
        &["scan", "a", "b"],
        &["scan", "x", "--format", "xml"],
        &["scan", "x", "--format"],
        &["scan", "x", "--assumptions"],
        &["scan", "x", "--wat"],
        &["bogus"],
        &["rules", "--assumptions", "f"],
    ];
    for args in cases {
        let o = run_cli(args);
        assert_eq!(o.code, 2, "{args:?}");
        assert!(o.stderr.starts_with("error: usage"), "{args:?}");
    }
    assert_eq!(run_cli(&["rules", "extra"]).code, 2);
}

#[test]
fn rules_command_lists_every_rule() {
    for fmt in ["json", "md"] {
        let o = run_cli(&["rules", "--format", fmt]);
        assert_eq!(o.code, 0);
        for n in 1..=7 {
            assert!(o.stdout.contains(&format!("SK059-R0{n}")), "{fmt} R0{n}");
        }
    }
    assert_eq!(run_cli(&["rules", "--format=md"]).code, 0);
    assert_eq!(run_cli(&["help"]).code, 0);
    assert!(run_cli(&["--help"]).stdout.contains("usage:"));
}

#[test]
fn execute_returns_exit_code() {
    assert_eq!(execute(&["rules".to_string()]), 0);
    assert_eq!(execute(&[]), 2);
}

proptest! {
    #[test]
    fn unknown_commands_are_usage_errors(cmd in "[a-z]{1,8}") {
        prop_assume!(!["scan", "rules", "busfactor", "help"].contains(&cmd.as_str()));
        prop_assert_eq!(run(&[cmd]).code, 2);
    }
}
