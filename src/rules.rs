//! The seven due diligence rules and the verdict.

use crate::git::{self, Commit, Stats};
use crate::scan::{Facts, License, SourceFile};

pub const GIANT_LINES: usize = 2000;
const STALE_SECONDS: i64 = 2 * 365 * 86_400;
const CHURN_MIN_COMMITS: usize = 10;
const MAX_PER_RULE: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Low,
    Medium,
    High,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Low => "low",
            Severity::Medium => "medium",
            Severity::High => "high",
        }
    }
}

pub struct RuleInfo {
    pub id: &'static str,
    pub title: &'static str,
    pub severity: Severity,
    pub summary: &'static str,
}

pub const RULES: [RuleInfo; 7] = [
    RuleInfo {
        id: "SK059-R01",
        title: "Bus factor 1",
        severity: Severity::High,
        summary: "One author wrote half or more of the commits.",
    },
    RuleInfo {
        id: "SK059-R02",
        title: "No tests or coverage",
        severity: Severity::High,
        summary: "No test files found (low severity when only coverage configuration is missing).",
    },
    RuleInfo {
        id: "SK059-R03",
        title: "Stale dependencies",
        severity: Severity::Medium,
        summary: "A dependency file was last changed more than 2 years before the latest commit.",
    },
    RuleInfo {
        id: "SK059-R04",
        title: "Giant or hot files",
        severity: Severity::Medium,
        summary: "A source file over 2000 lines, or a file changed in at least 20% of commits (minimum 10).",
    },
    RuleInfo {
        id: "SK059-R05",
        title: "No README and no build entry point",
        severity: Severity::Medium,
        summary: "Neither a README nor a known build file at the repository root.",
    },
    RuleInfo {
        id: "SK059-R06",
        title: "Possible versioned secrets",
        severity: Severity::High,
        summary: "A committed file looks like it holds a secret; only the path is reported.",
    },
    RuleInfo {
        id: "SK059-R07",
        title: "No clear license",
        severity: Severity::Medium,
        summary: "No license file at the root, or its text is not a recognised license.",
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub rule: &'static str,
    pub severity: Severity,
    pub path: Option<String>,
    pub message: String,
}

fn finding(
    rule: &'static str,
    severity: Severity,
    path: Option<String>,
    message: String,
) -> Finding {
    Finding {
        rule,
        severity,
        path,
        message,
    }
}

pub fn bus_factor_finding(stats: &Stats) -> Option<Finding> {
    (stats.commits > 0 && stats.bus_factor == 1).then(|| {
        finding(
            "SK059-R01",
            Severity::High,
            None,
            format!(
                "bus factor is 1: the top author wrote {}% of {} commits",
                stats.top_share_percent(),
                stats.commits
            ),
        )
    })
}

fn tests_rule(facts: &Facts, out: &mut Vec<Finding>) {
    if facts.test_files == 0 {
        out.push(finding(
            "SK059-R02",
            Severity::High,
            None,
            "no test files found".to_string(),
        ));
    } else if !facts.has_coverage {
        out.push(finding(
            "SK059-R02",
            Severity::Low,
            None,
            "tests exist but no coverage configuration was found".to_string(),
        ));
    }
}

fn stale_rule(facts: &Facts, stats: &Stats, commits: &[Commit], out: &mut Vec<Finding>) {
    let last = git::last_touch(commits);
    let mut n = 0;
    for path in &facts.manifests {
        if let Some(&t) = last.get(path)
            && t < stats.last - STALE_SECONDS
            && n < MAX_PER_RULE
        {
            n += 1;
            out.push(finding(
                "SK059-R03",
                Severity::Medium,
                Some(path.clone()),
                format!(
                    "dependency file last changed on {}, more than 2 years before the latest commit",
                    git::iso_date(t)
                ),
            ));
        }
    }
}

fn churn_exempt(path: &str) -> bool {
    let ext = path
        .rsplit_once('.')
        .map_or("", |(_, e)| e)
        .to_ascii_lowercase();
    matches!(ext.as_str(), "md" | "txt" | "lock")
        || path.ends_with("-lock.json")
        || path.ends_with("-lock.yaml")
}

fn hotspot_rule(facts: &Facts, stats: &Stats, commits: &[Commit], out: &mut Vec<Finding>) {
    let mut giant: Vec<&SourceFile> = facts
        .sources
        .iter()
        .filter(|s| s.lines > GIANT_LINES)
        .collect();
    giant.sort_by(|a, b| b.lines.cmp(&a.lines).then_with(|| a.path.cmp(&b.path)));
    for s in giant.into_iter().take(MAX_PER_RULE) {
        out.push(finding(
            "SK059-R04",
            Severity::Medium,
            Some(s.path.clone()),
            format!("source file has {} lines (limit {GIANT_LINES})", s.lines),
        ));
    }
    let mut hot: Vec<(String, usize)> = git::churn(commits)
        .into_iter()
        .filter(|(p, n)| {
            *n >= CHURN_MIN_COMMITS
                && *n * 5 >= stats.commits
                && facts.file_set.contains(p)
                && !churn_exempt(p)
        })
        .collect();
    hot.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    for (p, n) in hot.into_iter().take(MAX_PER_RULE) {
        out.push(finding(
            "SK059-R04",
            Severity::Medium,
            Some(p),
            format!("changed in {n} of {} commits", stats.commits),
        ));
    }
}

fn onboarding_rule(facts: &Facts, out: &mut Vec<Finding>) {
    if !facts.has_readme && !facts.has_build {
        out.push(finding(
            "SK059-R05",
            Severity::Medium,
            None,
            "no README and no known build file at the repository root".to_string(),
        ));
    }
}

fn secret_rule(facts: &Facts, commits: &[Commit], out: &mut Vec<Finding>) {
    let versioned: std::collections::BTreeSet<&str> = commits
        .iter()
        .flat_map(|c| c.files.iter().map(String::as_str))
        .collect();
    for p in &facts.secret_paths {
        if versioned.contains(p.as_str()) {
            out.push(finding(
                "SK059-R06",
                Severity::High,
                Some(p.clone()),
                "possible secret committed to the repository (value not shown)".to_string(),
            ));
        }
    }
}

fn license_rule(facts: &Facts, out: &mut Vec<Finding>) {
    let message = match facts.license {
        License::Missing => "no license file at the repository root",
        License::Unrecognised => "the license file is not a recognised license text",
        License::Recognised => return,
    };
    out.push(finding(
        "SK059-R07",
        Severity::Medium,
        None,
        message.to_string(),
    ));
}

/// Evaluates every rule; the result is sorted by rule id and path.
pub fn evaluate(facts: &Facts, stats: &Stats, commits: &[Commit]) -> Vec<Finding> {
    let mut out = Vec::new();
    out.extend(bus_factor_finding(stats));
    tests_rule(facts, &mut out);
    stale_rule(facts, stats, commits, &mut out);
    hotspot_rule(facts, stats, commits, &mut out);
    onboarding_rule(facts, &mut out);
    secret_rule(facts, commits, &mut out);
    license_rule(facts, &mut out);
    out.sort_by(|a, b| a.rule.cmp(b.rule).then_with(|| a.path.cmp(&b.path)));
    out
}

pub fn has_high(findings: &[Finding]) -> bool {
    findings.iter().any(|f| f.severity == Severity::High)
}

pub fn verdict(findings: &[Finding]) -> &'static str {
    let high = findings
        .iter()
        .filter(|f| f.severity == Severity::High)
        .count();
    let medium = findings
        .iter()
        .filter(|f| f.severity == Severity::Medium)
        .count();
    if high >= 2 {
        "do-not-buy"
    } else if high == 1 || medium >= 2 {
        "buy-with-conditions"
    } else {
        "buy"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commit(author: &str, time: i64, files: &[&str]) -> Commit {
        Commit {
            author: author.to_string(),
            time,
            files: files.iter().map(ToString::to_string).collect(),
        }
    }

    fn eval(facts: &Facts, commits: &[Commit]) -> Vec<Finding> {
        evaluate(facts, &git::stats(commits), commits)
    }

    fn has(findings: &[Finding], id: &str) -> bool {
        findings.iter().any(|f| f.rule == id)
    }

    #[test]
    fn r01() {
        let one = vec![
            commit("a", 1, &[]),
            commit("a", 2, &[]),
            commit("a", 3, &[]),
        ];
        assert!(has(&eval(&Facts::default(), &one), "SK059-R01"));
        let many = vec![
            commit("a", 1, &[]),
            commit("a", 2, &[]),
            commit("b", 3, &[]),
            commit("b", 4, &[]),
            commit("c", 5, &[]),
            commit("c", 6, &[]),
        ];
        assert!(!has(&eval(&Facts::default(), &many), "SK059-R01"));
        assert!(!has(&eval(&Facts::default(), &[]), "SK059-R01"));
    }

    #[test]
    fn r02() {
        let none = eval(&Facts::default(), &[]);
        let f = none.iter().find(|f| f.rule == "SK059-R02").unwrap();
        assert_eq!(f.severity, Severity::High);
        let facts = Facts {
            test_files: 1,
            ..Facts::default()
        };
        let low = eval(&facts, &[]);
        assert_eq!(
            low.iter().find(|f| f.rule == "SK059-R02").unwrap().severity,
            Severity::Low
        );
        let facts = Facts {
            test_files: 1,
            has_coverage: true,
            ..Facts::default()
        };
        assert!(!has(&eval(&facts, &[]), "SK059-R02"));
    }

    #[test]
    fn r03() {
        let facts = Facts {
            manifests: vec!["package.json".to_string()],
            ..Facts::default()
        };
        let stale = vec![
            commit("a", 1_000_000_000, &["package.json"]),
            commit("b", 1_700_000_000, &["x"]),
        ];
        let out = eval(&facts, &stale);
        assert!(
            out.iter()
                .any(|f| f.rule == "SK059-R03" && f.message.contains("2001-09-09"))
        );
        let fresh = vec![
            commit("a", 1_699_000_000, &["package.json"]),
            commit("b", 1_700_000_000, &["x"]),
        ];
        assert!(!has(&eval(&facts, &fresh), "SK059-R03"));
        assert!(!has(&eval(&facts, &[]), "SK059-R03"));
    }

    #[test]
    fn r04() {
        let mut facts = Facts::default();
        facts.sources.push(SourceFile {
            path: "big.rs".to_string(),
            lines: 2001,
        });
        facts.sources.push(SourceFile {
            path: "ok.rs".to_string(),
            lines: 2000,
        });
        let out = eval(&facts, &[]);
        let giant: Vec<_> = out.iter().filter(|f| f.rule == "SK059-R04").collect();
        assert_eq!(giant.len(), 1);
        assert_eq!(giant[0].path.as_deref(), Some("big.rs"));

        let mut hot = Facts::default();
        for p in ["src/hot.rs", "notes.md", "cold.rs"] {
            hot.file_set.insert(p.to_string());
        }
        let mut commits: Vec<Commit> = (0..12)
            .map(|i| commit("a", i, &["src/hot.rs", "notes.md"]))
            .collect();
        commits.push(commit("b", 20, &["cold.rs"]));
        let out = eval(&hot, &commits);
        let paths: Vec<_> = out
            .iter()
            .filter(|f| f.rule == "SK059-R04")
            .filter_map(|f| f.path.clone())
            .collect();
        assert_eq!(paths, vec!["src/hot.rs".to_string()]);
        let calm: Vec<Commit> = (0..12).map(|i| commit("a", i, &["cold.rs"])).collect();
        let mut cold = Facts::default();
        cold.file_set.insert("src/hot.rs".to_string());
        assert!(!has(&eval(&cold, &calm), "SK059-R04"));
    }

    #[test]
    fn r05() {
        assert!(has(&eval(&Facts::default(), &[]), "SK059-R05"));
        let readme = Facts {
            has_readme: true,
            ..Facts::default()
        };
        assert!(!has(&eval(&readme, &[]), "SK059-R05"));
        let build = Facts {
            has_build: true,
            ..Facts::default()
        };
        assert!(!has(&eval(&build, &[]), "SK059-R05"));
    }

    #[test]
    fn r06() {
        let facts = Facts {
            secret_paths: vec!["config.txt".to_string()],
            ..Facts::default()
        };
        let commits = vec![commit("a", 1, &["config.txt"])];
        assert!(has(&eval(&facts, &commits), "SK059-R06"));
        assert!(!has(
            &eval(&facts, &[commit("a", 1, &["other"])]),
            "SK059-R06"
        ));
    }

    #[test]
    fn r07() {
        assert!(has(&eval(&Facts::default(), &[]), "SK059-R07"));
        let odd = Facts {
            license: License::Unrecognised,
            ..Facts::default()
        };
        assert!(has(&eval(&odd, &[]), "SK059-R07"));
        let ok = Facts {
            license: License::Recognised,
            ..Facts::default()
        };
        assert!(!has(&eval(&ok, &[]), "SK059-R07"));
    }

    #[test]
    fn verdicts() {
        let mk = |s: Severity| finding("x", s, None, String::new());
        assert_eq!(verdict(&[]), "buy");
        assert_eq!(verdict(&[mk(Severity::Medium)]), "buy");
        assert_eq!(
            verdict(&[mk(Severity::Medium), mk(Severity::Medium)]),
            "buy-with-conditions"
        );
        assert_eq!(verdict(&[mk(Severity::High)]), "buy-with-conditions");
        assert_eq!(
            verdict(&[mk(Severity::High), mk(Severity::High)]),
            "do-not-buy"
        );
        assert!(has_high(&[mk(Severity::High)]));
        assert!(!has_high(&[mk(Severity::Low)]));
        assert_eq!(Severity::Low.as_str(), "low");
        assert_eq!(RULES.len(), 7);
    }
}
