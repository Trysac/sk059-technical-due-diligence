//! Command line handling: `scan`, `busfactor` and `rules`.

use std::fs;
use std::io::Write;
use std::path::Path;

use crate::{Error, cost, git, patterns, report, rules, scan};

/// Result of running the command line: exit code and the text for both streams.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// Exit code: 0 no high risks, 1 high risks found, 2 usage or environment error.
    pub code: i32,
    /// Text for standard output.
    pub stdout: String,
    /// Text for standard error.
    pub stderr: String,
}

const USAGE: &str = "usage:\n  dd scan <repo> [--assumptions file] [--format json|md]\n  dd busfactor <repo> [--format json|md]\n  dd rules [--format json|md]\n";
const MAX_ASSUMPTIONS_BYTES: u64 = 64 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Json,
    Md,
}

struct Opts {
    format: Format,
    assumptions: Option<String>,
    positional: Vec<String>,
}

fn usage(msg: &str) -> Error {
    Error::Usage(msg.to_string())
}

fn parse_format(v: &str) -> Result<Format, Error> {
    match v {
        "json" => Ok(Format::Json),
        "md" => Ok(Format::Md),
        _ => Err(usage("format must be json or md")),
    }
}

fn parse_opts(args: &[String]) -> Result<Opts, Error> {
    let mut opts = Opts {
        format: Format::Json,
        assumptions: None,
        positional: Vec::new(),
    };
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        if let Some(v) = arg.strip_prefix("--format=") {
            opts.format = parse_format(v)?;
        } else if arg == "--format" {
            let v = it.next().ok_or_else(|| usage("--format needs a value"))?;
            opts.format = parse_format(v)?;
        } else if let Some(v) = arg.strip_prefix("--assumptions=") {
            opts.assumptions = Some(v.to_string());
        } else if arg == "--assumptions" {
            let v = it
                .next()
                .ok_or_else(|| usage("--assumptions needs a value"))?;
            opts.assumptions = Some(v.clone());
        } else if arg.starts_with('-') {
            return Err(usage(&format!("unknown option {arg}")));
        } else {
            opts.positional.push(arg.clone());
        }
    }
    Ok(opts)
}

fn repo_of(o: &Opts) -> Result<&str, Error> {
    match o.positional.as_slice() {
        [one] => Ok(one.as_str()),
        [] => Err(usage("missing repository path")),
        _ => Err(usage("expected exactly one repository path")),
    }
}

fn require_git(repo: &Path) -> Result<(), Error> {
    if repo.join(".git").exists() {
        Ok(())
    } else {
        Err(Error::NotGit("not a git repository".to_string()))
    }
}

fn load_assumptions(path: Option<&str>) -> Result<cost::Assumptions, Error> {
    let Some(p) = path else {
        return Ok(cost::Assumptions::default());
    };
    let p = Path::new(p);
    let io = || Error::Io("cannot read assumptions file".to_string());
    let meta = fs::metadata(p).map_err(|_| io())?;
    if meta.len() > MAX_ASSUMPTIONS_BYTES {
        return Err(Error::Limit("assumptions file too large".to_string()));
    }
    let text = fs::read_to_string(p).map_err(|_| io())?;
    cost::parse(&text)
}

fn scan_repo(
    repo: &str,
    assumptions: Option<&str>,
    format: Format,
) -> Result<(i32, String), Error> {
    let repo = Path::new(repo);
    require_git(repo)?;
    let assumptions = load_assumptions(assumptions)?;
    let commits = git::read_history(repo)?;
    let facts = scan::scan(repo, &patterns::builtin())?;
    let stats = git::stats(&commits);
    let findings = rules::evaluate(&facts, &stats, &commits);
    let est = cost::estimate(&assumptions, facts.source_lines(), &findings);
    let out = match format {
        Format::Json => report::scan_json(&facts, &stats, &findings, &assumptions, &est).render(),
        Format::Md => report::scan_md(&facts, &stats, &findings, &assumptions, &est),
    };
    Ok((i32::from(rules::has_high(&findings)), out))
}

fn busfactor(repo: &str, format: Format) -> Result<(i32, String), Error> {
    let repo = Path::new(repo);
    require_git(repo)?;
    let stats = git::stats(&git::read_history(repo)?);
    let risky = rules::bus_factor_finding(&stats).is_some();
    let out = match format {
        Format::Json => report::busfactor_json(&stats).render(),
        Format::Md => report::busfactor_md(&stats),
    };
    Ok((i32::from(risky), out))
}

fn dispatch(args: &[String]) -> Result<(i32, String), Error> {
    let Some((cmd, rest)) = args.split_first() else {
        return Err(usage("missing command"));
    };
    match cmd.as_str() {
        "-h" | "--help" | "help" => Ok((0, USAGE.to_string())),
        "rules" => {
            let o = parse_opts(rest)?;
            if !o.positional.is_empty() || o.assumptions.is_some() {
                return Err(usage("rules takes only --format"));
            }
            let out = match o.format {
                Format::Json => report::rules_json().render(),
                Format::Md => report::rules_md(),
            };
            Ok((0, out))
        }
        "busfactor" => {
            let o = parse_opts(rest)?;
            if o.assumptions.is_some() {
                return Err(usage("busfactor takes only a path and --format"));
            }
            busfactor(repo_of(&o)?, o.format)
        }
        "scan" => {
            let o = parse_opts(rest)?;
            scan_repo(repo_of(&o)?, o.assumptions.as_deref(), o.format)
        }
        other => Err(usage(&format!("unknown command {other}"))),
    }
}

/// Runs the command line on the given arguments (without the program name) and returns the outcome.
#[must_use]
pub fn run(args: &[String]) -> Outcome {
    match dispatch(args) {
        Ok((code, stdout)) => Outcome {
            code,
            stdout,
            stderr: String::new(),
        },
        Err(e) => {
            let mut stderr = format!("error: {e}\n");
            if e.code() == "usage" {
                stderr.push_str(USAGE);
            }
            Outcome {
                code: 2,
                stdout: String::new(),
                stderr,
            }
        }
    }
}

/// Runs the command line, prints the outcome to the standard streams and returns the exit code.
#[must_use]
pub fn execute(args: &[String]) -> i32 {
    let o = run(args);
    let _ = std::io::stdout().write_all(o.stdout.as_bytes());
    let _ = std::io::stderr().write_all(o.stderr.as_bytes());
    o.code
}
