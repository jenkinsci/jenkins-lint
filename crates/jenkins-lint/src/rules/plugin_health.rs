//! `vulnerable-plugin`, `deprecated-plugin`, `unhealthy-plugin`: a step of
//! a plugin that the Plugin Health Score marks down.
//!
//! The scores are those of plugins.jenkins.io, made by
//! scripts/plugin_health.py and bundled. A step tells which plugin a
//! Jenkinsfile needs, and a plugins.txt names them, with the version it pins:
//! that one is checked against the update center's advisories.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use serde::Deserialize;

use super::{Confidence, Finding, Persona, Rule, Severity};
use crate::ast::{visit, Arg, Expr, Node, Stmt};
use crate::diag::{Diagnostic, Pos, Span};

pub static VULNERABLE: Rule = Rule {
    id: "vulnerable-plugin",
    summary: "A plugin has a security advisory that no release fixes, or that the version pinned in a plugins.txt has",
    severity: Severity::High,
};

pub static DEPRECATED: Rule = Rule {
    id: "deprecated-plugin",
    summary: "A plugin is deprecated",
    severity: Severity::Medium,
};

pub static UNHEALTHY: Rule = Rule {
    id: "unhealthy-plugin",
    summary: "A plugin is up for adoption, unmaintained or has a low health score",
    severity: Severity::Low,
};

/// plugins.jenkins.io shows a score of 60 or less in red.
const RED: u32 = 60;

const BUNDLED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/plugin-health.json.deflate"));

#[derive(Deserialize)]
struct Catalog {
    /// The plugin of each step, for the plugins below.
    steps: HashMap<String, String>,
    plugins: HashMap<String, Health>,
    /// The advisories of every plugin, with the versions they affect.
    #[serde(default)]
    advisories: HashMap<String, Vec<VersionAdvisory>>,
}

#[derive(Deserialize)]
struct VersionAdvisory {
    id: String,
    url: String,
    /// The update center's patterns of the versions it affects.
    versions: Vec<String>,
    /// The latest release still has it.
    #[serde(default)]
    open: bool,
}

#[derive(Deserialize)]
struct Health {
    score: u32,
    #[serde(default)]
    security: Vec<Advisory>,
    #[serde(default)]
    deprecation: Vec<String>,
    #[serde(default)]
    adoption: Vec<String>,
}

#[derive(Deserialize)]
struct Advisory {
    id: String,
    url: String,
}

fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let text = miniz_oxide::inflate::decompress_to_vec(BUNDLED).expect("the bundled plugin health");
        serde_json::from_slice(&text).expect("the bundled plugin health")
    })
}

/// The plugin is deprecated.
pub fn deprecated(plugin: &str) -> bool {
    catalog().plugins.get(plugin).is_some_and(|h| !h.deprecation.is_empty())
}

/// The findings for the plugin of each step a file calls, once per plugin
/// and rule, at its first call.
pub fn check(stmts: &[Stmt]) -> Vec<Finding> {
    let c = catalog();
    // A method of the file shadows a step of the same name.
    let mut defined = HashSet::new();
    visit(stmts, &mut |node| {
        if let Node::Stmt(Stmt::MethodDef { name, .. }) = node {
            defined.insert(name.clone());
        }
    });
    let mut seen = HashSet::new();
    let mut findings = Vec::new();
    visit(stmts, &mut |node| {
        let Node::Expr(e @ Expr::Call { pos, .. }) = node else { return };
        let Some(section) = e.section() else { return };
        // A step's body takes no parameters: `release(pool) { dir -> }` is a
        // shared library's.
        let library_closure = matches!(section_closure(e), Some(Expr::Closure { params, .. }) if !params.is_empty());
        if defined.contains(section.name) || library_closure {
            return;
        }
        let (key, label) = class_step(section.name, &section.args).unwrap_or((section.name.to_string(), section.name));
        let Some(plugin) = c.steps.get(&key) else { return };
        if !seen.insert(plugin) {
            return;
        }
        let span = Span {
            start: *pos,
            end: Pos {
                col: pos.col + section.name.chars().count(),
                ..*pos
            },
        };
        let head = format!("{label} comes from the {plugin} plugin, which");
        findings.extend(plugin_findings(plugin, &head, None, span));
    });
    findings
}

