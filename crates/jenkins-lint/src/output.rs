//! What jenkins-lint prints for a file: text lines, or a JSON report.

use std::collections::HashSet;
use std::ops::Range;

use annotate_snippets::{AnnotationKind, Level, Renderer, Snippet};
use serde::Serialize;

use crate::diag::{Diagnostic, Pos, Report, Span};
use crate::rules::fix::{Fix, Mode};
use crate::rules::{Finding, Severity, RULES};

/// A file's text, to find the bytes of positions in, which the lexer counts
/// in characters.
pub struct Text<'a> {
    src: &'a str,
    /// The byte where each line starts.
    lines: Vec<usize>,
}

impl<'a> Text<'a> {
    pub fn new(src: &'a str) -> Self {
        let mut lines = vec![0];
        lines.extend(src.match_indices('\n').map(|(i, _)| i + 1));
        Text { src, lines }
    }

    /// The byte at `p`, or the end of its line or of the file when `p` is
    /// past it.
    fn byte(&self, p: Pos) -> usize {
        let Some(&start) = self.lines.get(p.line.saturating_sub(1)) else {
            return self.src.len();
        };
        let line = &self.src[start..];
        let line = &line[..line.find('\n').unwrap_or(line.len())];
        start + line.char_indices().nth(p.col.saturating_sub(1)).map_or(line.len(), |(i, _)| i)
    }

    /// The bytes of `span`, at least one character, so that a caret shows.
    fn range(&self, span: Span) -> Range<usize> {
        let start = self.byte(span.start);
        let end = self.byte(span.end).max(start);
        if end > start {
            return start..end;
        }
        let next = self.src[start..].chars().next().map_or(0, char::len_utf8);
        start..start + next
    }
}

/// How --output-format full looks: in color on a terminal, unless NO_COLOR
/// is set, or always with FORCE_COLOR.
pub fn renderer(terminal: bool) -> Renderer {
    let set = |name: &str| std::env::var_os(name).is_some_and(|v| !v.is_empty());
    if set("FORCE_COLOR") || (terminal && !set("NO_COLOR")) {
        Renderer::styled()
    } else {
        Renderer::plain()
    }
}

fn level(s: Severity) -> Level<'static> {
    match s {
        Severity::High => Level::ERROR.with_name("high"),
        Severity::Medium => Level::WARNING.with_name("medium"),
        Severity::Low => Level::NOTE.with_name("low"),
    }
}

