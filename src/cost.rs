//! Continuity cost model: a range computed from explicit, overridable assumptions.

use crate::Error;
use crate::rules::{Finding, Severity};

const MAX_BYTES: usize = 64 * 1024;
const MAX_VALUE: u64 = 1_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assumptions {
    pub hourly_rate: u64,
    pub hours_per_kloc_year: u64,
    pub hours_high: u64,
    pub hours_medium: u64,
    pub hours_low: u64,
    pub low_permille: u64,
    pub high_permille: u64,
}

impl Default for Assumptions {
    fn default() -> Self {
        Self {
            hourly_rate: 75,
            hours_per_kloc_year: 6,
            hours_high: 40,
            hours_medium: 16,
            hours_low: 4,
            low_permille: 700,
            high_permille: 1600,
        }
    }
}

impl Assumptions {
    pub fn entries(&self) -> [(&'static str, u64); 7] {
        [
            ("hourly_rate", self.hourly_rate),
            ("hours_per_kloc_year", self.hours_per_kloc_year),
            ("hours_high", self.hours_high),
            ("hours_medium", self.hours_medium),
            ("hours_low", self.hours_low),
            ("low_permille", self.low_permille),
            ("high_permille", self.high_permille),
        ]
    }
}

fn err(line: usize, msg: &str) -> Error {
    Error::Assumptions(format!("line {}: {msg}", line + 1))
}

/// Parses a flat `key: whole number` assumptions file; unknown keys are rejected.
pub fn parse(text: &str) -> Result<Assumptions, Error> {
    if text.len() > MAX_BYTES {
        return Err(Error::Limit("assumptions file too large".to_string()));
    }
    let mut a = Assumptions::default();
    for (n, raw) in text.lines().enumerate() {
        let line = raw.split_once('#').map_or(raw, |(head, _)| head).trim();
        if line.is_empty() {
            continue;
        }
        let (key, val) = line
            .split_once(':')
            .ok_or_else(|| err(n, "expected key: value"))?;
        let value: u64 = val
            .trim()
            .parse()
            .map_err(|_| err(n, "value must be a whole number"))?;
        if value > MAX_VALUE {
            return Err(err(n, "value too large"));
        }
        match key.trim() {
            "hourly_rate" => a.hourly_rate = value,
            "hours_per_kloc_year" => a.hours_per_kloc_year = value,
            "hours_high" => a.hours_high = value,
            "hours_medium" => a.hours_medium = value,
            "hours_low" => a.hours_low = value,
            "low_permille" => a.low_permille = value,
            "high_permille" => a.high_permille = value,
            _ => return Err(err(n, "unknown key")),
        }
    }
    if a.low_permille > 1000 || a.high_permille < 1000 {
        return Err(Error::Assumptions(
            "low_permille must be at most 1000 and high_permille at least 1000".to_string(),
        ));
    }
    Ok(a)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cost {
    pub maintenance_hours: u64,
    pub remediation_hours: u64,
    pub total_hours: u64,
    pub low: u64,
    pub expected: u64,
    pub high: u64,
}

/// Maintenance hours scale with source size; remediation hours come from the findings.
pub fn estimate(a: &Assumptions, source_lines: usize, findings: &[Finding]) -> Cost {
    let lines = u64::try_from(source_lines).unwrap_or(u64::MAX);
    let maintenance = lines.saturating_mul(a.hours_per_kloc_year) / 1000;
    let remediation = findings.iter().fold(0u64, |sum, f| {
        sum.saturating_add(match f.severity {
            Severity::High => a.hours_high,
            Severity::Medium => a.hours_medium,
            Severity::Low => a.hours_low,
        })
    });
    let total = maintenance.saturating_add(remediation);
    let expected = total.saturating_mul(a.hourly_rate);
    Cost {
        maintenance_hours: maintenance,
        remediation_hours: remediation,
        total_hours: total,
        low: expected.saturating_mul(a.low_permille) / 1000,
        expected,
        high: expected.saturating_mul(a.high_permille) / 1000,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn high() -> Finding {
        Finding {
            rule: "SK059-R01",
            severity: Severity::High,
            path: None,
            message: String::new(),
        }
    }

    #[test]
    fn estimates_range() {
        let c = estimate(&Assumptions::default(), 10_000, &[high()]);
        assert_eq!(
            (c.maintenance_hours, c.remediation_hours, c.total_hours),
            (60, 40, 100)
        );
        assert_eq!((c.low, c.expected, c.high), (5250, 7500, 12_000));
        let custom = Assumptions {
            hourly_rate: 150,
            ..Assumptions::default()
        };
        assert_eq!(estimate(&custom, 10_000, &[high()]).expected, 15_000);
        let zero = estimate(&Assumptions::default(), 0, &[]);
        assert_eq!(zero.expected, 0);
    }

    #[test]
    fn mixed_severities() {
        let mk = |s| Finding {
            rule: "x",
            severity: s,
            path: None,
            message: String::new(),
        };
        let c = estimate(
            &Assumptions::default(),
            0,
            &[mk(Severity::Medium), mk(Severity::Low)],
        );
        assert_eq!(c.remediation_hours, 20);
    }

    #[test]
    fn parses_assumptions() {
        let text = "# rates\nhourly_rate: 150\nhours_low: 2 # small\n\nlow_permille: 500\nhigh_permille: 2000\nhours_high: 50\nhours_medium: 20\nhours_per_kloc_year: 8\n";
        let a = parse(text).unwrap();
        assert_eq!(a.hourly_rate, 150);
        assert_eq!(a.hours_low, 2);
        assert_eq!(a.low_permille, 500);
        assert_eq!(a.entries()[0], ("hourly_rate", 150));
        assert_eq!(parse("").unwrap(), Assumptions::default());
    }

    #[test]
    fn rejects_bad_assumptions() {
        for bad in [
            "hourly_rate 5",
            "hourly_rate: x",
            "nope: 1",
            "hourly_rate: 2000000",
            "low_permille: 1200",
            "high_permille: 900",
        ] {
            assert!(matches!(parse(bad), Err(Error::Assumptions(_))), "{bad}");
        }
        assert!(matches!(
            parse(&"#".repeat(MAX_BYTES + 1)),
            Err(Error::Limit(_))
        ));
    }
}
