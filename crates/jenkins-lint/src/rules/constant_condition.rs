//! `constant-condition`: a condition that always gives the same answer, so
//! the stage or the code behind it never runs, or always does.
//!
//! `when { branch 'origin/main' }` never matches, since `BRANCH_NAME` has
//! no remote. `params.DEPLOY == 'true'` is never true when `DEPLOY` is a
//! `booleanParam`: Groovy compares a Boolean with a String as unequal.

use std::collections::HashMap;

use super::{Confidence, Finding, Persona, Rule, Severity};
use crate::ast::{visit, Arg, Expr, Node, Stmt};
use crate::diag::{Pos, Span};

pub static RULE: Rule = Rule {
    id: "constant-condition",
    summary: "A condition always gives the same answer: a branch pattern that never matches, a boolean parameter compared with a string",
    severity: Severity::Medium,
};

/// The steps that declare a build parameter, by `name:`.
const PARAMETERS: &[&str] = &[
    "booleanParam",
    "choice",
    "string",
    "text",
    "password",
    "credentials",
    "file",
    "base64File",
    "stashedFile",
    "run",
    "gitParameter",
];

#[derive(Debug, Clone, PartialEq)]
enum Param {
    Bool,
    Choice(Vec<String>),
    /// Another type, choices that Groovy computes, or a name declared twice.
    Other,
}

pub fn check(stmts: &[Stmt]) -> Vec<Finding> {
    let params = parameters(stmts);
    let branch_name_set = assigns_branch_name(stmts);
    let compared = branch_names_compared(stmts);
    let mut findings = Vec::new();
    visit(stmts, &mut |node| {
        let Node::Expr(e) = node else { return };
        match e {
            Expr::Binary { op, lhs, rhs, .. } if op == "==" || op == "!=" => {
                let equal = op == "==";
                for (a, b) in [(lhs, rhs), (rhs, lhs)] {
                    if let (Some(name), Some((value, pos))) = (param_ref(a), literal(b)) {
                        compare_param(&params, name, value, pos, equal, &mut findings);
                    }
                    if let (true, false, Some((value, pos))) = (is_branch_name(a), branch_name_set, literal(b)) {
                        // `BRANCH_NAME == 'main' || BRANCH_NAME == 'origin/main'` still works.
                        let fallback = |r: &str| compared.contains(&&value[r.len()..]);
                        if let Some(remote) = remote_prefix(value).filter(|r| !fallback(r)) {
                            findings.push(finding(
                                Confidence::High,
                                format!(
                                    "BRANCH_NAME never starts with {remote}, so this comparison is {}",
                                    if equal { "never true" } else { "always true" }
                                ),
                                format!("compare with the branch name alone: '{}'", &value[remote.len()..]),
                                pos,
                                value,
                            ));
                        }
                    }
                }
            }
            // `params.X.equals('true')`
            Expr::Call { callee, args, .. } => {
                if let Expr::Prop { obj, name, .. } = callee.as_ref() {
                    if let (true, Some(param), [Arg::Pos(arg)]) = (name == "equals", param_ref(obj), args.as_slice()) {
                        if let Some((value, pos)) = literal(arg) {
                            compare_param(&params, param, value, pos, true, &mut findings);
                        }
                    }
                }
                let Some(section) = e.section() else { return };
                if section.name == "when" {
                    conditions(section.body.unwrap_or_default(), &params, &mut findings);
                }
            }
            _ => {}
        }
    });
    findings
}

/// The conditions of a `when`, in `allOf`, `anyOf` and `not` too.
fn conditions(body: &[Stmt], params: &HashMap<String, Param>, findings: &mut Vec<Finding>) {
    for s in body {
        let Some(c) = s.section() else { continue };
        match c.name {
            "allOf" | "anyOf" | "not" => conditions(c.body.unwrap_or_default(), params, findings),
            "branch" | "tag" => pattern(c.name, &c.args, findings),
            // `equals expected: 'x', actual: params.X`
            "equals" => {
                let named = |k: &str| {
                    c.args.iter().find_map(|a| match a {
                        Arg::Named { key, value, .. } if key == k => Some(value),
                        _ => None,
                    })
                };
                if let (Some(expected), Some(actual)) = (named("expected"), named("actual")) {
                    if let (Some((value, pos)), Some(name)) = (literal(expected), param_ref(actual)) {
                        compare_param(params, name, value, pos, true, findings);
                    }
                }
            }
            _ => {}
        }
    }
}

