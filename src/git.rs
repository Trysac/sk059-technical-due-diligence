//! Git history: commits, authors, bus factor, churn.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use crate::Error;

const MAX_OUTPUT: usize = 64 * 1024 * 1024;
const MAX_COMMITS: &str = "--max-count=100000";
const SEP: char = '\u{1}';

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub author: String,
    pub time: i64,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Stats {
    pub commits: usize,
    pub authors: usize,
    pub bus_factor: usize,
    pub top_commits: usize,
    pub first: i64,
    pub last: i64,
}

impl Stats {
    pub fn top_share_percent(&self) -> usize {
        (self.top_commits * 100)
            .checked_div(self.commits)
            .unwrap_or(0)
    }
}

/// Reads the non-merge history of the repository with `git log` (read only, no network).
pub fn read_history(repo: &Path) -> Result<Vec<Commit>, Error> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args([
            "-c",
            "core.quotepath=off",
            "log",
            "--no-color",
            "--no-merges",
            "--name-only",
            MAX_COMMITS,
            "--format=%x01%an%x01%at",
        ])
        .output()
        .map_err(|_| Error::Git("could not run git".to_string()))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        if err.contains("does not have any commits") {
            return Ok(Vec::new());
        }
        return Err(Error::Git("git log failed".to_string()));
    }
    if out.stdout.len() > MAX_OUTPUT {
        return Err(Error::Limit("git history output too large".to_string()));
    }
    Ok(parse_log(&String::from_utf8_lossy(&out.stdout)))
}

fn parse_header(h: &str) -> Option<Commit> {
    let (name, at) = h.rsplit_once(SEP)?;
    let time = at.trim().parse().ok()?;
    let author = name.trim().to_lowercase();
    Some(Commit {
        author: if author.is_empty() {
            "unknown".to_string()
        } else {
            author
        },
        time,
        files: Vec::new(),
    })
}

pub fn parse_log(text: &str) -> Vec<Commit> {
    let mut out = Vec::new();
    let mut cur: Option<Commit> = None;
    for line in text.lines() {
        if let Some(h) = line.strip_prefix(SEP) {
            if let Some(c) = cur.take() {
                out.push(c);
            }
            cur = parse_header(h);
        } else if !line.trim().is_empty()
            && let Some(c) = cur.as_mut()
        {
            c.files.push(line.to_string());
        }
    }
    if let Some(c) = cur {
        out.push(c);
    }
    out
}

/// Fewest authors whose commits cover at least half of all commits.
pub fn bus_factor(sorted_desc: &[usize]) -> usize {
    let total: usize = sorted_desc.iter().sum();
    if total == 0 {
        return 0;
    }
    let mut acc = 0;
    for (i, c) in sorted_desc.iter().enumerate() {
        acc += c;
        if acc * 2 >= total {
            return i + 1;
        }
    }
    sorted_desc.len()
}

pub fn stats(commits: &[Commit]) -> Stats {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for c in commits {
        *counts.entry(c.author.as_str()).or_default() += 1;
    }
    let mut v: Vec<usize> = counts.values().copied().collect();
    v.sort_unstable_by(|a, b| b.cmp(a));
    Stats {
        commits: commits.len(),
        authors: v.len(),
        bus_factor: bus_factor(&v),
        top_commits: v.first().copied().unwrap_or(0),
        first: commits.iter().map(|c| c.time).min().unwrap_or(0),
        last: commits.iter().map(|c| c.time).max().unwrap_or(0),
    }
}

/// Latest commit time per file path.
pub fn last_touch(commits: &[Commit]) -> BTreeMap<String, i64> {
    let mut map: BTreeMap<String, i64> = BTreeMap::new();
    for c in commits {
        for f in &c.files {
            let e = map.entry(f.clone()).or_insert(c.time);
            if c.time > *e {
                *e = c.time;
            }
        }
    }
    map
}

/// Number of commits touching each file path.
pub fn churn(commits: &[Commit]) -> BTreeMap<String, usize> {
    let mut map: BTreeMap<String, usize> = BTreeMap::new();
    for c in commits {
        for f in &c.files {
            *map.entry(f.clone()).or_default() += 1;
        }
    }
    map
}

/// Formats a unix timestamp as a UTC calendar date (YYYY-MM-DD).
pub fn iso_date(ts: i64) -> String {
    let z = ts.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn commit(author: &str, time: i64, files: &[&str]) -> Commit {
        Commit {
            author: author.to_string(),
            time,
            files: files.iter().map(ToString::to_string).collect(),
        }
    }

    #[test]
    fn parses_log() {
        let text =
            "\u{1}Alice\u{1}100\n\nsrc/a.rs\nb.rs\n\u{1}garbage\nignored.rs\n\u{1}\u{1}200\nc.rs\n";
        let commits = parse_log(text);
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0], commit("alice", 100, &["src/a.rs", "b.rs"]));
        assert_eq!(commits[1], commit("unknown", 200, &["c.rs"]));
        assert_eq!(parse_log("").len(), 0);
    }

    #[test]
    fn bus_factor_cases() {
        assert_eq!(bus_factor(&[10]), 1);
        assert_eq!(bus_factor(&[2, 2, 2]), 2);
        assert_eq!(bus_factor(&[6, 4]), 1);
        assert_eq!(bus_factor(&[1, 1, 1, 1]), 2);
        assert_eq!(bus_factor(&[]), 0);
    }

    #[test]
    fn stats_summary() {
        let commits = vec![
            commit("a", 300, &[]),
            commit("a", 100, &[]),
            commit("b", 200, &[]),
        ];
        let s = stats(&commits);
        assert_eq!((s.commits, s.authors, s.bus_factor), (3, 2, 1));
        assert_eq!((s.first, s.last, s.top_commits), (100, 300, 2));
        assert_eq!(s.top_share_percent(), 66);
        assert_eq!(stats(&[]).top_share_percent(), 0);
    }

    #[test]
    fn touch_and_churn() {
        let commits = vec![
            commit("a", 5, &["x", "y"]),
            commit("b", 9, &["x"]),
            commit("c", 7, &["x"]),
        ];
        assert_eq!(last_touch(&commits)["x"], 9);
        assert_eq!(last_touch(&commits)["y"], 5);
        assert_eq!(churn(&commits)["x"], 3);
    }

    #[test]
    fn dates() {
        assert_eq!(iso_date(0), "1970-01-01");
        assert_eq!(iso_date(1_700_000_000), "2023-11-14");
        assert_eq!(iso_date(951_782_400), "2000-02-29");
    }

    proptest! {
        #[test]
        fn bus_factor_is_bounded(mut v in prop::collection::vec(1usize..100, 1..20)) {
            v.sort_unstable_by(|a, b| b.cmp(a));
            let bf = bus_factor(&v);
            let total: usize = v.iter().sum();
            prop_assert!(bf >= 1 && bf <= v.len());
            prop_assert!(v[..bf].iter().sum::<usize>() * 2 >= total);
        }
    }
}
