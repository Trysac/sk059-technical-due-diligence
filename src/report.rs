//! JSON and Markdown output.

use std::fmt::Write;

use crate::cost::{Assumptions, Cost};
use crate::git::{Stats, iso_date};
use crate::json::Json;
use crate::rules::{Finding, RULES, verdict};
use crate::scan::Facts;

fn date_of(stats: &Stats, t: i64) -> String {
    if stats.commits == 0 {
        "none".to_string()
    } else {
        iso_date(t)
    }
}

fn metrics(facts: &Facts, stats: &Stats) -> Vec<(&'static str, Json)> {
    vec![
        ("source_files", Json::num(facts.sources.len())),
        ("source_lines", Json::num(facts.source_lines())),
        ("test_files", Json::num(facts.test_files)),
        ("coverage_config", Json::Bool(facts.has_coverage)),
        ("dependency_files", Json::num(facts.manifests.len())),
        ("has_readme", Json::Bool(facts.has_readme)),
        ("has_build_file", Json::Bool(facts.has_build)),
        ("license", Json::s(facts.license.as_str())),
        ("commits", Json::num(stats.commits)),
        ("authors", Json::num(stats.authors)),
        ("bus_factor", Json::num(stats.bus_factor)),
        (
            "top_author_share_percent",
            Json::num(stats.top_share_percent()),
        ),
        ("first_commit", Json::Str(date_of(stats, stats.first))),
        ("last_commit", Json::Str(date_of(stats, stats.last))),
    ]
}

fn risk_json(f: &Finding) -> Json {
    let mut fields = vec![
        ("rule", Json::s(f.rule)),
        ("severity", Json::s(f.severity.as_str())),
    ];
    if let Some(p) = &f.path {
        fields.push(("path", Json::s(p)));
    }
    fields.push(("message", Json::s(&f.message)));
    Json::Obj(fields)
}

fn cost_json(a: &Assumptions, c: &Cost) -> Json {
    Json::Obj(vec![
        ("currency", Json::s("USD")),
        ("low", Json::num(c.low)),
        ("expected", Json::num(c.expected)),
        ("high", Json::num(c.high)),
        (
            "hours",
            Json::Obj(vec![
                ("maintenance_per_year", Json::num(c.maintenance_hours)),
                ("remediation", Json::num(c.remediation_hours)),
                ("total", Json::num(c.total_hours)),
            ]),
        ),
        (
            "assumptions",
            Json::Obj(
                a.entries()
                    .iter()
                    .map(|(k, v)| (*k, Json::num(*v)))
                    .collect(),
            ),
        ),
        (
            "note",
            Json::s(
                "Planning range for the first 12 months from the stated assumptions, not a quote.",
            ),
        ),
    ])
}

pub fn scan_json(
    facts: &Facts,
    stats: &Stats,
    findings: &[Finding],
    a: &Assumptions,
    c: &Cost,
) -> Json {
    Json::Obj(vec![
        ("tool", Json::s("technical-due-diligence")),
        ("metrics", Json::Obj(metrics(facts, stats))),
        ("risks", Json::Arr(findings.iter().map(risk_json).collect())),
        ("cost_range", cost_json(a, c)),
        ("verdict", Json::s(verdict(findings))),
    ])
}