/// The rules that the run has linked to: only the first finding of each
/// has the link.
#[derive(Default)]
pub struct Docs(HashSet<&'static str>);

impl Docs {
    fn first(&mut self, rule: &'static str) -> Option<String> {
        self.0.insert(rule).then(|| docs_url(rule))
    }
}

/// The errors and warnings of checking the file, each with the code it is
/// about, and a link to its docs.
pub fn diagnostics_full(path: &str, src: &str, report: &Report, r: &Renderer, docs: &mut Docs) -> String {
    let text = Text::new(src);
    report
        .diagnostics
        .iter()
        .map(|d| {
            let level = match d.severity {
                crate::diag::Severity::Error => Level::ERROR,
                crate::diag::Severity::Warning => Level::WARNING,
            };
            let at = text.range(Span { start: d.pos, end: d.pos });
            let mut title = level.primary_title(&d.message);
            if let Some(code) = d.code {
                title = title.id(code);
            }
            let mut group = title.element(Snippet::source(src).path(path).annotation(AnnotationKind::Primary.span(at)));
            if let Some(url) = d.code.and_then(|c| docs.first(c)) {
                group = group.element(Level::NOTE.with_name("docs").message(url));
            }
            r.render(&[group]) + "\n\n"
        })
        .collect()
}

/// The findings, each with the code it is about, the places that explain
/// it and a link to the rule. Those that `mode` fixes say so.
pub fn findings_full(path: &str, src: &str, findings: &[Finding], mode: Mode, r: &Renderer, docs: &mut Docs) -> String {
    let text = Text::new(src);
    findings
        .iter()
        .map(|f| {
            let mut snippet = Snippet::source(src)
                .path(path)
                .annotation(AnnotationKind::Primary.span(text.range(f.span)));
            for rel in &f.related {
                snippet = snippet.annotation(AnnotationKind::Context.span(text.range(rel.span)).label(&rel.label));
            }
            let mut group = level(f.severity).primary_title(&f.message).id(f.rule).element(snippet);
            if f.fix.as_ref().is_some_and(|x| mode.applies(x.disposition)) {
                group = group.element(Level::HELP.message("[*] fixable with the `--fix` option"));
            }
            if let Some(h) = &f.help {
                group = group.element(Level::HELP.message(h));
            }
            if let Some(url) = docs.first(f.rule) {
                group = group.element(Level::NOTE.with_name("docs").message(url));
            }
            r.render(&[group]) + "\n\n"
        })
        .collect()
}

/// The errors and warnings of checking the file, one line each and a link
/// to the docs.
pub fn diagnostics_text(path: &str, report: &Report, docs: &mut Docs) -> String {
    report
        .diagnostics
        .iter()
        .map(|d| match d.code {
            Some(code) => format!(
                "{path}:{}:{}: {}: {code}: {}\n{}",
                d.pos.line,
                d.pos.col,
                d.severity,
                d.message,
                docs_line(code, docs)
            ),
            None => format!("{path}:{}:{}: {}: {}\n", d.pos.line, d.pos.col, d.severity, d.message),
        })
        .collect()
}

/// The findings, one line each and a link to the rule. Those that `mode`
/// fixes start with `[*]`.
pub fn findings_text(path: &str, findings: &[Finding], mode: Mode, docs: &mut Docs) -> String {
    findings
        .iter()
        .map(|f| {
            let fixable = if f.fix.as_ref().is_some_and(|x| mode.applies(x.disposition)) {
                "[*] "
            } else {
                ""
            };
            let hint = f.help.as_ref().map(|h| format!("  help: {h}\n")).unwrap_or_default();
            format!(
                "{path}:{}:{}: {}: {}: {fixable}{}\n{hint}{}",
                f.span.start.line,
                f.span.start.col,
                f.severity,
                f.rule,
                f.message,
                docs_line(f.rule, docs)
            )
        })
        .collect()
}

fn docs_line(rule: &'static str, docs: &mut Docs) -> String {
    docs.first(rule).map(|url| format!("  docs: {url}\n")).unwrap_or_default()
}

/// The findings that --fix fixed, one line each, where they were.
pub fn fixed_text(path: &str, fixed: &[Finding]) -> String {
    fixed
        .iter()
        .map(|f| {
            format!(
                "{path}:{}:{}: fixed: {}: {}\n",
                f.span.start.line, f.span.start.col, f.rule, f.message
            )
        })
        .collect()
}

/// GitHub Actions workflow commands that annotate the lines of the file:
/// errors and high findings as errors, warnings and medium findings as
/// warnings, low findings as notices.
pub fn github_annotations(path: &str, report: &Report, findings: &[Finding]) -> String {
    let mut out = String::new();
    for d in &report.diagnostics {
        let level = match d.severity {
            crate::diag::Severity::Error => "error",
            crate::diag::Severity::Warning => "warning",
        };
        let title = d.code.map_or("jenkins-lint".to_string(), |c| format!("jenkins-lint ({c})"));
        out += &annotation(level, path, d.pos.line, d.pos.col, None, &title, &d.message);
    }
    for f in findings {
        let level = match f.severity {
            Severity::High => "error",
            Severity::Medium => "warning",
            Severity::Low => "notice",
        };
        let title = format!("jenkins-lint ({})", f.rule);
        let message = match &f.help {
            Some(h) => format!("{}\nhelp: {h}\nSee {}", f.message, help_url(f.rule)),
            None => format!("{} See {}", f.message, help_url(f.rule)),
        };
        let end = Some((f.span.end.line, f.span.end.col));
        out += &annotation(level, path, f.span.start.line, f.span.start.col, end, &title, &message);
    }
    out
}

fn annotation(level: &str, path: &str, line: usize, col: usize, end: Option<(usize, usize)>, title: &str, message: &str) -> String {
    let data = |s: &str| s.replace('%', "%25").replace('\r', "%0D").replace('\n', "%0A");
    let property = |s: &str| data(s).replace(':', "%3A").replace(',', "%2C");
    let end = match end {
        Some((l, c)) if l == line => format!(",endColumn={c}"),
        Some((l, _)) => format!(",endLine={l}"),
        None => String::new(),
    };
    format!(
        "::{level} file={},line={line},col={col}{end},title={}::{}\n",
        property(&path.replace('\\', "/")),
        property(title),
        data(message)
    )
}

fn help_url(rule: &str) -> String {
    RULES.iter().find(|r| r.id == rule).map(|r| r.help_url()).unwrap_or_default()
}

/// The page of a rule, or the section of errors.md of a code.
fn docs_url(rule: &str) -> String {
    match help_url(rule) {
        url if url.is_empty() => format!("https://jenkinsci.github.io/jenkins-lint/errors/#{rule}"),
        url => url,
    }
}

#[derive(Serialize)]
struct DiagnosticJson<'a> {
    line: usize,
    column: usize,
    end_line: usize,
    end_column: usize,
    severity: String,
    /// As SARIF's ruleId.
    code: &'static str,
    message: &'a str,
    help: String,
}

