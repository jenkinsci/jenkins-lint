//! Checks of Scripted Pipelines: code that Groovy compiles, but that Jenkins
//! fails on when it runs.

use crate::ast::{visit, Arg, Expr, Node, Stmt};
use crate::diag::Diagnostic;

/// A Declarative directive, such as `environment { }`, outside a
/// `pipeline { }` block.
pub const DECLARATIVE_IN_SCRIPTED: &str = "declarative-in-scripted";

/// The Declarative directives that take a block, and what Scripted code
/// uses instead.
const DIRECTIVES: &[(&str, &str)] = &[
    ("agent", "node('label') { ... }"),
    ("environment", "withEnv(['NAME=value']) { ... }"),
    ("options", "properties([...]), or timeout(...) { ... } around the steps"),
    ("parameters", "properties([parameters([...])])"),
    ("post", "try { ... } catch (e) { ... } finally { ... }"),
    ("stages", "the stage('...') { ... } calls, directly in node { ... }"),
    ("steps", "the steps, directly in stage('...') { ... }"),
    ("tools", "tool name: '...', type: '...'"),
    ("triggers", "properties([pipelineTriggers([...])])"),
    ("when", "if (...) { ... }"),
];

/// Warnings for the Declarative directives in a file that has no
/// `pipeline { }` block. Jenkins runs them as steps, which do not exist.
pub fn check(stmts: &[Stmt]) -> Vec<Diagnostic> {
    // A method or a closure of the same name, which the file can call.
    let mut defined: Vec<&str> = Vec::new();
    visit(stmts, &mut |node| match node {
        Node::Stmt(Stmt::MethodDef { name, .. }) => defined.push(name),
        Node::Stmt(Stmt::Decl { names, .. }) => defined.extend(names.iter().map(String::as_str)),
        Node::Expr(Expr::Assign { target, .. }) => {
            if let Expr::Ident { name, .. } = target.as_ref() {
                defined.push(name)
            }
        }
        _ => {}
    });
    // A pipeline block in a method, as a library step or a loaded file has it.
    let mut pipeline = false;
    visit(stmts, &mut |node| {
        if let Node::Stmt(s) = node {
            pipeline |= s.section().is_some_and(|s| s.name == "pipeline" && s.body.is_some());
        }
    });
    if pipeline {
        return Vec::new();
    }
    let mut w = Walker {
        defined,
        scope: Vec::new(),
        out: Vec::new(),
    };
    w.stmts(stmts);
    w.out
}

/// The statements in order, with the calls around each.
struct Walker<'a> {
    defined: Vec<&'a str>,
    scope: Vec<&'a str>,
    out: Vec<Diagnostic>,
}

impl<'a> Walker<'a> {
    fn stmts(&mut self, stmts: &'a [Stmt]) {
        for s in stmts {
            match s {
                Stmt::Expr(e) => {
                    self.report(s);
                    self.expr(e);
                }
                Stmt::Decl { value: Some(v), .. } => self.expr(v),
                Stmt::MethodDef { body, .. } => self.stmts(body),
                Stmt::Control { bodies, .. } => bodies.iter().for_each(|b| self.stmts(b)),
                Stmt::Decl { .. } | Stmt::Class { .. } | Stmt::Other { .. } => {}
            }
        }
    }

    fn exprs(&mut self, es: impl IntoIterator<Item = &'a Expr>) {
        es.into_iter().for_each(|e| self.expr(e));
    }

