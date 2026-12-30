//! `unrestricted-input`: an `input` that any user may approve.
//!
//! `input 'Deploy to production?'` pauses the build until someone answers.
//! Without `submitter`, Jenkins lets any user answer, so an approval gate in
//! front of a deployment keeps out nobody who can reach the build.

use std::collections::{HashMap, HashSet};

use super::{Confidence, Finding, Persona, Rule, Severity};
use crate::ast::{visit, Arg, Expr, Node, Stmt};
use crate::diag::{Pos, Span};

pub static RULE: Rule = Rule {
    id: "unrestricted-input",
    summary: "An input step or directive has no submitter, so any user can approve it",
    severity: Severity::Medium,
};

pub fn check(stmts: &[Stmt]) -> Vec<Finding> {
    let maps = trusted_maps(stmts);
    let mut findings = Vec::new();
    visit(stmts, &mut |node| {
        // A call, not a variable named `input`.
        let Node::Expr(e @ Expr::Call { .. }) = node else { return };
        let Some(section) = e.section() else { return };
        if section.name != "input" {
            return;
        }
        let (restricted, fix) = match section.body {
            // The Declarative stage directive: `input { message '...'; submitter '...' }`.
            Some(body) if section.args.is_empty() => (
                body.iter()
                    .filter_map(Stmt::section)
                    .any(|s| s.name == "submitter" && !matches!(s.args.first(), Some(Arg::Pos(v)) if is_blank(v))),
                "input { message '...'; submitter 'release-managers' }",
            ),
            // The step: `input 'Proceed?'`, `input message: '...', submitter: '...'`,
            // or its arguments in a Map, `input([message: '...', submitter: '...'])`.
            _ => (
                section.args.iter().any(|a| match a {
                    Arg::Named { key, value, .. } => key == "submitter" && !is_blank(value),
                    Arg::Pos(map @ Expr::Map { .. }) => has_submitter(map),
                    // A Map variable that the file only passes to input.
                    Arg::Pos(Expr::Ident { name, .. }) => maps.contains(name.as_str()),
                    Arg::Pos(_) => false,
                }),
                "input message: '...', submitter: 'release-managers'",
            ),
        };
        if restricted {
            return;
        }
        findings.push(Finding {
            rule: RULE.id,
            severity: Severity::Medium,
            confidence: Confidence::High,
            persona: Persona::Pedantic,
            message: format!(
                "input has no submitter, so any user who can reach this build can approve it and let the \
                 build go on. Name the users or groups who may approve, as in {fix}."
            ),
            span: Span {
                start: section.pos,
                end: Pos {
                    col: section.pos.col + "input".len(),
                    ..section.pos
                },
            },
            stmt_line: section.pos.line,
            fix: None,
            related: Vec::new(),
            help: None,
        });
    });
    findings
}

/// An empty submitter, `''`, or `null` restricts nothing.
fn is_blank(e: &Expr) -> bool {
    match e {
        Expr::Str { value, interp: false, .. } => value.trim().is_empty(),
        Expr::Ident { name, .. } => name == "null",
        _ => false,
    }
}

/// A Map of arguments with a `submitter` that restricts who may approve.
/// A later `submitter` or a spread such as `*: defaults` may replace it, so
/// the last of them decides.
fn has_submitter(map: &Expr) -> bool {
    let Expr::Map { entries, .. } = map else { return false };
    let mut restricted = false;
    for (key, value) in entries {
        match key {
            Expr::Str { value: k, .. } if k == "submitter" => restricted = !is_blank(value),
            Expr::Ident { name, .. } if name == "*" => restricted = false,
            _ => {}
        }
    }
    restricted
}

/// The variables that hold a Map of `input` arguments with a submitter,
/// trusted only when the file does nothing else with them: every
/// declaration of the name is such a Map, every other use of it is an
/// argument of `input`, and no parameter has the same name. Anything else,
/// such as `gate.submitter = ''`, `gate << [submitter: '']` or
/// `def copy = gate`, could change what `input` gets.
fn trusted_maps(stmts: &[Stmt]) -> HashSet<&str> {
    let mut params = HashSet::new();
    let mut decls: HashMap<&str, Vec<Option<&Expr>>> = HashMap::new();
    let mut uses: HashMap<&str, usize> = HashMap::new();
    let mut input_args: HashMap<&str, usize> = HashMap::new();
    let mut bodies = vec![stmts];
    while let Some(body) = bodies.pop() {
        visit(body, &mut |node| match node {
            Node::Stmt(Stmt::Class { body, .. }) => bodies.push(body),
            Node::Stmt(Stmt::MethodDef { params: p, .. }) | Node::Expr(Expr::Closure { params: p, .. }) => {
                params.extend(p.iter().map(String::as_str));
            }
            Node::Stmt(Stmt::Decl { names, value, .. }) => {
                for name in names {
                    let map = match value {
                        Some(v @ Expr::Map { .. }) if names.len() == 1 => Some(v),
                        _ => None,
                    };
                    decls.entry(name.as_str()).or_default().push(map);
                }
            }
            Node::Expr(Expr::Ident { name, .. }) => *uses.entry(name.as_str()).or_default() += 1,
            Node::Expr(e @ Expr::Call { .. }) => {
                let Some(section) = e.section() else { return };
                if section.name != "input" {
                    return;
                }
                for arg in section.args {
                    if let Arg::Pos(Expr::Ident { name, .. }) = arg {
                        *input_args.entry(name.as_str()).or_default() += 1;
                    }
                }
            }
            _ => {}
        });
    }
    decls
        .into_iter()
        .filter(|(name, values)| {
            !params.contains(name) && values.iter().all(|v| v.is_some_and(has_submitter)) && uses.get(name) == input_args.get(name)
        })
        .map(|(name, _)| name)
        .collect()
}
