//! Working tree scan: facts about files, tests, build, license and secret-like files.

use std::collections::BTreeSet;
use std::fs;
use std::io::Read;
use std::path::Path;

use crate::Error;
use crate::patterns::Patterns;

const MAX_FILES: usize = 100_000;
const MAX_DEPTH: usize = 40;
const MAX_READ: u64 = 1024 * 1024;
const SKIP_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "vendor",
    "__pycache__",
    ".venv",
    "venv",
];
const SOURCE_EXTS: &[&str] = &[
    "rs", "py", "js", "ts", "tsx", "jsx", "go", "java", "kt", "cs", "rb", "php", "c", "h", "cpp",
    "hpp", "scala", "ex", "exs", "dart", "swift", "mjs",
];
const BUILD_FILES: &[&str] = &[
    "makefile",
    "package.json",
    "cargo.toml",
    "go.mod",
    "pyproject.toml",
    "setup.py",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "gemfile",
    "composer.json",
    "cmakelists.txt",
    "mix.exs",
    "pubspec.yaml",
    "build.sbt",
    "justfile",
    "meson.build",
];
const MANIFESTS: &[&str] = &[
    "cargo.toml",
    "cargo.lock",
    "package.json",
    "package-lock.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "requirements.txt",
    "pyproject.toml",
    "poetry.lock",
    "go.mod",
    "go.sum",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "gemfile",
    "gemfile.lock",
    "composer.json",
    "composer.lock",
    "mix.exs",
    "mix.lock",
    "pubspec.yaml",
    "build.sbt",
];
const COVERAGE_FILES: &[&str] = &[
    ".coveragerc",
    "codecov.yml",
    ".codecov.yml",
    "lcov.info",
    "coverage.xml",
    "tarpaulin.toml",
    ".nycrc",
    "jest.config.js",
    "jest.config.ts",
    "coverlet.json",
];
const TEST_DIRS: &[&str] = &["tests", "test", "__tests__", "spec", "specs"];
const LICENSE_KEYWORDS: &[&str] = &[
    "mit license",
    "apache license",
    "gnu general public",
    "gnu lesser general public",
    "gnu affero",
    "bsd license",
    "redistribution and use in source and binary forms",
    "mozilla public license",
    "isc license",
    "the unlicense",
    "creative commons",
    "permission is hereby granted",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum License {
    #[default]
    Missing,
    Unrecognised,
    Recognised,
}

impl License {
    pub fn as_str(self) -> &'static str {
        match self {
            License::Missing => "missing",
            License::Unrecognised => "unrecognised",
            License::Recognised => "recognised",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SourceFile {
    pub path: String,
    pub lines: usize,
}

#[derive(Debug, Default)]
pub struct Facts {
    pub file_set: BTreeSet<String>,
    pub sources: Vec<SourceFile>,
    pub test_files: usize,
    pub has_coverage: bool,
    pub has_readme: bool,
    pub has_build: bool,
    pub license: License,
    pub manifests: Vec<String>,
    pub secret_paths: Vec<String>,
}

impl Facts {
    pub fn source_lines(&self) -> usize {
        self.sources.iter().map(|s| s.lines).sum()
    }
}

fn count_lines(bytes: &[u8]) -> usize {
    let n = bytes
        .iter()
        .fold(0, |acc, &b| acc + usize::from(b == b'\n'));
    if bytes.last().is_some_and(|&b| b != b'\n') {
        n + 1
    } else {
        n
    }
}

fn stream_lines(path: &Path) -> usize {
    let Ok(mut file) = fs::File::open(path) else {
        return 0;
    };
    let mut buf = vec![0u8; 65_536];
    let mut n = 0;
    let mut last = b'\n';
    loop {
        match file.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(k) => {
                n += buf[..k]
                    .iter()
                    .fold(0, |acc, &b| acc + usize::from(b == b'\n'));
                last = buf[k - 1];
            }
        }
    }
    if last == b'\n' { n } else { n + 1 }
}

fn is_source(lower: &str) -> bool {
    lower
        .rsplit_once('.')
        .is_some_and(|(_, ext)| SOURCE_EXTS.contains(&ext))
}

fn is_test_path(rel: &str, lower: &str) -> bool {
    let mut parts: Vec<&str> = rel.split('/').collect();
    parts.pop();
    if parts
        .iter()
        .any(|p| TEST_DIRS.iter().any(|t| p.eq_ignore_ascii_case(t)))
    {
        return true;
    }
    lower.starts_with("test_")
        || ["_test.", ".test.", ".spec.", "_spec."]
            .iter()
            .any(|m| lower.contains(m))
        || lower.ends_with("test.java")
        || lower.ends_with("test.kt")
        || lower.ends_with("tests.cs")
}

fn classify_license(path: &Path) -> License {
    let small = fs::metadata(path).is_ok_and(|m| m.len() <= MAX_READ);
    let bytes = if small { fs::read(path).ok() } else { None };
    match bytes {
        Some(b) => {
            let text = String::from_utf8_lossy(&b).to_ascii_lowercase();
            if LICENSE_KEYWORDS.iter().any(|k| text.contains(k)) {
                License::Recognised
            } else {
                License::Unrecognised
            }
        }
        None => License::Unrecognised,
    }
}

fn root_checks(f: &mut Facts, path: &Path, lower: &str) {
    if lower.starts_with("readme") {
        f.has_readme = true;
    }
    if BUILD_FILES.contains(&lower) {
        f.has_build = true;
    }
    if ["license", "licence", "copying"]
        .iter()
        .any(|p| lower.starts_with(*p))
    {
        f.license = f.license.max(classify_license(path));
    }
}

fn scan_bytes(bytes: &[u8], patterns: &Patterns) -> bool {
    if bytes.contains(&0) {
        return false;
    }
    std::str::from_utf8(bytes).is_ok_and(|t| patterns.content_matches(t))
}

fn visit(f: &mut Facts, path: &Path, rel: &str, name: &str, depth: usize, patterns: &Patterns) {
    let lower = name.to_ascii_lowercase();
    f.file_set.insert(rel.to_string());
    if depth == 0 {
        root_checks(f, path, &lower);
    }
    if is_test_path(rel, &lower) {
        f.test_files += 1;
    }
    if COVERAGE_FILES.contains(&lower.as_str()) {
        f.has_coverage = true;
    }
    if MANIFESTS.contains(&lower.as_str()) {
        f.manifests.push(rel.to_string());
    }
    let mut secret = patterns.path_matches(&lower);
    let source = is_source(&lower);
    let size = fs::metadata(path).map_or(0, |m| m.len());
    if size <= MAX_READ {
        if let Ok(bytes) = fs::read(path) {
            if source {
                f.sources.push(SourceFile {
                    path: rel.to_string(),
                    lines: count_lines(&bytes),
                });
            }
            if !secret {
                secret = scan_bytes(&bytes, patterns);
            }
        }
    } else if source {
        f.sources.push(SourceFile {
            path: rel.to_string(),
            lines: stream_lines(path),
        });
    }
    if secret {
        f.secret_paths.push(rel.to_string());
    }
}

/// Walks the working tree (no symlinks, bounded depth and file count) and collects facts.
pub fn scan(root: &Path, patterns: &Patterns) -> Result<Facts, Error> {
    let mut facts = Facts::default();
    let mut stack = vec![(root.to_path_buf(), String::new(), 0usize)];
    let mut seen = 0usize;
    while let Some((dir, prefix, depth)) = stack.pop() {
        let read = match fs::read_dir(&dir) {
            Ok(r) => r,
            Err(_) if depth == 0 => {
                return Err(Error::Io("cannot read repository directory".to_string()));
            }
            Err(_) => continue,
        };
        let mut entries: Vec<_> = read.filter_map(Result::ok).collect();
        entries.sort_by_key(fs::DirEntry::file_name);
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            let rel = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            if ft.is_dir() {
                if SKIP_DIRS.contains(&name.as_str()) {
                    continue;
                }
                if depth + 1 > MAX_DEPTH {
                    return Err(Error::Limit("directory tree too deep".to_string()));
                }
                stack.push((entry.path(), rel, depth + 1));
            } else if ft.is_file() {
                seen += 1;
                if seen > MAX_FILES {
                    return Err(Error::Limit("too many files".to_string()));
                }
                visit(&mut facts, &entry.path(), &rel, &name, depth, patterns);
            }
        }
    }
    facts.sources.sort_by(|a, b| a.path.cmp(&b.path));
    facts.manifests.sort();
    facts.secret_paths.sort();
    Ok(facts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::patterns::builtin;
    use std::path::PathBuf;

    struct Tmp(PathBuf);

    impl Tmp {
        fn new(tag: &str) -> Self {
            let p = std::env::temp_dir().join(format!("tdd-scan-{tag}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).unwrap();
            Tmp(p)
        }
        fn put(&self, rel: &str, body: &[u8]) {
            let f = self.0.join(rel);
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, body).unwrap();
        }
    }

    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn collects_facts() {
        let t = Tmp::new("facts");
        t.put("README.md", b"# x\n");
        t.put("LICENSE", b"MIT License\n");
        t.put("Makefile", b"all:\n");
        t.put("src/a.rs", b"fn a() {}\nfn b() {}\nfn c() {}");
        t.put("tests/t.rs", b"x\n");
        t.put("codecov.yml", b"c: 1\n");
        t.put("package.json", b"{}");
        t.put(".env", b"A=1");
        t.put(
            "config.txt",
            concat!("k = AKIA", "IOSFODNN7EXAMPLE").as_bytes(),
        );
        t.put("node_modules/x/.env", b"A=1");
        t.put("note.txt", b"AKIAshort");
        t.put("blob.bin", &[0u8, 1, 2]);
        let f = scan(&t.0, &builtin()).unwrap();
        assert!(f.has_readme && f.has_build && f.has_coverage);
        assert_eq!(f.license, License::Recognised);
        assert_eq!(f.test_files, 1);
        assert_eq!(f.manifests, vec!["package.json".to_string()]);
        assert_eq!(
            f.secret_paths,
            vec![".env".to_string(), "config.txt".to_string()]
        );
        let srcs: Vec<(&str, usize)> = f
            .sources
            .iter()
            .map(|s| (s.path.as_str(), s.lines))
            .collect();
        assert_eq!(srcs, vec![("src/a.rs", 3), ("tests/t.rs", 1)]);
        assert_eq!(f.source_lines(), 4);
        assert!(!f.file_set.contains("node_modules/x/.env"));
    }

    #[test]
    fn negative_facts() {
        let t = Tmp::new("neg");
        t.put("LICENSE", b"all rights reserved");
        t.put("src/main.rs", b"fn main() {}\n");
        let f = scan(&t.0, &builtin()).unwrap();
        assert!(!f.has_readme && !f.has_build && !f.has_coverage);
        assert_eq!(f.license, License::Unrecognised);
        assert_eq!(f.test_files, 0);
        assert_eq!(f.secret_paths.len(), 0);
        let empty = Tmp::new("empty");
        assert_eq!(
            scan(&empty.0, &builtin()).unwrap().license,
            License::Missing
        );
    }

    #[test]
    fn big_source_is_streamed() {
        let t = Tmp::new("big");
        t.put("big.rs", "x\n".repeat(600_000).as_bytes());
        let f = scan(&t.0, &builtin()).unwrap();
        assert_eq!(f.sources[0].lines, 600_000);
        t.put("big2.rs", format!("{}y", "x\n".repeat(600_000)).as_bytes());
        let f = scan(&t.0, &builtin()).unwrap();
        assert_eq!(f.sources[1].lines, 600_001);
        assert_eq!(stream_lines(&t.0.join("missing")), 0);
    }

    #[test]
    fn depth_limit_and_missing_root() {
        let t = Tmp::new("deep");
        let mut rel = String::new();
        for _ in 0..=MAX_DEPTH {
            rel.push_str("d/");
        }
        t.put(&format!("{rel}f.txt"), b"x");
        assert!(matches!(scan(&t.0, &builtin()), Err(Error::Limit(_))));
        assert!(matches!(
            scan(&t.0.join("nope"), &builtin()),
            Err(Error::Io(_))
        ));
    }

    #[test]
    fn test_path_heuristics() {
        assert!(is_test_path("src/foo_test.go", "foo_test.go"));
        assert!(is_test_path("a/spec/x.rb", "x.rb"));
        assert!(is_test_path("test_x.py", "test_x.py"));
        assert!(is_test_path("web/app.spec.ts", "app.spec.ts"));
        assert!(!is_test_path("latest.txt", "latest.txt"));
        assert!(!is_test_path("src/contest.rs", "contest.rs"));
        assert_eq!(count_lines(b""), 0);
        assert_eq!(License::Missing.as_str(), "missing");
    }
}
