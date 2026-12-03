//! `sh 'make ${env.TARGET}'`: a Groovy placeholder in a single-quoted
//! string, which Groovy does not fill in.

use crate::ast::{visit, Arg, Expr, Node, Stmt};
use crate::diag::Diagnostic;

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

pub fn check(src: &str, stmts: &[Stmt]) -> Vec<Diagnostic> {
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
        if !single(text) {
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
                text.pos(),
                format!("Groovy does not fill in {shown} in a single-quoted string, so {what}. Use {instead}."),
            )
            .code(SINGLE_QUOTED_PLACEHOLDER),
        );
    });
    out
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

#[cfg(test)]
mod tests {
    use crate::check::lint;

    /// The line and message of each single-quoted-placeholder warning.
    fn warned(src: &str) -> Vec<(usize, String)> {
        lint(src)
            .diagnostics
            .iter()
            .filter(|d| d.code == Some(super::SINGLE_QUOTED_PLACEHOLDER))
            .map(|d| (d.pos.line, d.message.clone()))
            .collect()
    }

    #[test]
    fn placeholders_in_single_quotes() {
        let src = "node {\n    sh 'docker rm -f ${env.NAME} || true'\n    sh script: '''\n        if [ \"${params.ENV}\" = prod ]; then exit 1; fi\n    ''', label: 'check'\n    echo 'Built ${env.BUILD_URL}'\n    bat 'build.cmd ${params.TARGET}'\n}\n";
        let got = warned(src);
        assert_eq!(got.iter().map(|(l, _)| *l).collect::<Vec<_>>(), [2, 3, 6, 7]);
        assert!(
            got[0]
                .1
                .contains("so the shell gets ${env.NAME} as it is and fails with \"Bad substitution\". Use the environment variable $NAME"),
            "{}",
            got[0].1
        );
        assert!(got[2].1.contains("Use a double-quoted string"), "{}", got[2].1);
        assert!(got[3].1.contains("%TARGET%"), "{}", got[3].1);
        // currentBuild is not an environment variable: withEnv, read the way each step reads one.
        let src = "node {\n    sh 'echo ${currentBuild.result}'\n    bat 'echo ${currentBuild.result}'\n    pwsh 'echo ${currentBuild.result}'\n    powershell 'echo ${params.P}'\n}\n";
        let got = warned(src);
        assert_eq!(got.len(), 4);
        for (i, var) in ["$NAME in the script", "%NAME% in the script", "$env:NAME in the script", "$env:P,"]
            .iter()
            .enumerate()
        {
            assert!(got[i].1.contains(var), "{}", got[i].1);
        }
        // In Declarative, and two placeholders in one string.
        let src = "pipeline {\n    agent any\n    stages {\n        stage('a') {\n            steps {\n                sh 'echo ${env.A} ${params.B} ${env.A}'\n            }\n        }\n    }\n}\n";
        let got = warned(src);
        assert_eq!(got.len(), 1);
        assert!(
            got[0].1.starts_with("Groovy does not fill in ${env.A}, ${params.B} in"),
            "{}",
            got[0].1
        );
    }

    #[test]
    fn not_reported() {
        // Double quotes, shell variables, Maven properties, other steps, and an ignore comment.
        assert!(warned("node {\n    sh \"make ${env.TARGET}\"\n    sh 'make $TARGET ${TARGET}'\n    sh 'mvn -Dv=${project.version} ${parsedVersion.majorVersion}'\n    writeFile file: 'a', text: '${env.A}'\n}\n").is_empty());
        assert!(warned("node {\n    // jenkins-lint: ignore[single-quoted-placeholder]\n    sh 'echo ${env.A}'\n}\n").is_empty());
    }
}