#[derive(Serialize)]
struct EditJson<'a> {
    line: usize,
    column: usize,
    end_line: usize,
    end_column: usize,
    text: &'a str,
}

#[derive(Serialize)]
struct FixJson<'a> {
    disposition: &'static str,
    edits: Vec<EditJson<'a>>,
}

#[derive(Serialize)]
struct FindingJson<'a> {
    rule: &'a str,
    severity: &'static str,
    confidence: &'static str,
    persona: &'static str,
    message: &'a str,
    line: usize,
    column: usize,
    end_line: usize,
    end_column: usize,
    help: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    hint: Option<&'a str>,
    fix: Option<FixJson<'a>>,
    related: Vec<RelatedJson<'a>>,
}

#[derive(Serialize)]
struct RelatedJson<'a> {
    line: usize,
    column: usize,
    end_line: usize,
    end_column: usize,
    message: &'a str,
}

/// One file in the JSON report.
#[derive(Serialize)]
pub struct FileJson<'a> {
    file: &'a str,
    declarative: bool,
    diagnostics: Vec<DiagnosticJson<'a>>,
    findings: Vec<FindingJson<'a>>,
    fixed: Vec<FindingJson<'a>>,
}

/// A file that could not be read, in the JSON report.
#[derive(Serialize)]
pub struct UnreadableJson<'a> {
    pub file: &'a str,
    pub error: &'a str,
}

fn diagnostic_json(d: &Diagnostic) -> DiagnosticJson<'_> {
    let code = crate::sarif::diagnostic_rule(d);
    DiagnosticJson {
        line: d.pos.line,
        column: d.pos.col,
        end_line: d.end.line,
        end_column: d.end.col,
        severity: d.severity.to_string(),
        code,
        message: &d.message,
        help: docs_url(code),
    }
}

fn fix_json(fix: &Fix) -> FixJson<'_> {
    FixJson {
        disposition: fix.disposition.name(),
        edits: vec![EditJson {
            line: fix.span.start.line,
            column: fix.span.start.col,
            end_line: fix.span.end.line,
            end_column: fix.span.end.col,
            text: &fix.text,
        }],
    }
}

fn finding_json(f: &Finding) -> FindingJson<'_> {
    FindingJson {
        rule: f.rule,
        severity: f.severity.name(),
        confidence: f.confidence.name(),
        persona: f.persona.name(),
        message: &f.message,
        line: f.span.start.line,
        column: f.span.start.col,
        end_line: f.span.end.line,
        end_column: f.span.end.col,
        help: help_url(f.rule),
        hint: f.help.as_deref(),
        fix: f.fix.as_ref().map(fix_json),
        related: f
            .related
            .iter()
            .map(|r| RelatedJson {
                line: r.span.start.line,
                column: r.span.start.col,
                end_line: r.span.end.line,
                end_column: r.span.end.col,
                message: &r.label,
            })
            .collect(),
    }
}

/// A file's entry in the JSON report.
pub fn file_json<'a>(path: &'a str, report: &'a Report, findings: &'a [Finding], fixed: &'a [Finding]) -> FileJson<'a> {
    FileJson {
        file: path,
        declarative: report.declarative,
        diagnostics: report.diagnostics.iter().map(diagnostic_json).collect(),
        findings: findings.iter().map(finding_json).collect(),
        fixed: fixed.iter().map(finding_json).collect(),
    }
}

#[cfg(test)]
mod tests {
    use crate::check::{find, fix, lint};
    use crate::rules::fix::Mode;
    use crate::rules::Filter;
    use crate::sarif::{sarif, Checked};

    use super::*;

    fn json(path: &str, report: &Report, findings: &[Finding], fixed: &[Finding]) -> String {
        serde_json::to_string(&file_json(path, report, findings, fixed)).unwrap()
    }

