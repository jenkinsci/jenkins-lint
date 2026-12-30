//! `.jenkins-lint.yml`: settings for the files under its directory, up to
//! the next config file down.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_saphyr::Spanned;

use crate::rules::{self, Confidence, Persona, Severity};
use crate::steps;

pub const FILE_NAMES: [&str; 2] = [".jenkins-lint.yml", ".jenkins-lint.yaml"];

const KEYS: &[&str] = &[
    "persona",
    "min-severity",
    "min-confidence",
    "include",
    "skip",
    "steps",
    "plugins",
    "baseline",
    "rules",
];
const RULE_KEYS: &[&str] = &["disable", "ignore"];

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum PersonaValue {
    Regular,
    Pedantic,
    Auditor,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Level {
    Low,
    Medium,
    High,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct File {
    persona: Option<PersonaValue>,
    min_severity: Option<Level>,
    min_confidence: Option<Level>,
    #[serde(default)]
    include: Vec<String>,
    #[serde(default)]
    skip: Vec<String>,
    #[serde(default)]
    steps: Vec<String>,
    plugins: Option<String>,
    baseline: Option<String>,
    #[serde(default)]
    rules: BTreeMap<String, Spanned<RuleFile>>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RuleFile {
    #[serde(default)]
    disable: bool,
    #[serde(default)]
    ignore: Vec<String>,
}

/// A config file, read and checked. Paths in it are relative to `dir`.
#[derive(Debug, Clone)]
pub struct Config {
    pub path: PathBuf,
    pub dir: PathBuf,
    pub persona: Option<Persona>,
    pub min_severity: Option<Severity>,
    pub min_confidence: Option<Confidence>,
    pub include: Vec<String>,
    pub skip: Vec<String>,
    pub steps: Vec<PathBuf>,
    pub plugins: Option<PathBuf>,
    pub baseline: Option<PathBuf>,
    /// The rules turned off in every file.
    pub disable: Vec<&'static str>,
    /// A rule and a glob of the files where it is off.
    pub ignore: Vec<(&'static str, String)>,
}

/// The config file in `dir`, if there is one. Both names is an error.
pub fn in_dir(dir: &Path) -> Result<Option<PathBuf>, String> {
    let found: Vec<PathBuf> = FILE_NAMES.iter().map(|n| dir.join(n)).filter(|p| p.is_file()).collect();
    match found.as_slice() {
        [] => Ok(None),
        [one] => Ok(Some(one.clone())),
        _ => Err(format!(
            "{}: both {} and {} exist; keep one",
            dir.display(),
            FILE_NAMES[0],
            FILE_NAMES[1]
        )),
    }
}

/// The nearest config file at or above `dir`, up to the Git root.
pub fn find(dir: &Path) -> Result<Option<PathBuf>, String> {
    for d in dir.ancestors() {
        if let Some(path) = in_dir(d)? {
            return Ok(Some(path));
        }
        if d.join(".git").exists() {
            break;
        }
    }
    Ok(None)
}

/// Read and check a config file. The error names the file and the line.
pub fn load(path: &Path) -> Result<Config, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let dir = dunce::canonicalize(path)
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| path.parent().map(Path::to_path_buf).unwrap_or_default());
    parse(&text, path, &dir)
}

fn parse(text: &str, path: &Path, dir: &Path) -> Result<Config, String> {
    let at = |line: u64, col: u64, message: String| format!("{}:{line}:{col}: {message}", path.display());
    // A file with only comments, `---` or `~` is no settings.
    let file: File = if text.lines().all(|l| l.trim().is_empty() || l.trim_start().starts_with('#')) {
        File::default()
    } else {
        let options = serde_saphyr::options! { strict_booleans: true };
        let file: Option<File> = serde_saphyr::from_str_with_options(text, options).map_err(|e| message(path, &e.to_string()))?;
        file.unwrap_or_default()
    };
    if file.plugins.is_some() && !file.steps.is_empty() {
        return Err(format!("{}: `steps` and `plugins` cannot both be set", path.display()));
    }
    let mut disable = Vec::new();
    let mut ignore = Vec::new();
    for (name, rule) in &file.rules {
        let Some(id) = rule_id(name) else {
            let (line, col) = key_at(text, name, rule.referenced.line());
            return Err(at(line, col, unknown("rule", name, &all_rules())));
        };
        if rule.value.disable {
            disable.push(id);
        }
        for pattern in &rule.value.ignore {
            ignore.push((id, pattern.clone()));
        }
    }
    let rel = |p: &String| dir.join(p);
    Ok(Config {
        path: path.to_path_buf(),
        dir: dir.to_path_buf(),
        persona: file.persona.map(|p| match p {
            PersonaValue::Regular => Persona::Regular,
            PersonaValue::Pedantic => Persona::Pedantic,
            PersonaValue::Auditor => Persona::Auditor,
        }),
        min_severity: file.min_severity.map(|l| match l {
            Level::Low => Severity::Low,
            Level::Medium => Severity::Medium,
            Level::High => Severity::High,
        }),
        min_confidence: file.min_confidence.map(|l| match l {
            Level::Low => Confidence::Low,
            Level::Medium => Confidence::Medium,
            Level::High => Confidence::High,
        }),
        include: file.include,
        skip: file.skip,
        steps: file.steps.iter().map(rel).collect(),
        plugins: file.plugins.as_ref().map(rel),
        baseline: file.baseline.as_ref().map(rel),
        disable,
        ignore,
    })
}

/// Where the key `name` is written, at or above line `before` (1-based).
fn key_at(text: &str, name: &str, before: u64) -> (u64, u64) {
    let lines: Vec<&str> = text.lines().take(before as usize).collect();
    for (i, line) in lines.iter().enumerate().rev() {
        let t = line.trim_start().trim_start_matches(['"', '\'']);
        if t.starts_with(name) {
            return (i as u64 + 1, (line.len() - line.trim_start().len()) as u64 + 1);
        }
    }
    (before, 1)
}

fn rule_id(name: &str) -> Option<&'static str> {
    rules::rule_id(name).or_else(|| steps::CODES.iter().copied().find(|c| *c == name))
}

fn all_rules() -> Vec<&'static str> {
    rules::RULES.iter().map(|r| r.id).chain(steps::CODES.iter().copied()).collect()
}