    fn expr(&mut self, e: &'a Expr) {
        let arg = |a: &'a Arg| match a {
            Arg::Pos(v) | Arg::Named { value: v, .. } => v,
        };
        match e {
            Expr::Closure { body, .. } => self.stmts(body),
            Expr::Call { callee, args, .. } => {
                self.expr(callee);
                self.scope.push(match callee.as_ref() {
                    Expr::Prop { name, .. } => name,
                    c => c.method_name().unwrap_or(""),
                });
                self.exprs(args.iter().map(arg));
                self.scope.pop();
            }
            Expr::New { args, .. } => self.exprs(args.iter().map(arg)),
            Expr::List { items, .. } => self.exprs(items),
            Expr::Map { entries, .. } => self.exprs(entries.iter().flat_map(|(k, v)| [k, v])),
            Expr::Prop { obj, .. } | Expr::Unary { expr: obj, .. } => self.expr(obj),
            Expr::Index { obj, index, .. } => {
                self.expr(obj);
                self.exprs(index);
            }
            Expr::Binary { lhs, rhs, .. } => self.exprs([lhs.as_ref(), rhs.as_ref()]),
            Expr::Ternary { cond, then, other, .. } => self.exprs([cond.as_ref(), then.as_ref(), other.as_ref()]),
            Expr::Assign { target, value, .. } => self.exprs([target.as_ref(), value.as_ref()]),
            Expr::Str { .. } | Expr::Ident { .. } | Expr::Num { .. } => {}
        }
    }

    /// In `node` or `stage`, or outside any call: not in Job DSL's `job('x') { }`,
    /// a library step's own DSL such as `myPipeline { agent { } }`, or a directive.
    fn in_scripted_code(&self) -> bool {
        !self.scope.iter().any(|n| DIRECTIVES.iter().any(|(d, _)| d == n))
            && (self.scope.is_empty() || self.scope.iter().any(|n| *n == "node" || *n == "stage"))
    }

    fn report(&mut self, s: &Stmt) {
        let Some(section) = s.section() else { return };
        let (Some(_), true) = (section.body, section.args.is_empty()) else {
            return;
        };
        let Some((name, instead)) = DIRECTIVES.iter().find(|(d, _)| *d == section.name) else {
            return;
        };
        if self.defined.contains(name) || !self.in_scripted_code() {
            return;
        }
        self.out.push(
            Diagnostic::warning(
                section.pos,
                format!(
                    "{name} is a Declarative Pipeline directive, but this file has no pipeline block, so Jenkins \
                 fails here with \"No such DSL method '{name}'\". In a Scripted Pipeline, use {instead}."
                ),
            )
            .code(DECLARATIVE_IN_SCRIPTED),
        );
    }
}

#[cfg(test)]
mod tests {
    use crate::check::lint;

    /// The line and first word of each declarative-in-scripted warning.
    fn warned(src: &str) -> Vec<(usize, String)> {
        lint(src)
            .diagnostics
            .iter()
            .filter(|d| d.code == Some(super::DECLARATIVE_IN_SCRIPTED))
            .map(|d| (d.pos.line, d.message.split(' ').next().unwrap().to_string()))
            .collect()
    }

    #[test]
    fn directives_in_scripted_code() {
        let src = "node {\n    agent { docker { image 'maven' } }\n    stage('Build') {\n        environment {\n            A = '1'\n        }\n        steps {\n            sh 'make'\n        }\n        when { branch 'main' }\n    }\n    post {\n        always { echo 'done' }\n    }\n}\n";
        let got = warned(src);
        let want = [(2, "agent"), (4, "environment"), (7, "steps"), (10, "when"), (12, "post")];
        assert_eq!(got, want.map(|(l, w)| (l, w.to_string())));
        assert_eq!(
            warned("parameters {\n    string(name: 'A')\n}\n"),
            vec![(1, "parameters".to_string())]
        );
        // In other steps, around or inside node and stage.
        assert_eq!(
            warned("timestamps {\n    node {\n        stage('a') {\n            timeout(5) {\n                steps { sh 'make' }\n            }\n        }\n    }\n}\n"),
            vec![(5, "steps".to_string())]
        );
    }

    #[test]
    fn not_reported() {
        // Declarative, even in a method of a library step.
        assert!(warned("pipeline {\n    agent any\n    stages { stage('a') { steps { echo 'a' } } }\n}\n").is_empty());
        assert!(warned("def call() {\n    pipeline {\n        agent any\n        environment { A = '1' }\n        stages { stage('a') { steps { echo 'a' } } }\n    }\n}\n").is_empty());
        // The Scripted forms, and directives without a block.
        assert!(warned(
            "node {\n    withEnv(['A=1']) { sh 'make' }\n    properties([parameters([string(name: 'A')])])\n    input 'Go?'\n}\n"
        )
        .is_empty());
        // A method or closure of the same name.
        assert!(warned("def environment(Closure c) { withEnv(['A=1'], c) }\nnode {\n    environment { sh 'make' }\n}\n").is_empty());
        assert!(warned("def steps = { body -> body() }\nnode {\n    steps { sh 'make' }\n}\n").is_empty());
        // A method of another object, and an ignore comment.
        assert!(warned("node {\n    config.environment { sh 'make' }\n}\n").is_empty());
        assert!(warned("node {\n    // jenkins-lint: ignore[declarative-in-scripted]\n    environment { A = '1' }\n}\n").is_empty());
        // Job DSL, and a library step's own DSL.
        assert!(warned(
            "job('build') {\n    parameters { stringParam('A', 'b') }\n    triggers { scm('H/5 * * * *') }\n    steps { shell('make') }\n}\n"
        )
        .is_empty());
        assert!(warned(
            "myPipeline {\n    agent { label 'linux' }\n    stages { stage('a') { steps { echo 'a' } } }\n    post { always { echo 'x' } }\n}\n"
        )
        .is_empty());
    }
}