    #[test]
    fn fixes_are_checked_before_they_are_kept() {
        // The second script cannot be fixed: `.trim()` is not an
        // environment variable.
        let src =
            "withCredentials([string(credentialsId: 'c', variable: 'T')]) {\n    sh \"deploy ${T}\"\n    sh \"echo ${T.trim()}\"\n}\n";
        let filter = Filter::default();
        let all = fix(src, None, &filter, Mode::All).unwrap();
        assert_eq!(all.findings.iter().filter(|f| f.fix.is_some()).count(), 1);
        assert!(all.src.contains("sh 'deploy \"$T\"'"), "{}", all.src);
        assert_eq!((all.fixed.len(), all.remaining.len()), (1, 1));
        assert!(all.remaining[0].fix.is_none());
        // Its fix is unsafe, so --fix alone makes none.
        let safe = fix(src, None, &filter, Mode::Safe).unwrap();
        assert_eq!((safe.src.as_str(), safe.fixed.len()), (src, 0));
        assert!(safe.remaining[0].fix.is_some());
        let marked = findings_text("J", &all.findings, Mode::All, &mut Docs::default());
        assert!(
            marked.starts_with("J:2:16: high: secret-interpolation: [*] T is a secret"),
            "{marked}"
        );
        assert!(!findings_text("J", &all.findings, Mode::Safe, &mut Docs::default()).contains("[*]"));
        let out = json("J", &lint(&all.src), &all.remaining, &all.fixed);
        assert!(out.contains("\"fix\":null"), "{out}");
        assert!(
            out.contains("\"fixed\":[{\"rule\":\"secret-interpolation\"")
                && out.contains("\"fix\":{\"disposition\":\"unsafe\",\"edits\":[{\"line\":2,\"column\":8,\"end_line\":2,\"end_column\":21,\"text\":\"'deploy \\\"$T\\\"'\"}]}"),
            "{out}"
        );
        assert!(fixed_text("J", &all.fixed).starts_with("J:2:16: fixed: secret-interpolation: T is a secret"));
        let report = sarif(&[Checked {
            path: "J".to_string(),
            findings: all.findings.clone(),
            baselined: Vec::new(),
            diagnostics: Vec::new(),
        }]);
        assert!(
            report.contains("\"deletedRegion\":{\"startLine\":2,\"startColumn\":8,\"endLine\":2,\"endColumn\":21},\"insertedContent\":{\"text\":\"'deploy \\\"$T\\\"'\"}}]}],\"properties\":{\"disposition\":\"unsafe\"}}]"),
            "{report}"
        );
        // Nothing to fix: the file and its findings as they are.
        let none = fix("sh 'make'\n", None, &filter, Mode::All).unwrap();
        assert_eq!((none.src.as_str(), none.findings.len()), ("sh 'make'\n", 0));
    }

    #[test]
    fn github_annotations_escape_their_data() {
        let src = "withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {\n    sh \"deploy ${TOKEN}\"\n}\n";
        let out = github_annotations("ci/a,b:c%.groovy", &lint(src), &find(src, None, &Filter::default()).unwrap());
        assert!(
            out.starts_with("::error file=ci/a%2Cb%3Ac%25.groovy,line=2,col=16,endColumn=24,title=jenkins-lint (secret-interpolation)::TOKEN is a secret"),
            "{out}"
        );
        assert!(
            out.ends_with(" See https://jenkinsci.github.io/jenkins-lint/rules/secret-interpolation/\n"),
            "{out}"
        );
        // GitHub matches the path with `/`, also on Windows runners.
        let findings = find(src, None, &Filter::default()).unwrap();
        assert!(github_annotations("ci\\J", &lint(src), &findings).starts_with("::error file=ci/J,line=2"));
        let broken = "pipeline {\n    agent\n    stages { stage('A') { steps { echo 'x' } } }\n}\n";
        assert!(github_annotations("J", &lint(broken), &[]).starts_with("::error file=J,line=2,col=5,title=jenkins-lint::Not a valid"));
    }

    #[test]
    fn every_code_has_a_docs_section() {
        let page = include_str!("../../../docs/errors.md");
        for code in crate::steps::CODES.iter().chain(&["invalid-pipeline"]) {
            assert!(page.lines().any(|l| l == format!("## {code}")), "{code}");
            assert!(docs_url(code).ends_with(&format!("/errors/#{code}")));
        }
    }