/// The parser's error as `file:line:col: message`, with the closest key
/// for an unknown one.
fn message(path: &Path, error: &str) -> String {
    let error = error.lines().next().unwrap_or_default().trim_start_matches("error: ");
    let (place, text) = match error.strip_prefix("line ").and_then(|r| r.split_once(": ")) {
        Some((pos, text)) => (pos.replacen(" column ", ":", 1), text),
        None => (String::new(), error),
    };
    let text = match text.strip_prefix("unknown field `").and_then(|r| r.split_once('`')) {
        Some((name, rest)) => {
            let keys = if rest.contains("disable") { RULE_KEYS } else { KEYS };
            unknown("key", name, keys)
        }
        None => {
            let text = text
                .split(", set DuplicateKeyPolicy")
                .next()
                .unwrap_or_default()
                .replace("unknown variant `", "unknown value `")
                .replace("expected sequence start", "expected a list, such as [\"a\", \"b\"] or `- a` lines")
                .replace("expected mapping start", "expected `key: value` lines");
            // The parser quotes each value it expected; list them plain.
            match text.split_once("`, expected ") {
                Some((head, values)) => format!("{head}`; expected {}", values.replace('`', "")),
                None => text,
            }
        }
    };
    if place.is_empty() {
        format!("{}: {text}", path.display())
    } else {
        format!("{}:{place}: {text}", path.display())
    }
}

fn unknown(what: &str, name: &str, known: &[&str]) -> String {
    let closest = known
        .iter()
        .map(|k| (distance(&name.replace('_', "-"), k), *k))
        .min()
        .filter(|(d, k)| *d <= 2.max(k.len() / 3));
    match closest {
        Some((_, k)) => format!("unknown {what} `{name}`; did you mean `{k}`?"),
        None => format!("unknown {what} `{name}`; expected one of {}", known.join(", ")),
    }
}

fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for j in 0..b.len() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != b[j])).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<Config, String> {
        parse(text, Path::new(".jenkins-lint.yml"), Path::new("/repo"))
    }

    #[test]
    fn settings() {
        let c = read(
            "persona: pedantic\nmin-severity: medium\nskip: [\"test/**\"]\nsteps: [ci/steps.json]\n\
             rules:\n  unpinned-image:\n    disable: true\n  unknown-step:\n    ignore: [\"vars/*.groovy\"]\n",
        )
        .unwrap();
        assert_eq!(c.persona, Some(Persona::Pedantic));
        assert_eq!(c.min_severity, Some(Severity::Medium));
        assert_eq!(c.min_confidence, None);
        assert_eq!(c.skip, ["test/**"]);
        assert_eq!(c.steps, [PathBuf::from("/repo/ci/steps.json")]);
        assert_eq!(c.disable, ["unpinned-image"]);
        assert_eq!(c.ignore, [("unknown-step", String::from("vars/*.groovy"))]);
    }

    #[test]
    fn empty_and_comments_only() {
        assert!(read("").is_ok());
        assert!(read("# nothing yet\n").is_ok());
        for text in ["---\n", "~\n", "--- ~\n", "---\n# later\n"] {
            assert!(read(text).is_ok(), "{text}");
        }
    }

    #[test]
    fn errors() {
        let e = read("min_severity: high\n").unwrap_err();
        assert!(e.contains("unknown key `min_severity`; did you mean `min-severity`?"), "{e}");
        let e = read("rules:\n  unpined-image:\n    disable: true\n").unwrap_err();
        assert!(e.contains(":2:3:") && e.contains("did you mean `unpinned-image`?"), "{e}");
        let e = read("rules:\n  unpinned-image:\n    disabled: true\n").unwrap_err();
        assert!(e.contains("did you mean `disable`?"), "{e}");
        let e = read("rules:\n  unpinned-image:\n    disable: yes\n").unwrap_err();
        assert!(e.contains(".jenkins-lint.yml"), "{e}");
        let e = read("min-severity: 2\n").unwrap_err();
        assert!(e.contains("unknown value `2`; expected one of low, medium, high"), "{e}");
        let e = read("persona: pedantic\npersona: auditor\n").unwrap_err();
        assert!(e.to_lowercase().contains("duplicate"), "{e}");
        let e = read("steps: [a.json]\nplugins: plugins.txt\n").unwrap_err();
        assert!(e.contains("cannot both be set"), "{e}");
        let e = read("include: Jenkinsfile\n").unwrap_err();
        assert!(e.contains(":1:10: expected a list"), "{e}");
    }
}
