//! `sh "deploy --version '\$VERSION'"`: an environment variable alone in
//! the shell's single quotes, which the shell does not expand.

use crate::ast::{visit, Arg, Expr, Node, Stmt, StrPart};
use crate::diag::{Diagnostic, Pos};
use crate::lexer::Comment;
use crate::rules::fix::Source;
use crate::shell;
use std::collections::HashSet;

/// A `'$NAME'` in an `sh` script, where NAME is a variable of the build.
pub const SINGLE_QUOTED_VARIABLE: &str = "single-quoted-variable";

/// Variables that Jenkins sets in the builds of a multibranch project.
const BRANCH_VARIABLES: &[&str] = &["BRANCH_NAME", "CHANGE_ID", "GIT_BRANCH", "GIT_COMMIT", "GIT_URL", "TAG_NAME"];

pub fn check(src: &str, stmts: &[Stmt], comments: &[Comment]) -> Vec<Diagnostic> {
    let mut names = None;
    let mut source = None;
    let mut out = Vec::new();
    visit(stmts, &mut |node| {
        let Node::Expr(Expr::Call { callee, args, .. }) = node else {
            return;
        };
        if callee.method_name() != Some("sh") {
            return;
        }
        let script = args.iter().find_map(|a| match a {
            Arg::Pos(v) => Some(v),
            Arg::Named { key, value, .. } if key == "script" => Some(value),
            Arg::Named { .. } => None,
        });
        let Some(Expr::Str { value, parts, pos, .. }) = script else {
            return;
        };
        let text = text(value, parts);
        let mut found: Vec<(usize, String)> = shell::single_quoted(&text)
            .iter()
            .filter(|q| text.get(q.from) == Some(&'$'))
            .filter(|q| !shell::runs_scripts(&q.command) && !shell::reads_dollars(&q.command))
            .map(|q| (q.from, text[q.from..q.to].iter().collect()))
            .collect();
        if found.is_empty() {
            return;
        }
        let names = names.get_or_insert_with(|| variables(stmts));
        found.retain(|(_, word)| {
            let name = word.strip_prefix("${").and_then(|w| w.strip_suffix('}')).or(word.strip_prefix('$'));
            name.is_some_and(|n| names.contains(n))
        });
        let Some((first, word)) = found.first() else { return };
        // An ignore comment above the string covers all its lines.
        if crate::rules::ignored(comments, SINGLE_QUOTED_VARIABLE, pos.line) {
            return;
        }
        // The same word may be in the text before, in other quotes.
        let before = text[..*first].iter().collect::<String>().matches(&format!("'{word}'")).count();
        let source = source.get_or_insert_with(|| Source::new(src));
        let mut shown: Vec<&str> = Vec::new();
        for (_, w) in &found {
            if !shown.contains(&w.as_str()) {
                shown.push(w);
            }
        }
        out.push(
            Diagnostic::warning(
                written(source, *pos, word, before).unwrap_or(*pos),
                format!(
                    "The shell does not expand {} in single quotes, so the command gets the name, not the value. \
                     Use double quotes: \"{word}\".",
                    shown.join(", ")
                ),
            )
            .code(SINGLE_QUOTED_VARIABLE),
        );
    });
    out
}

/// The script as the shell gets it, with a mark for each placeholder.
fn text(value: &str, parts: &[StrPart]) -> Vec<char> {
    if parts.is_empty() {
        return value.chars().collect();
    }
    let mut out = Vec::new();
    for p in parts {
        match p {
            StrPart::Text(t) => out.extend(t.chars()),
            StrPart::Placeholder(_) => out.push(shell::PLACEHOLDER),
        }
    }
    out
}