/// The closure a call ends with, as in `f(a) { }` and `f(a, { })`.
fn section_closure(e: &Expr) -> Option<&Expr> {
    let Expr::Call { args, .. } = e else { return None };
    match args.last() {
        Some(Arg::Pos(c @ Expr::Closure { .. })) => Some(c),
        _ => None,
    }
}

/// `step([$class: 'X'])` and `wrap([$class: 'X'])`: the catalog's name
/// for it, and X.
fn class_step<'a>(name: &str, args: &[&'a Arg]) -> Option<(String, &'a str)> {
    if name != "step" && name != "wrap" {
        return None;
    }
    let Some(Arg::Pos(Expr::Map { entries, .. })) = args.first() else {
        return None;
    };
    entries.iter().find_map(|(k, v)| match (k, v) {
        (
            Expr::Str { value: k, .. },
            Expr::Str {
                value: v, interp: false, ..
            },
        ) if k == "$class" => Some((format!("{name}([$class: '{v}'])"), v.as_str())),
        _ => None,
    })
}

/// The findings for one plugin, with messages that start with `head`: the
/// plugin, or "x comes from the p plugin, which". Plugins the bundled scores do not have are healthy,
/// or not on plugins.jenkins.io. With the version a plugins.txt pins, and where
/// that ends, its advisories are those of that version.
fn plugin_findings(plugin: &str, head: &str, version: Option<(&str, Pos)>, span: Span) -> Vec<Finding> {
    let health = catalog().plugins.get(plugin);
    let page = format!("https://plugins.jenkins.io/{plugin}/");
    let finding = |rule: &Rule, severity, persona, message: String, help: String| Finding {
        rule: rule.id,
        severity,
        confidence: Confidence::High,
        persona,
        message,
        span,
        stmt_line: span.start.line,
        fix: None,
        related: Vec::new(),
        help: Some(help),
    };
    let mut out = Vec::new();
    if let Some((version, end)) = version {
        if let Some((message, help, fixed)) = pinned_advisories(plugin, version) {
            let mut f = finding(&VULNERABLE, Severity::High, Persona::Regular, message, help);
            // The baseline keeps this text: with the version only if another one helps.
            if fixed {
                f.span.end = end;
            }
            out.push(f);
        }
    } else if let Some((h, first)) = health.and_then(|h| Some((h, h.security.first()?))) {
        let ids: Vec<&str> = h.security.iter().map(|a| a.id.as_str()).collect();
        let one = if ids.len() == 1 {
            "an unfixed security advisory"
        } else {
            "unfixed security advisories"
        };
        out.push(finding(
            &VULNERABLE,
            Severity::High,
            Persona::Regular,
            format!("{head} has {one} ({})", ids.join(", ")),
            format!("remove the plugin, or apply the advisory's workaround: {}", first.url),
        ));
    }
    let Some(h) = health else { return out };
    if !h.deprecation.is_empty() {
        let marked = h.deprecation.iter().any(|r| r == "Plugin is marked as deprecated.");
        let notes = notes(&h.deprecation);
        let why = match (marked, notes.is_empty()) {
            (true, true) => "is deprecated".to_string(),
            (true, false) => format!("is deprecated ({})", notes.join(", ")),
            (false, _) => format!("is no longer maintained ({})", notes.join(", ")),
        };
        out.push(finding(
            &DEPRECATED,
            Severity::Medium,
            Persona::Regular,
            format!("{head} {why}"),
            format!("move to the plugin that replaces it: {}", link(&h.deprecation).unwrap_or(&page)),
        ));
    } else if !h.adoption.is_empty() || h.score <= RED {
        let mut notes = notes(&h.adoption);
        let adoption = notes.iter().position(|n| n == "up for adoption").map(|i| notes.remove(i));
        notes.push(format!("health score {}", h.score));
        let why = match adoption {
            Some(_) => "is up for adoption",
            None if h.adoption.is_empty() => "has a low health score",
            None => "is not maintained",
        };
        out.push(finding(
            &UNHEALTHY,
            Severity::Low,
            Persona::Pedantic,
            format!("{head} {why} ({})", notes.join(", ")),
            format!("see {page}healthScore/"),
        ));
    }
    out
}

