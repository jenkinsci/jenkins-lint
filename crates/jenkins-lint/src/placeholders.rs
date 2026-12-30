//! `sh 'make ${env.TARGET}'`: a Groovy placeholder in a single-quoted
//! string, which Groovy does not fill in.

use crate::ast::{visit, Arg, Expr, Node, Stmt};
use crate::diag::{Diagnostic, Pos};
use crate::lexer::Comment;

/// A `${env.X}`, `${params.X}` or `${currentBuild.X}` in a single-quoted
/// string passed to a step.
pub const SINGLE_QUOTED_PLACEHOLDER: &str = "single-quoted-placeholder";

/// The steps whose text runs in a shell or is printed, and the named
/// parameter that holds it.
const STEPS: &[(&str, &str)] = &[
    ("sh", "script"),
    ("bat", "script"),
    ("powershell", "script"),
    ("pwsh", "script"),
    ("echo", "message"),
    ("error", "message"),
];

pub fn check(src: &str, stmts: &[Stmt], comments: &[Comment]) -> Vec<Diagnostic> {
    let lines: Vec<&str> = src.lines().collect();
    let single = |e: &Expr| {
        let pos = e.pos();
        lines.get(pos.line - 1).and_then(|l| l.chars().nth(pos.col - 1)) == Some('\'')
    };
    let mut out = Vec::new();
    visit(stmts, &mut |node| {
        let Node::Expr(Expr::Call { callee, args, .. }) = node else {
            return;
        };
        let Some((step, param)) = callee.method_name().and_then(|n| STEPS.iter().find(|(s, _)| *s == n)) else {
            return;
        };
        let text = args.iter().find_map(|a| match a {
            Arg::Pos(v) => Some(v),
            Arg::Named { key, value, .. } if key == param => Some(value),
            Arg::Named { .. } => None,
        });
        let Some(text @ Expr::Str { value, interp: false, .. }) = text else {
            return;
        };
        // An ignore comment above the string covers all its lines.
        if !single(text) || crate::rules::ignored(comments, SINGLE_QUOTED_PLACEHOLDER, text.pos().line) {
            return;
        }
        let found = placeholders(value);
        let Some((obj, name)) = found.first() else { return };
        let shown = found.iter().map(|(o, n)| format!("${{{o}.{n}}}")).collect::<Vec<_>>().join(", ");
        // How the script reads an environment variable.
        let var = |v: &str| match *step {
            "bat" => format!("%{v}%"),
            "powershell" | "pwsh" => format!("$env:{v}"),
            _ => format!("${v}"),
        };
        let instead = match (*step, obj.as_str()) {
            ("echo" | "error", _) => format!("a double-quoted string: \"...${{{obj}.{name}}}...\""),
            (_, "currentBuild") => format!(
                "withEnv([\"NAME=${{{obj}.{name}}}\"]) {{ ... }} around the step, and {} in the script",
                var("NAME")
            ),
            _ => format!("the environment variable {}, which Jenkins sets", var(name)),
        };
        let what = match *step {
            "echo" | "error" => format!("{step} prints {shown} as it is"),
            "sh" => format!("the shell gets {shown} as it is and fails with \"Bad substitution\""),
            _ => format!("{step} gets {shown} as it is, not the value"),
        };
        out.push(
            Diagnostic::warning(
                in_later_line(&lines, text.pos()).unwrap_or(text.pos()),
                format!("Groovy does not fill in {shown} in a single-quoted string, so {what}. Use {instead}."),
            )
            .code(SINGLE_QUOTED_PLACEHOLDER),
        );
    });
    out
}

/// Where the first placeholder of the `'''` string at `start` is, when it is
/// on a later line than the string starts at.
fn in_later_line(lines: &[&str], start: Pos) -> Option<Pos> {
    for (n, line) in lines.iter().enumerate().skip(start.line - 1) {
        let first = n == start.line - 1;
        let chars: Vec<char> = line.chars().collect();
        let mut i = if first { start.col - 1 } else { 0 };
        if first {
            if !chars.get(i..)?.starts_with(&['\''; 3]) {
                return None;
            }
            i += 3;
        }
        while i < chars.len() {
            let rest = &chars[i..];
            match chars[i] {
                // `\$` is a `$` in the string.
                '\\' if rest.get(1) != Some(&'$') => i += 1,
                '\'' if rest.starts_with(&['\''; 3]) => return None,
                '$' if rest.get(1) == Some(&'{') => {
                    let end = rest.iter().position(|c| *c == '}').map_or(rest.len(), |e| e + 1);
                    if !placeholders(&rest[..end].iter().collect::<String>()).is_empty() {
                        return (!first).then_some(Pos { line: n + 1, col: i + 1 });
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }
    None
}

/// The `${env.X}`, `${params.X}` and `${currentBuild.X}` in a text.
fn placeholders(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find("${") {
        rest = &rest[i + 2..];
        let inner = rest.trim_start();
        for obj in ["env", "params", "currentBuild"] {
            let Some(after) = inner.strip_prefix(obj).and_then(|a| a.strip_prefix('.')) else {
                continue;
            };
            let name: String = after.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            let next = after[name.len()..].trim_start().chars().next();
            if name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && next == Some('}') {
                let p = (obj.to_string(), name);
                if !out.contains(&p) {
                    out.push(p);
                }
            }
        }
    }
    out
}
