//! Pipeline steps called in a `@NonCPS` method, which Jenkins does not run
//! as written.

use crate::ast::{visit, Expr, Node, Stmt};
use crate::diag::{Diagnostic, Pos};
use crate::rules::Annotation;

/// A step that is not instantaneous, called in a `@NonCPS` method.
pub const STEP_IN_NONCPS: &str = "step-in-noncps";

/// Steps that run on an agent, wait, or take a block. `echo`, `error`,
/// `properties` and other instantaneous steps are not here.
const STEPS: &[&str] = &[
    // Run on an agent, or wait.
    "archiveArtifacts",
    "bat",
    "build",
    "checkout",
    "deleteDir",
    "fileExists",
    "git",
    "input",
    "junit",
    "powershell",
    "pwsh",
    "readFile",
    "sh",
    "sleep",
    "stash",
    "unstash",
    "writeFile",
    // Take a block.
    "catchError",
    "dir",
    "lock",
    "node",
    "parallel",
    "retry",
    "stage",
    "timeout",
    "waitUntil",
    "warnError",
    "withCredentials",
    "withEnv",
    "ws",
];

/// Warnings for the steps above in `@NonCPS` methods, and in closures there.
pub fn check(stmts: &[Stmt], annotations: &[Annotation]) -> Vec<Diagnostic> {
    // Methods and variables of the same name, which the file can call.
    let mut defined: Vec<&str> = Vec::new();
    let mut methods: Vec<(&str, Pos, &[Stmt])> = Vec::new();
    visit(stmts, &mut |node| match node {
        Node::Stmt(Stmt::MethodDef {
            name, params, body, pos, ..
        }) => {
            defined.push(name);
            defined.extend(params.iter().map(String::as_str));
            methods.push((name, *pos, body));
        }
        Node::Stmt(Stmt::Decl { names, .. }) => defined.extend(names.iter().map(String::as_str)),
        Node::Expr(Expr::Closure { params, .. }) => defined.extend(params.iter().map(String::as_str)),
        _ => {}
    });
    let mut out = Vec::new();
    for a in annotations.iter().filter(|a| a.name == "NonCPS") {
        // The method it is on: the next one, on its line or the two after.
        let Some((method, _, body)) = methods
            .iter()
            .filter(|(_, pos, _)| *pos >= a.pos && pos.line <= a.pos.line + 2)
            .min_by_key(|(_, pos, _)| *pos)
        else {
            continue;
        };
        visit(body, &mut |node| {
            let Node::Expr(Expr::Call { callee, pos, .. }) = node else { return };
            let Expr::Ident { name, .. } = callee.as_ref() else { return };
            if !STEPS.contains(&name.as_str()) || defined.contains(&name.as_str()) {
                return;
            }
            out.push(
                Diagnostic::warning(
                    *pos,
                    format!(
                        "{name} is a Pipeline step, but {method}() is @NonCPS, so Jenkins does not run it as \
                         written: it logs \"expected to call {method} but wound up catching {name}\", skips the \
                         rest of the method, and {method}() returns the step's result instead. Remove @NonCPS, or \
                         call the step outside the method."
                    ),
                )
                .code(STEP_IN_NONCPS),
            );
        });
    }
    out.sort_by_key(|d| d.pos);
    out.dedup_by_key(|d| d.pos);
    out
}