/// The message and help for the advisories of a pinned version, if it has any,
/// and whether a later release fixes one.
fn pinned_advisories(plugin: &str, version: &str) -> Option<(String, String, bool)> {
    let hit: Vec<&VersionAdvisory> = catalog()
        .advisories
        .get(plugin)?
        .iter()
        .filter(|a| affects(&a.versions, version))
        .collect();
    let first = hit.first()?;
    let ids = |open: bool| hit.iter().filter(|a| a.open == open).map(|a| a.id.as_str()).collect::<Vec<_>>();
    let (fixed, open) = (ids(false), ids(true));
    let all = some(&hit.iter().map(|a| a.id.as_str()).collect::<Vec<_>>());
    let one = hit.len() == 1;
    let head = format!("{plugin} {version} has");
    let message = match (fixed.is_empty(), open.is_empty()) {
        (true, _) if one => format!("{head} an unfixed security advisory ({all})"),
        (true, _) => format!("{head} unfixed security advisories ({all})"),
        (false, true) if one => format!("{head} a security advisory that a later release fixes ({all})"),
        (false, true) => format!("{head} security advisories that later releases fix ({all})"),
        (false, false) => format!("{head} security advisories ({all}), and no release fixes {} yet", some(&open)),
    };
    let help = if fixed.is_empty() {
        format!("remove the plugin, or apply the advisory's workaround: {}", first.url)
    } else {
        format!("update {plugin} to its latest release: https://plugins.jenkins.io/{plugin}/releases/")
    };
    Some((message, help, !fixed.is_empty()))
}

/// The first ids of a list, and how many more there are.
fn some(ids: &[&str]) -> String {
    match ids {
        [a, b, c, rest @ ..] if !rest.is_empty() => format!("{a}, {b}, {c} and {} more", rest.len()),
        _ => ids.join(", "),
    }
}

/// Whether the update center's patterns match a version, as Jenkins
/// matches them: the whole version. A leading `(?!x)` excludes the versions
/// that start with x.
fn affects(patterns: &[String], version: &str) -> bool {
    let matches = |p: &str, whole: bool| {
        let anchored = if whole { format!("^(?:{p})$") } else { format!("^(?:{p})") };
        regex_lite::Regex::new(&anchored).is_ok_and(|r| r.is_match(version))
    };
    patterns.iter().any(|p| {
        let (except, p) = split_lookahead(p);
        matches(p, true) && !except.is_some_and(|e| matches(e, false))
    })
}

/// `(?!x)y` as x and y, which the regex crate has no syntax for.
fn split_lookahead(p: &str) -> (Option<&str>, &str) {
    let Some(rest) = p.strip_prefix("(?!") else {
        return (None, p);
    };
    let (mut depth, mut class, mut escaped) = (1, false, false);
    for (i, c) in rest.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '[' => class = true,
            ']' => class = false,
            '(' if !class => depth += 1,
            ')' if !class => {
                depth -= 1;
                if depth == 0 {
                    return (Some(&rest[..i]), &rest[i + 1..]);
                }
            }
            _ => {}
        }
    }
    (None, p)
}

/// A version that a plugins.txt pins, not latest, experimental or an
/// incremental build.
fn pinned(version: &str) -> bool {
    !version.is_empty() && !["latest", "experimental"].contains(&version) && !version.starts_with("incrementals") && !version.contains('$')
}

