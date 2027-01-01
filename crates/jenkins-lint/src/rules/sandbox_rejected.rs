//! `sandbox-rejected`: code that the Groovy sandbox rejects.
//!
//! Jenkins runs every Jenkinsfile from SCM in the script-security sandbox.
//! A call outside its allowlist fails the build with "Scripts not permitted
//! to use ..." until an administrator approves it. The calls found here are
//! on its blacklist, or reach Jenkins itself: approving one gives anyone who
//! can change the file the same access to the controller.

use super::{Confidence, Finding, Persona, Rule, Severity};
use crate::ast::{visit, Expr, Node, Stmt};
use crate::diag::{Pos, Span};

pub static RULE: Rule = Rule {
    id: "sandbox-rejected",
    summary: "A call that the Groovy sandbox rejects, such as Jenkins.instance or new File(...)",
    severity: Severity::Medium,
};

/// What a rejected call reaches, and what to use instead.
struct Kind {
    reaches: &'static str,
    instead: &'static str,
}

const JENKINS: Kind = Kind {
    reaches: "the whole Jenkins controller",
    instead: "Move the code into a trusted shared library, or use a step or a plugin that does it",
};
const RAW_BUILD: Kind = Kind {
    reaches: "the build's internal object, and through it the whole Jenkins controller",
    instead: "Use what currentBuild offers, such as currentBuild.result, currentBuild.getBuildCauses() \
              or currentBuild.changeSets",
};
const FILE: Kind = Kind {
    reaches: "the controller's files, not the agent's workspace",
    instead: "Use readFile, writeFile or fileExists, which work in the workspace on the agent",
};
const ENV: Kind = Kind {
    reaches: "the environment of the Jenkins process",
    instead: "Read the build's environment with env.NAME",
};
const PROPERTY: Kind = Kind {
    reaches: "the system properties of the Jenkins process",
    instead: "Pass the value as a build parameter or an environment variable",
};
const OUTPUT: Kind = Kind {
    reaches: "the output of the Jenkins process, not the build log",
    instead: "Use echo or println, which write to the build log",
};
const PROCESS: Kind = Kind {
    reaches: "processes on the controller",
    instead: "Run commands with sh or bat, which run on the agent",
};

const FILE_CLASSES: &[&str] = &["File", "FileInputStream", "FileOutputStream", "FileReader", "FileWriter"];

pub fn check(src: &str, stmts: &[Stmt]) -> Vec<Finding> {
    // `File` is java.io.File unless the file imports another one.
    let other_file = src.lines().any(|l| {
        let l = l.trim().trim_end_matches(';');
        l.starts_with("import ") && l.ends_with(".File") && !l.ends_with("java.io.File")
    });
    let mut findings = Vec::new();
    visit(stmts, &mut |node| {
        let Node::Expr(e) = node else { return };
        let hit = match e {
            Expr::New { ty, pos, .. } => {
                let class = ty.strip_prefix("java.io.").unwrap_or(ty);
                (FILE_CLASSES.contains(&class) && !(other_file && ty == "File"))
                    .then(|| (format!("new {ty}(...)"), *pos, after(*pos, "new ".len() + ty.len()), &FILE))
            }
            Expr::Prop { obj, name, pos, .. } => match name.as_str() {
                "instance" | "instanceOrNull" if is_jenkins(obj) => {
                    Some((format!("{}.{name}", obj.render()), start(obj), past(src, *pos, name), &JENKINS))
                }
                "rawBuild" => Some((format!("{}.rawBuild", obj.render()), start(obj), past(src, *pos, name), &RAW_BUILD)),
                "out" | "err" if is_system(obj) => Some((format!("{}.{name}", obj.render()), start(obj), past(src, *pos, name), &OUTPUT)),
                _ => None,
            },
            Expr::Call { callee, .. } => match callee.as_ref() {
                Expr::Prop { obj, name, pos, .. } => called(obj, name, other_file).map(|kind| {
                    let shown = match name.as_str() {
                        "execute" if matches!(obj.as_ref(), Expr::List { .. }) => "[...].execute()".to_string(),
                        "execute" => "'...'.execute()".to_string(),
                        _ => format!("{}.{name}()", obj.render()),
                    };
                    // The receiver of `execute` may be a long string: point at the method.
                    let from = if name == "execute" { *pos } else { start(obj) };
                    (shown, from, past(src, *pos, name), kind)
                }),
                _ => None,
            },
            _ => None,
        };
        let Some((shown, pos, end, kind)) = hit else { return };
        findings.push(Finding {
            rule: RULE.id,
            severity: Severity::Medium,
            confidence: Confidence::High,
            persona: Persona::Pedantic,
            message: format!(
                "{shown} reaches {}: the Groovy sandbox, which runs every Jenkinsfile from SCM, rejects it with \
                 \"Scripts not permitted to use ...\", and an administrator who approves it gives anyone who can \
                 change this file that access. {}.",
                kind.reaches, kind.instead
            ),
            span: Span { start: pos, end },
            stmt_line: pos.line,
            fix: None,
            related: Vec::new(),
            help: None,
        });
    });
    findings
}

/// What a call `obj.name(...)` reaches, when the sandbox rejects it.
fn called(obj: &Expr, name: &str, other_file: bool) -> Option<&'static Kind> {
    let class = obj.render();
    let class = class.strip_prefix("java.lang.").unwrap_or(&class);
    match name {
        "getInstance" | "getInstanceOrNull" | "get" if is_jenkins(obj) => Some(&JENKINS),
        "getRawBuild" => Some(&RAW_BUILD),
        "getenv" if class == "System" => Some(&ENV),
        "getProperty" if class == "System" => Some(&PROPERTY),
        "exit" if class == "System" => Some(&PROCESS),
        "getRuntime" if class == "Runtime" => Some(&PROCESS),
        "createTempFile" | "listRoots" if (class == "File" && !other_file) || class == "java.io.File" => Some(&FILE),
        // `'ls'.execute()`, `"git ${x}".execute()`, `['ls', '-l'].execute()`:
        // on a variable, `execute` may be another method.
        "execute" if matches!(obj, Expr::Str { .. } | Expr::List { .. }) => Some(&PROCESS),
        _ => None,
    }
}

fn is_system(e: &Expr) -> bool {
    matches!(e.render().as_str(), "System" | "java.lang.System")
}

/// `Jenkins`, `Hudson` and their full names.
fn is_jenkins(e: &Expr) -> bool {
    matches!(
        e.render().as_str(),
        "Jenkins" | "jenkins.model.Jenkins" | "Hudson" | "hudson.model.Hudson"
    )
}

/// Where an expression starts: `Jenkins` in `jenkins.model.Jenkins`.
fn start(e: &Expr) -> Pos {
    match e {
        Expr::Prop { obj, .. } => start(obj),
        e => e.pos(),
    }
}

/// Just past `name`, which is at `pos` or after the `.` there.
fn past(src: &str, pos: Pos, name: &str) -> Pos {
    let dot = src
        .lines()
        .nth(pos.line - 1)
        .and_then(|l| l.chars().nth(pos.col - 1))
        .is_some_and(|c| c == '.' || c == '?');
    after(pos, name.chars().count() + usize::from(dot))
}

/// `len` characters after `pos`, on its line.
fn after(pos: Pos, len: usize) -> Pos {
    Pos { col: pos.col + len, ..pos }
}