/// Where the literal at `start` has its `nth` `'$NAME'`, counted from 0:
/// the `$`. The quotes and the `$` may be escaped for Groovy.
fn written(source: &Source, start: Pos, word: &str, nth: usize) -> Option<Pos> {
    let c = source.chars();
    let from = source.index(start)?;
    let quote = *c.get(from)?;
    if quote != '\'' && quote != '"' {
        return None;
    }
    let len = if c.get(from..from + 3) == Some(&[quote; 3]) { 3 } else { 1 };
    let word: Vec<char> = word.chars().collect();
    let closes = |i: usize| c.get(i) == Some(&'\'') || c.get(i..i + 2) == Some(&['\\', '\'']);
    let (mut seen, mut escaped) = (0, false);
    for i in from + len..c.len() {
        if !escaped && c.get(i..i + len) == Some(&[quote; 3][..len]) {
            break;
        }
        // In double quotes, Groovy fills in a `$` that is not escaped.
        let after_backslash = c[i - 1] == '\\' && c[i - 2] == '\'';
        let opens = after_backslash || (quote == '\'' && c[i - 1] == '\'');
        if opens && c[i..].starts_with(&word) && closes(i + word.len()) {
            if seen == nth {
                return Some(source.pos(i));
            }
            seen += 1;
        }
        escaped = !escaped && c[i] == '\\';
    }
    None
}

/// The environment variables that the file gives its steps: parameters,
/// `environment` and `withEnv` entries, credentials, and those Jenkins sets.
fn variables(stmts: &[Stmt]) -> HashSet<String> {
    let mut out: HashSet<String> = crate::rules::JENKINS_VARIABLES
        .iter()
        .chain(BRANCH_VARIABLES)
        .map(|n| n.to_string())
        .collect();
    visit(stmts, &mut |node| {
        let e = match node {
            Node::Expr(e) => e,
            Node::Stmt(_) => return,
        };
        // `env.X = ...`
        if let Expr::Assign { target, .. } = e {
            if let Expr::Prop { obj, name, .. } = target.as_ref() {
                if matches!(obj.as_ref(), Expr::Ident { name, .. } if name == "env") {
                    out.insert(name.clone());
                }
            }
        }
        let Expr::Call { callee, args, .. } = e else { return };
        let values = args.iter().map(|a| match a {
            Arg::Pos(e) | Arg::Named { value: e, .. } => e,
        });
        match callee.method_name() {
            Some("parameters") => values.for_each(|v| parameters(v, &mut out)),
            Some("environment") => {
                for v in values {
                    let Expr::Closure { body, .. } = v else { continue };
                    for s in body {
                        if let Stmt::Expr(Expr::Assign { target, .. }) = s {
                            if let Expr::Ident { name, .. } = target.as_ref() {
                                out.insert(name.clone());
                            }
                        }
                    }
                }
            }
            Some("withEnv") => {
                for v in values {
                    let Expr::List { items, .. } = v else { continue };
                    for item in items {
                        let Expr::Str { value, parts, .. } = item else { continue };
                        let entry: String = text(value, parts).into_iter().collect();
                        if let Some((name, _)) = entry.split_once('=') {
                            out.insert(name.to_string());
                        }
                    }
                }
            }
            // `string(credentialsId: 'id', variable: 'TOKEN')`
            _ => {
                for a in args {
                    if let Arg::Named {
                        key,
                        value: Expr::Str { value, interp: false, .. },
                        ..
                    } = a
                    {
                        if key == "variable" || key.ends_with("Variable") {
                            out.insert(value.clone());
                        }
                    }
                }
            }
        }
    });
    out
}

/// The `name: 'X'` of the declarations in a `parameters` block or list.
fn parameters(e: &Expr, out: &mut HashSet<String>) {
    let mut name = |key: &str, value: &Expr| {
        if let ("name", Expr::Str { value, interp: false, .. }) = (key, value) {
            out.insert(value.clone());
        }
    };
    match e {
        Expr::Call { args, .. } => {
            for a in args {
                if let Arg::Named { key, value, .. } = a {
                    name(key, value);
                }
            }
        }
        Expr::Map { entries, .. } => {
            for (k, v) in entries {
                if let Expr::Str { value: key, .. } = k {
                    name(key, v);
                }
            }
        }
        Expr::List { items, .. } => items.iter().for_each(|i| parameters(i, out)),
        Expr::Closure { body, .. } => {
            for s in body {
                if let Stmt::Expr(e) = s {
                    parameters(e, out);
                }
            }
        }
        _ => {}
    }
}