/// The reasons of the Plugin Health Score, short. "Plugin is marked as
/// deprecated." is said by the message, and links go in the help.
fn notes(reasons: &[String]) -> Vec<String> {
    reasons
        .iter()
        .filter_map(|r| {
            Some(match r.as_str() {
                "Plugin is marked as deprecated." => return None,
                r if r.starts_with("https://") => return None,
                "The plugin repository is archived." => "repository archived".into(),
                "This plugin is not part of the update-center." | "This plugin is not in update-center" => "no longer distributed".into(),
                "The plugin is marked as up for adoption." => "up for adoption".into(),
                "Plugin was released more than 5 years ago." => "no release in 5+ years".into(),
                "There is more than 4 years between the last release and the last commit." => "changes unreleased for 4+ years".into(),
                r => r.trim_end_matches('.').to_string(),
            })
        })
        .collect()
}

/// The findings of a plugins.txt, one line a plugin: `name[:version[:url]]`
/// and `#` comments, where `jenkins-lint: ignore[rule]` turns a finding off
/// at the end of its line or on the line above. Err: the first line that is
/// not a plugin.
pub fn check_plugins(text: &str) -> Result<Vec<Finding>, Diagnostic> {
    let mut findings = Vec::new();
    let mut ignores: Vec<(usize, Vec<String>)> = Vec::new();
    for (i, raw) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = i + 1;
        let (code, comment) = raw.split_once('#').unwrap_or((raw, ""));
        let entry = code.trim();
        if let Some(rules) = super::ignored_rules(comment) {
            // A comment on its own line is about the next one.
            let applies = if entry.is_empty() { line + 1 } else { line };
            ignores.push((applies, rules.into_iter().map(String::from).collect()));
        }
        if entry.is_empty() {
            continue;
        }
        let name = entry.split(':').next().unwrap_or(entry).trim();
        let col = code.find(name).unwrap_or(0) + 1;
        let version = entry.split(':').nth(1).map(str::trim).filter(|v| pinned(v));
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) {
            return Err(Diagnostic::error(
                Pos { line, col },
                format!("{entry:?} is not a plugin: a plugins.txt has one name[:version[:url]] a line"),
            ));
        }
        // A plugin from another update site, or a file.
        if entry.splitn(3, ':').nth(2).is_some_and(|url| !url.trim().is_empty()) {
            continue;
        }
        // The name, and the version it pins.
        let rest = &code[col - 1..];
        let after = |v: &str| rest[name.len()..].find(v).map(|i| name.len() + i + v.len());
        let end = |len: usize| Pos {
            line,
            col: col + rest[..len].chars().count(),
        };
        let span = Span {
            start: Pos { line, col },
            end: end(name.len()),
        };
        let version = version.map(|v| (v, end(after(v).unwrap_or(name.len()))));
        findings.extend(plugin_findings(name, name, version, span));
    }
    findings.retain(|f| {
        !ignores
            .iter()
            .any(|(line, rules)| *line == f.span.start.line && rules.iter().any(|r| r == f.rule))
    });
    Ok(findings)
}