    #[test]
    fn json_diagnostics_have_an_end_and_a_docs_link() {
        // An error ends after the word it starts at.
        let invalid = "pipeline {\n    agent\n    stages { stage('A') { steps { echo 'x' } } }\n}\n";
        let out = json("J", &lint(invalid), &[], &[]);
        assert!(
            out.contains("\"diagnostics\":[{\"line\":2,\"column\":5,\"end_line\":2,\"end_column\":10,\"severity\":\"error\",\"code\":\"invalid-pipeline\",\"message\":\"Not a valid"),
            "{out}"
        );
        assert!(
            out.contains("\"help\":\"https://jenkinsci.github.io/jenkins-lint/errors/#invalid-pipeline\"}],"),
            "{out}"
        );
        // A warning about a string: the whole string.
        let out = json("J", &lint("sh 'make ${env.TARGET}'\n"), &[], &[]);
        assert!(
            out.contains("{\"line\":1,\"column\":4,\"end_line\":1,\"end_column\":24,\"severity\":\"warning\",\"code\":\"single-quoted-placeholder\","),
            "{out}"
        );
        assert!(out.contains("\"help\":\"https://jenkinsci.github.io/jenkins-lint/errors/#single-quoted-placeholder\"}"));
        // Inside a placeholder, where no word of the file starts: one character.
        let out = json("J", &lint("sh \"${a +}\""), &[], &[]);
        assert!(out.contains("{\"line\":1,\"column\":10,\"end_line\":1,\"end_column\":11,"), "{out}");
        let checked = Checked {
            path: "J".to_string(),
            findings: Vec::new(),
            baselined: Vec::new(),
            diagnostics: lint(invalid).diagnostics,
        };
        assert!(
            sarif(&[checked]).contains("\"region\":{\"startLine\":2,\"startColumn\":5,\"endLine\":2,\"endColumn\":10}"),
            "sarif"
        );
    }

    #[test]
    fn reports() {
        let src = "withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {\n    sh \"deploy ${TOKEN}\"\n}\n";
        let findings = find(src, None, &Filter::default()).unwrap();
        let text = findings_text("J", &findings, Mode::Safe, &mut Docs::default());
        assert!(text.starts_with("J:2:16: high: secret-interpolation: TOKEN is a secret"), "{text}");
        assert!(text.ends_with("\n  docs: https://jenkinsci.github.io/jenkins-lint/rules/secret-interpolation/\n"));
        let out = json("J", &lint(src), &findings, &[]);
        assert!(out.contains("\"line\":2,\"column\":16,\"end_line\":2,\"end_column\":24"), "{out}");
        assert!(
            out.starts_with("{\"file\":\"J\",\"declarative\":false,\"diagnostics\":[],\"findings\":["),
            "{out}"
        );
        let checked = |path: &str, src: &str| Checked {
            path: path.to_string(),
            findings: find(src, None, &Filter::default()).unwrap_or_default(),
            baselined: Vec::new(),
            diagnostics: lint(src).diagnostics,
        };
        let out = sarif(&[checked("dir\\J", src)]);
        assert!(out.contains("\"uri\":\"dir/J\""), "{out}");
        assert!(out.contains("\"region\":{\"startLine\":2,\"startColumn\":16,\"endLine\":2,\"endColumn\":24}"));
        // A syntax error: no findings, and the error as Jenkins words it.
        let broken = "sh \"${a +}\"";
        assert!(find(broken, None, &Filter::default()).is_err());
        let report = lint(broken);
        assert!(diagnostics_text("J", &report, &mut Docs::default()).starts_with("J:1:10: error: "));
        assert!(json("J", &report, &[], &[]).contains("\"diagnostics\":[{\"line\":1"));
        assert!(sarif(&[checked("J", broken)]).contains("\"ruleId\":\"invalid-pipeline\""));
        // A Declarative error in Groovy that parses: reported with the findings.
        let invalid = "pipeline {\n    agent\n    stages { stage('A') { steps { echo 'x' } } }\n}\n";
        let report = lint(invalid);
        assert!(diagnostics_text("J", &report, &mut Docs::default()).starts_with("J:2:5: error: Not a valid section definition"));
        assert!(sarif(&[checked("J", invalid)]).contains("\"ruleId\":\"invalid-pipeline\",\"ruleIndex\":11,\"level\":\"error\""));
    }
}