/// `branch 'main'`, `branch pattern: 'release-*', comparator: 'GLOB'`, and
/// the same for `tag`, which match `BRANCH_NAME` and `TAG_NAME`.
fn pattern(kind: &str, args: &[&Arg], findings: &mut Vec<Finding>) {
    let mut pattern = None;
    let mut comparator = "GLOB";
    for a in args {
        match a {
            Arg::Pos(v) => pattern = literal(v),
            Arg::Named { key, value, .. } if key == "pattern" => pattern = literal(value),
            Arg::Named { key, value, .. } if key == "comparator" => match literal(value) {
                Some((c, _)) => comparator = c,
                None => return,
            },
            _ => {}
        }
    }
    let Some((value, pos)) = pattern else { return };
    if comparator == "REGEXP" {
        return;
    }
    let var = if kind == "branch" { "BRANCH_NAME" } else { "TAG_NAME" };
    let prefix = if kind == "branch" {
        remote_prefix(value)
    } else {
        value.starts_with("refs/tags/").then_some("refs/tags/")
    };
    if let Some(prefix) = prefix {
        findings.push(finding(
            Confidence::High,
            format!("{kind} '{value}' never matches: {var} has no {prefix} prefix"),
            format!("write {kind} '{}'", &value[prefix.len()..]),
            pos,
            value,
        ));
    } else if comparator == "GLOB" && kind == "branch" && value.starts_with("*/") {
        findings.push(finding(
            Confidence::Medium,
            format!("{kind} '{value}' only matches branch names with a / in them, and {var} has no remote"),
            format!("write {kind} '{}'", &value[2..]),
            pos,
            value,
        ));
    } else if comparator == "GLOB" && looks_like_regex(value) {
        let glob = value.trim_start_matches('^').trim_end_matches('$').replace(".*", "*");
        let help = if looks_like_regex(&glob) {
            "add comparator: 'REGEXP'".to_string()
        } else {
            format!("write the glob {kind} '{glob}', or add comparator: 'REGEXP'")
        };
        findings.push(finding(
            Confidence::Medium,
            format!("{kind} '{value}' is a regular expression, but {kind} matches it as a glob"),
            help,
            pos,
            value,
        ));
    }
}

/// Regular expression syntax that a glob reads as literal text: `^main$`,
/// `release/.*`, `v\d+`, `(main|develop)`. `v1.*` is a fine glob, and so is
/// `*.*`, so `.*` counts only after a letter, a `/` or at the start, in a
/// pattern with no other `*`.
fn looks_like_regex(p: &str) -> bool {
    if p.starts_with('^') || p.ends_with('$') || p.contains(".+") || p.contains('\\') {
        return true;
    }
    if p.contains('(') && p.contains('|') && p.contains(')') {
        return true;
    }
    let Some(i) = p.find(".*") else { return false };
    let before = p[..i].chars().last();
    let other_star = p.replace(".*", "").contains('*');
    !other_star && before.is_none_or(|c| c == '/' || c.is_alphabetic())
}

fn remote_prefix(value: &str) -> Option<&'static str> {
    ["refs/remotes/origin/", "remotes/origin/", "refs/heads/", "origin/"]
        .into_iter()
        .find(|p| value.starts_with(p))
}

fn compare_param(params: &HashMap<String, Param>, name: &str, value: &str, pos: Pos, equal: bool, findings: &mut Vec<Finding>) {
    let answer = if equal { "never true" } else { "always true" };
    match params.get(name) {
        Some(Param::Bool) => findings.push(finding(
            Confidence::High,
            format!("params.{name} is a boolean, so comparing it with the string '{value}' is {answer}"),
            format!("test the boolean itself: if (params.{name}), or params.{name} == true"),
            pos,
            value,
        )),
        Some(Param::Choice(choices)) if !choices.iter().any(|c| c == value) => {
            let list = choices.iter().map(|c| format!("'{c}'")).collect::<Vec<_>>().join(", ");
            findings.push(finding(
                Confidence::Medium,
                format!("'{value}' is not one of the choices of {name}, so this comparison is {answer}"),
                format!("the choices are {list}: fix the value, or add it to the choices"),
                pos,
                value,
            ));
        }
        _ => {}
    }
}

fn finding(confidence: Confidence, message: String, help: String, pos: Pos, value: &str) -> Finding {
    Finding {
        rule: RULE.id,
        severity: Severity::Medium,
        confidence,
        persona: Persona::Pedantic,
        message,
        span: Span {
            start: pos,
            // The quotes around it.
            end: Pos {
                col: pos.col + value.chars().count() + 2,
                ..pos
            },
        },
        stmt_line: pos.line,
        fix: None,
        related: Vec::new(),
        help: Some(help),
    }
}