pub fn scan_md(
    facts: &Facts,
    stats: &Stats,
    findings: &[Finding],
    a: &Assumptions,
    c: &Cost,
) -> String {
    let mut out = String::from("# Technical due diligence\n\n## Verdict\n\n");
    out.push_str(verdict(findings));
    out.push_str("\n\n## Metrics\n\n");
    for (k, v) in metrics(facts, stats) {
        let _ = writeln!(out, "- {k}: {}", v.text());
    }
    out.push_str("\n## Risks\n\n");
    if findings.is_empty() {
        out.push_str("No risks found.\n");
    }
    for f in findings {
        let place = f.path.as_ref().map_or(String::new(), |p| format!(" ({p})"));
        let _ = writeln!(
            out,
            "- [{}] {}{place}: {}",
            f.severity.as_str().to_uppercase(),
            f.rule,
            f.message
        );
    }
    out.push_str("\n## Continuity cost range\n\n");
    let _ = writeln!(
        out,
        "- Range (USD, first 12 months): {} to {} (central estimate {})",
        c.low, c.high, c.expected
    );
    let _ = writeln!(
        out,
        "- Hours: {} maintenance per year plus {} remediation, {} in total",
        c.maintenance_hours, c.remediation_hours, c.total_hours
    );
    out.push_str("\n### Assumptions\n\n");
    for (k, v) in a.entries() {
        let _ = writeln!(out, "- {k}: {v}");
    }
    out.push_str("\nThis is a planning range from the stated assumptions, not a quote.\n");
    out
}

pub fn busfactor_json(stats: &Stats) -> Json {
    Json::Obj(vec![
        ("bus_factor", Json::num(stats.bus_factor)),
        ("commits", Json::num(stats.commits)),
        ("authors", Json::num(stats.authors)),
        (
            "top_author_share_percent",
            Json::num(stats.top_share_percent()),
        ),
        (
            "risk",
            Json::Bool(stats.commits > 0 && stats.bus_factor == 1),
        ),
    ])
}

pub fn busfactor_md(stats: &Stats) -> String {
    format!(
        "# Bus factor\n\n- Bus factor: {}\n- Commits: {}\n- Authors: {}\n- Top author share: {}%\n",
        stats.bus_factor,
        stats.commits,
        stats.authors,
        stats.top_share_percent()
    )
}

pub fn rules_json() -> Json {
    let rules = RULES
        .iter()
        .map(|r| {
            Json::Obj(vec![
                ("id", Json::s(r.id)),
                ("title", Json::s(r.title)),
                ("severity", Json::s(r.severity.as_str())),
                ("summary", Json::s(r.summary)),
            ])
        })
        .collect();
    Json::Obj(vec![("rules", Json::Arr(rules))])
}

pub fn rules_md() -> String {
    let mut out = String::from("# Rules\n\n");
    for r in &RULES {
        let _ = writeln!(
            out,
            "- {} ({}): {}. {}",
            r.id,
            r.severity.as_str(),
            r.title,
            r.summary
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cost::estimate;
    use crate::rules::{Finding, Severity};

    #[test]
    fn renders_empty_and_busy_reports() {
        let facts = Facts::default();
        let stats = Stats::default();
        let a = Assumptions::default();
        let c = estimate(&a, 0, &[]);
        let json = scan_json(&facts, &stats, &[], &a, &c).render();
        assert!(json.contains(r#""risks": []"#));
        assert!(json.contains(r#""first_commit": "none""#));
        assert!(scan_md(&facts, &stats, &[], &a, &c).contains("No risks found."));
        let f = Finding {
            rule: "SK059-R06",
            severity: Severity::High,
            path: Some("a.txt".to_string()),
            message: "m".to_string(),
        };
        let md = scan_md(&facts, &stats, std::slice::from_ref(&f), &a, &c);
        assert!(md.contains("- [HIGH] SK059-R06 (a.txt): m"));
        assert!(risk_json(&f).render().contains(r#""path": "a.txt""#));
    }

    #[test]
    fn bus_factor_and_rules_output() {
        let stats = Stats {
            commits: 2,
            authors: 1,
            bus_factor: 1,
            top_commits: 2,
            first: 0,
            last: 0,
        };
        assert!(busfactor_json(&stats).render().contains(r#""risk": true"#));
        assert!(busfactor_md(&stats).contains("- Top author share: 100%"));
        assert_eq!(rules_json().render().matches("SK059-R0").count(), 7);
        assert_eq!(rules_md().matches("SK059-R0").count(), 7);
    }
}