fn link(reasons: &[String]) -> Option<&String> {
    reasons.iter().find(|r| r.starts_with("https://"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{lexer, parser};

    fn found(src: &str) -> Vec<(String, usize, usize, Persona)> {
        let stmts = parser::parse(lexer::tokenize(src).unwrap()).unwrap();
        check(&stmts)
            .into_iter()
            .map(|f| (f.rule.to_string(), f.span.start.line, f.span.start.col, f.persona))
            .collect()
    }

    #[test]
    fn bundled_scores() {
        let c = catalog();
        assert!(c.plugins.len() > 300, "{}", c.plugins.len());
        // Healthy plugins are left out.
        assert!(!c.plugins.contains_key("workflow-basic-steps"));
        assert!(c.steps.values().all(|p| c.plugins.contains_key(p)));
    }

    /// A step of a plugin the bundled scores mark this way, so that the
    /// tests hold as the scores change.
    fn step_where(f: impl Fn(&Health) -> bool) -> (&'static str, &'static str) {
        let c = catalog();
        let mut all: Vec<_> = c.steps.iter().filter(|(s, p)| !s.contains('(') && f(&c.plugins[*p])).collect();
        all.sort();
        let (s, p) = all[0];
        (s.as_str(), p.as_str())
    }

    #[test]
    fn steps_of_plugins() {
        let (deprecated, _) = step_where(|h| !h.deprecation.is_empty() && h.security.is_empty());
        let (unhealthy, _) = step_where(|h| h.deprecation.is_empty() && h.security.is_empty());
        let src = format!(
            "pipeline {{\n  agent any\n  stages {{\n    stage('a') {{\n      steps {{\n        sh 'make'\n        \
             {deprecated}()\n        {deprecated}()\n        {unhealthy}('x')\n      }}\n    }}\n  }}\n}}\n"
        );
        let f = found(&src);
        assert_eq!(
            f,
            [
                ("deprecated-plugin".to_string(), 7, 9, Persona::Regular),
                ("unhealthy-plugin".to_string(), 9, 9, Persona::Pedantic),
            ]
        );
    }

    #[test]
    fn class_steps_and_shadowing() {
        let c = catalog();
        let mut class: Vec<_> = c
            .steps
            .iter()
            .filter(|(s, p)| s.starts_with("step([") && !c.plugins[*p].security.is_empty())
            .collect();
        class.sort();
        let (step, _) = class[0];
        let src = format!("node {{ {} }}\n", step.replace("'])", "', a: 1])"));
        assert_eq!(found(&src)[0], ("vulnerable-plugin".to_string(), 1, 8, Persona::Regular));
        let (name, _) = step_where(|h| !h.deprecation.is_empty());
        // A method of the file, or a method called on an object.
        assert!(found(&format!("def {name}() {{}}\nnode {{ {name}() }}\n")).is_empty());
        assert!(found(&format!("node {{ foo.{name}() }}\n")).is_empty());
    }

    #[test]
    fn messages() {
        let span = Span::default();
        let (_, plugin) = step_where(|h| h.deprecation.iter().any(|r| r == "Plugin is marked as deprecated."));
        let f = plugin_findings(plugin, "x comes from the p plugin, which", None, span);
        let d = f.iter().find(|f| f.rule == "deprecated-plugin").unwrap();
        assert!(
            d.message.starts_with("x comes from the p plugin, which is deprecated"),
            "{}",
            d.message
        );
        assert!(
            d.help
                .as_ref()
                .unwrap()
                .starts_with("move to the plugin that replaces it: https://"),
            "{d:?}"
        );
        assert!(plugin_findings("workflow-basic-steps", "x", None, span).is_empty());
        assert!(plugin_findings("not-a-plugin", "x", None, span).is_empty());
    }

    #[test]
    fn plugins_txt() {
        let (_, deprecated) = step_where(|h| !h.deprecation.is_empty());
        let (_, unhealthy) = step_where(|h| h.deprecation.is_empty() && h.security.is_empty());
        let text = format!(
            "# plugins\ngit:5.2.0\n  {deprecated}:1.0 # jenkins-lint: ignore[unhealthy-plugin]\n{unhealthy}\n\
             {unhealthy}:1:https://example.com/x.hpi\n# jenkins-lint: ignore[unhealthy-plugin]\n{unhealthy}\nnot-on-the-site\n"
        );
        let got: Vec<_> = check_plugins(&text)
            .unwrap()
            .into_iter()
            .map(|f| (f.rule, f.span.start.line, f.span.start.col))
            .collect();
        // git 5.2.0 has SECURITY-3675, fixed in 5.11.1.
        assert_eq!(
            got,
            [("vulnerable-plugin", 2, 1), ("deprecated-plugin", 3, 3), ("unhealthy-plugin", 4, 1)]
        );
        let f = &check_plugins(&format!("{deprecated}\n")).unwrap()[0];
        assert!(f.message.starts_with(&format!("{deprecated} is ")), "{}", f.message);
        let e = check_plugins("git\nplugins:\n  - artifactId: git\n").unwrap_err();
        assert_eq!((e.pos.line, e.pos.col), (3, 3));
        assert!(e.message.starts_with("\"- artifactId: git\" is not a plugin"), "{}", e.message);
    }

    #[test]
    fn pinned_versions() {
        let vulnerable = |text: &str| -> Vec<(usize, usize, usize, String)> {
            check_plugins(text)
                .unwrap()
                .into_iter()
                .filter(|f| f.rule == "vulnerable-plugin")
                .map(|f| (f.span.start.line, f.span.start.col, f.span.end.col, f.message))
                .collect()
        };
        let f = vulnerable("git:5.2.0\ngit:99999\ngit:latest\ngit\ngit:incrementals;org.jenkins-ci.plugins;5.2.0-rc1\n");
        assert_eq!(f.len(), 1, "{f:?}");
        assert_eq!((f[0].0, f[0].1, f[0].2), (1, 1, 10));
        assert!(
            f[0].3
                .starts_with("git 5.2.0 has security advisories that later releases fix (SECURITY-3675, "),
            "{}",
            f[0].3
        );
        // No release fixes it: only the name, so that a baseline outlives an update.
        let f = vulnerable("ghprb:1.42.2\n");
        assert_eq!((f[0].1, f[0].2), (1, 6), "{f:?}");
        // SECURITY-1266 excludes 2.61.1 with (?!2[.]61[.].*).
        let ids = |text: &str| vulnerable(text).first().map(|f| f.3.clone()).unwrap_or_default();
        assert!(!ids("workflow-cps:2.61.1\n").contains("SECURITY-1266"));
        assert!(ids("workflow-cps:2.60\n").contains("SECURITY-1266"));
        // Many advisories are cut short.
        assert!(ids("script-security:1.40\n").contains(" more)"));
    }

    #[test]
    fn pinned_help() {
        let help = |text: &str| check_plugins(text).unwrap()[0].help.clone().unwrap();
        // Both one and several fixed advisories.
        for v in ["5.2.0", "5.11.0"] {
            assert_eq!(
                help(&format!("git:{v}\n")),
                "update git to its latest release: https://plugins.jenkins.io/git/releases/"
            );
        }
        assert!(help("ghprb:1.42.2\n").starts_with("remove the plugin, or apply the advisory's workaround: https://"));
    }

    #[test]
    fn version_patterns() {
        assert_eq!(
            split_lookahead("(?!2[.]61[.].*)(1|2)(|[.-].*)"),
            (Some("2[.]61[.].*"), "(1|2)(|[.-].*)")
        );
        assert_eq!(
            split_lookahead("(?!(3[.]0[.]6[.][1-9]))(1|2)"),
            (Some("(3[.]0[.]6[.][1-9])"), "(1|2)")
        );
        assert_eq!(split_lookahead("1[.].*"), (None, "1[.].*"));
        let p = |s: &str| vec![s.to_string()];
        // The whole version, as Java's String.matches.
        assert!(affects(&p("1[.]2"), "1.2"));
        assert!(!affects(&p("1[.]2"), "1.20"));
        assert!(!affects(&p("(?!1[.]2[.]5)1[.]2(|[.-].*)"), "1.2.5"));
        assert!(affects(&p("(?!1[.]2[.]5)1[.]2(|[.-].*)"), "1.2.4"));
        // Every pattern of the update center compiles.
        for (plugin, all) in &catalog().advisories {
            for a in all {
                for v in &a.versions {
                    let (except, v) = split_lookahead(v);
                    for r in std::iter::once(v).chain(except) {
                        assert!(regex_lite::Regex::new(r).is_ok(), "{plugin} {}: {r}", a.id);
                    }
                }
            }
        }
        assert!(pinned("1.2") && !pinned("latest") && !pinned("experimental") && !pinned("${GIT}"));
    }
}