/// The parameters a file declares, by name.
fn parameters(stmts: &[Stmt]) -> HashMap<String, Param> {
    // `input parameters: [...]` and `build job: 'x', parameters: [...]` are not
    // declarations, and `parameterizedCron` can start a build with any value.
    let mut passed = Vec::new();
    let mut cron: Vec<(String, String)> = Vec::new();
    visit(stmts, &mut |node| {
        let Node::Expr(Expr::Call { callee, args, .. }) = node else {
            return;
        };
        for a in args {
            if let Arg::Named {
                key,
                value: Expr::List { items, .. },
                ..
            } = a
            {
                if key == "parameters" {
                    passed.extend(items.iter().map(Expr::pos));
                }
            }
        }
        if callee.method_name() == Some("parameterizedCron") {
            visit_strings(args, &mut |spec| cron.extend(cron_values(spec)));
        }
    });
    let mut params: HashMap<String, Param> = HashMap::new();
    visit(stmts, &mut |node| {
        let Node::Expr(Expr::Call { callee, args, pos, .. }) = node else {
            return;
        };
        let Some(kind) = callee.method_name().filter(|n| PARAMETERS.contains(n)) else {
            return;
        };
        if passed.contains(pos) {
            return;
        }
        let named = |k: &str| {
            args.iter().find_map(|a| match a {
                Arg::Named { key, value, .. } if key == k => Some(value),
                _ => None,
            })
        };
        let Some((name, _)) = named("name").and_then(literal) else { return };
        let param = match kind {
            "booleanParam" => Param::Bool,
            "choice" => named("choices").and_then(choices).map_or(Param::Other, Param::Choice),
            _ => Param::Other,
        };
        params
            .entry(name.to_string())
            .and_modify(|p| {
                if *p != param {
                    *p = Param::Other;
                }
            })
            .or_insert(param);
    });
    for (name, value) in cron {
        if let Some(Param::Choice(list)) = params.get_mut(&name) {
            list.push(value);
        }
    }
    params
}

/// The string literals in some arguments, in a ternary too.
fn visit_strings<'a>(args: &'a [Arg], f: &mut impl FnMut(&'a str)) {
    fn expr<'a>(e: &'a Expr, f: &mut impl FnMut(&'a str)) {
        match e {
            Expr::Ternary { then, other, .. } => {
                expr(then, f);
                expr(other, f);
            }
            _ => {
                if let Some((s, _)) = literal(e) {
                    f(s);
                }
            }
        }
    }
    for a in args {
        let (Arg::Pos(v) | Arg::Named { value: v, .. }) = a;
        expr(v, f);
    }
}

/// `H 22 * * * %NAME=value;OTHER=x`, one schedule a line.
fn cron_values(spec: &str) -> Vec<(String, String)> {
    spec.lines()
        .filter_map(|l| l.split_once('%'))
        .flat_map(|(_, rest)| rest.split(';'))
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect()
}

/// `choices: ['a', 'b']`, or `choices: 'a\nb'`.
fn choices(e: &Expr) -> Option<Vec<String>> {
    match e {
        Expr::List { items, .. } => items.iter().map(|i| literal(i).map(|(v, _)| v.to_string())).collect(),
        _ => literal(e).map(|(v, _)| v.split('\n').map(str::to_string).collect()),
    }
}

/// `params.X` and `params['X']`.
fn param_ref(e: &Expr) -> Option<&str> {
    match e {
        Expr::Prop { obj, name, .. } if is_ident(obj, "params") => Some(name),
        Expr::Index { obj, index, .. } if is_ident(obj, "params") && index.len() == 1 => literal(&index[0]).map(|(v, _)| v),
        _ => None,
    }
}

/// `env.BRANCH_NAME` and `BRANCH_NAME`.
fn is_branch_name(e: &Expr) -> bool {
    match e {
        Expr::Ident { name, .. } => name == "BRANCH_NAME",
        Expr::Prop { obj, name, .. } => name == "BRANCH_NAME" && is_ident(obj, "env"),
        _ => false,
    }
}

/// The strings the file compares `BRANCH_NAME` with.
fn branch_names_compared(stmts: &[Stmt]) -> Vec<&str> {
    let mut found = Vec::new();
    visit(stmts, &mut |node| {
        if let Node::Expr(Expr::Binary { op, lhs, rhs, .. }) = node {
            if op == "==" || op == "!=" {
                for (a, b) in [(lhs, rhs), (rhs, lhs)] {
                    if let (true, Some((value, _))) = (is_branch_name(a), literal(b)) {
                        found.push(value);
                    }
                }
            }
        }
    });
    found
}

/// The file sets BRANCH_NAME itself, as in `environment { BRANCH_NAME = ... }`.
fn assigns_branch_name(stmts: &[Stmt]) -> bool {
    let mut found = false;
    visit(stmts, &mut |node| match node {
        Node::Expr(Expr::Assign { target, .. }) if is_branch_name(target) => found = true,
        Node::Stmt(Stmt::Decl { names, .. }) if names.iter().any(|n| n == "BRANCH_NAME") => found = true,
        _ => {}
    });
    found
}

fn is_ident(e: &Expr, want: &str) -> bool {
    matches!(e, Expr::Ident { name, .. } if name == want)
}

/// A string with no placeholder, and where it is.
fn literal(e: &Expr) -> Option<(&str, Pos)> {
    match e {
        Expr::Str {
            value, interp: false, pos, ..
        } => Some((value, *pos)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regex_or_glob() {
        for p in ["^main$", "release/.*", "v.*", "v\\d+", "(main|develop)", "feature.+"] {
            assert!(looks_like_regex(p), "{p}");
        }
        for p in ["main", "release-*", "v1.*", "*.*", "v*-rc.*", "release/**"] {
            assert!(!looks_like_regex(p), "{p}");
        }
    }
}
