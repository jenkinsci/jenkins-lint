//! The cases in tests/: each is a file, or a directory with a Jenkinsfile
//! and the library it calls, and expected.txt says what is found in it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use annotate_snippets::Renderer;

use crate::check::{find, lint, lint_with};
use crate::diag::Severity;
use crate::library::Libraries;
use crate::output::{findings_full, Docs};
use crate::rules::fix::Mode;
use crate::rules::{Filter, Persona, RULES};

/// Set it to write what the rules find to expected.txt, to review as a diff.
const UPDATE: &str = "UPDATE_EXPECTED";

const HEADER: &str = "\
# What is found in each case: one line per finding, or none.
#
# tp true positive:  a problem, reported
# tn true negative:  no problem, not reported
# fp false positive: no problem, but reported (known bug)
# fn false negative: a problem, but not reported (known gap)
";

/// An expected.txt: the comment at its top, and its `[case]`s in order.
struct Expected {
    path: PathBuf,
    header: String,
    cases: Vec<(String, Vec<String>)>,
}

impl Expected {
    fn read(dir: &Path) -> Expected {
        let path = dir.join("expected.txt");
        let text = std::fs::read_to_string(&path).unwrap_or_else(|_| HEADER.to_string());
        let mut expected = Expected {
            path,
            header: String::new(),
            cases: Vec::new(),
        };
        for line in text.lines() {
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                assert!(expected.get(name).is_none(), "{}: [{name}] twice", expected.path.display());
                expected.cases.push((name.to_string(), Vec::new()));
            } else if let Some((_, lines)) = expected.cases.last_mut() {
                if !line.is_empty() {
                    lines.push(line.to_string());
                }
            } else {
                assert!(
                    line.is_empty() || line.starts_with('#'),
                    "{}: {line:?} before the first [case]",
                    expected.path.display()
                );
                expected.header += line;
                expected.header += "\n";
            }
        }
        expected
    }

    fn get(&self, name: &str) -> Option<&[String]> {
        self.cases.iter().find(|(n, _)| n == name).map(|(_, lines)| lines.as_slice())
    }

    /// Replace what a case expects, and keep its comments.
    fn set(&mut self, name: &str, got: &[String]) {
        let i = self.cases.iter().position(|(n, _)| n == name).unwrap_or_else(|| {
            let at = self.cases.iter().position(|(n, _)| n.as_str() > name).unwrap_or(self.cases.len());
            self.cases.insert(at, (name.to_string(), Vec::new()));
            at
        });
        let lines = &mut self.cases[i].1;
        lines.retain(|l| l.starts_with('#'));
        lines.extend(got.iter().cloned());
        if got.is_empty() {
            lines.push("none".to_string());
        }
    }

    fn write(&self) {
        let mut text = format!("{}\n", self.header.trim_end());
        for (name, lines) in &self.cases {
            text += &format!("\n[{name}]\n");
            lines.iter().for_each(|l| text += &format!("{l}\n"));
        }
        std::fs::write(&self.path, text).unwrap();
    }

    /// Every [case] has a file, and every file a [case].
    fn check_names(&self, files: &[(String, PathBuf)], failures: &mut Vec<String>) {
        let dir = self.path.parent().unwrap().display();
        for (name, _) in files.iter().filter(|(n, _)| self.get(n).is_none()) {
            failures.push(format!("{dir}/{name}: no [{name}] in expected.txt"));
        }
        for (name, _) in self.cases.iter().filter(|(n, _)| files.iter().all(|(f, _)| f != n)) {
            failures.push(format!("{dir}: [{name}] in expected.txt has no file"));
        }
    }
}

fn tests() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

fn entries(dir: &Path) -> Vec<PathBuf> {
    let read = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    let mut paths: Vec<PathBuf> = read.map(|e| e.unwrap().path()).collect();
    paths.sort();
    paths
}

/// The cases of a directory, each with the file to check.
fn files(dir: &Path) -> Vec<(String, PathBuf)> {
    entries(dir)
        .into_iter()
        .filter_map(|path| {
            let name = path.file_stem()?.to_str()?.to_string();
            let jenkinsfile = path.join("Jenkinsfile");
            if jenkinsfile.is_file() {
                return Some((name, jenkinsfile));
            }
            path.extension().is_some_and(|e| e == "groovy").then_some((name, path))
        })
        .collect()
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn strings<'a>(lines: &'a [String], prefix: &str) -> BTreeSet<&'a str> {
    lines.iter().filter_map(|l| l.strip_prefix(prefix)).collect()
}

/// What Jenkins's own validator said about each file in tests/jenkins/.
#[test]
fn agrees_with_jenkins_validator() {
    let dir = tests().join("jenkins");
    let expected = Expected::read(&dir);
    let files = files(&dir);
    let mut failures = Vec::new();
    expected.check_names(&files, &mut failures);
    for (name, path) in &files {
        let Some(want) = expected.get(name) else { continue };
        let known =
            |l: &String| ["valid", "error"].contains(&l.as_str()) || ["# ", "error: ", "warning: "].iter().any(|p| l.starts_with(p));
        failures.extend(
            want.iter()
                .filter(|l| !known(l))
                .map(|l| format!("{name}: {l:?} is not an expectation")),
        );
        let valid = want.iter().any(|l| l == "valid");
        let any_error = want.iter().any(|l| l == "error");
        let want_errors = strings(want, "error: ");
        if [valid, any_error, !want_errors.is_empty()].iter().filter(|b| **b).count() != 1 {
            failures.push(format!("{name}: needs one of `valid`, `error` and `error: MESSAGE`"));
        }
        let report = lint(&read(path));
        let (errors, warnings): (Vec<_>, Vec<_>) = report.diagnostics.iter().partition(|d| d.severity == Severity::Error);
        let errors: BTreeSet<&str> = errors.iter().map(|d| d.message.as_str()).collect();
        let warnings: BTreeSet<&str> = warnings.iter().map(|d| d.message.as_str()).collect();
        let errors_ok = if any_error { !errors.is_empty() } else { errors == want_errors };
        // Jenkins answers "did not contain the 'pipeline' step" for
        // files with no pipeline block; those must not count as checked.
        let no_pipeline = want.iter().any(|l| l.contains("did not contain the 'pipeline' step"));
        let declarative_ok = !errors.is_empty() || report.declarative != no_pipeline;
        if !errors_ok || !declarative_ok || warnings != strings(want, "warning: ") {
            failures.push(format!(
                "{name}:\n  expected {want:?}\n  got errors {errors:?}, warnings {warnings:?}, declarative {}",
                report.declarative
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// What `--steps` says about each file in tests/steps/, with the
/// jenkins-steps.json that a real Jenkins exported.
#[test]
fn agrees_with_jenkins_steps() {
    let dir = tests().join("steps");
    let catalog = crate::steps::Catalog::load(&[dir.join("jenkins-steps.json")]).unwrap();
    let expected = Expected::read(&dir);
    let files = files(&dir);
    let mut failures = Vec::new();
    expected.check_names(&files, &mut failures);
    for (name, path) in &files {
        let Some(want) = expected.get(name) else { continue };
        let want: Vec<&String> = want.iter().filter(|l| !l.starts_with('#')).collect();
        let mut got: Vec<String> = lint_with(&read(path), Some(&catalog), false)
            .diagnostics
            .iter()
            .map(|d| format!("{}: {}", d.severity, d.message))
            .collect();
        if got.is_empty() {
            got.push("valid".to_string());
        }
        if want != got.iter().collect::<Vec<_>>() {
            failures.push(format!("{name}:\n  expected {want:?}\n  got {got:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Check the cases of one rule. The kind of a case is the start of its name:
/// `tp` has findings and `tn` has none; `fn` misses the findings of its
/// `# should:` lines, and `fp` has findings that it should not have.
fn check_kinds(dir: &Path, found: impl Fn(&Path, &str) -> Vec<String>, failures: &mut Vec<String>) {
    let mut expected = Expected::read(dir);
    let files = files(dir);
    let update = std::env::var_os(UPDATE).is_some();
    for (name, path) in &files {
        let src = read(path);
        let got = found(path, &src);
        if update {
            expected.set(name, &got);
        }
        let Some(lines) = expected.get(name) else { continue };
        let at = format!("{}/{name}", dir.display());
        let want: Vec<&String> = lines.iter().filter(|l| !l.starts_with('#') && *l != "none").collect();
        if want != got.iter().collect::<Vec<_>>() {
            failures.push(format!("{at}:\n  expected {want:?}\n  got {got:?}"));
        }
        if let Some(e) = got.iter().find(|g| g.starts_with("error: ")) {
            failures.push(format!("{at}: {e}"));
        }
        let should = strings(lines, "# should: ");
        match &name[..2] {
            "tp" if got.is_empty() => failures.push(format!("{at}: a tp case needs a finding")),
            "tn" if !got.is_empty() => failures.push(format!("{at}: a tn case has no findings, got {got:?}")),
            "fp" if got.is_empty() => failures.push(format!("{at}: nothing is reported any more, make it a tn case")),
            "fn" if should.is_empty() => failures.push(format!("{at}: a fn case needs `# should: FINDING` in expected.txt")),
            "fn" => {
                let now: Vec<_> = should.iter().filter(|s| got.iter().any(|g| g == **s)).collect();
                if !now.is_empty() {
                    failures.push(format!("{at}: found now, make it a tp case: {now:?}"));
                }
            }
            "tp" | "tn" | "fp" => {}
            _ => failures.push(format!("{at}: a case is a tp, tn, fp or fn")),
        }
        // An ignore comment must hide something, or the case shows nothing.
        const IGNORE: &str = "jenkins-lint: ignore";
        if got.is_empty() && src.contains(IGNORE) && found(path, &src.replace(IGNORE, "jenkins-lint: ")).is_empty() {
            failures.push(format!("{at}: nothing is found without its ignore comment either"));
        }
    }
    if update {
        expected.cases.retain(|(n, _)| files.iter().any(|(f, _)| f == n));
        expected.write();
    }
    expected.check_names(&files, failures);
}

/// What the auditor persona sees in the cases of tests/rules/<rule>/, as
/// `line:column severity confidence persona label`.
#[test]
fn rule_cases() {
    let filter = Filter {
        persona: Persona::Auditor,
        ..Filter::default()
    };
    let mut failures = Vec::new();
    let dirs = entries(&tests().join("rules"));
    let names: BTreeSet<&str> = dirs.iter().filter_map(|d| d.file_name()?.to_str()).collect();
    assert_eq!(names, RULES.iter().map(|r| r.id).collect(), "every rule needs tests/rules/<rule>/");
    for dir in &dirs {
        let found = |path: &Path, src: &str| {
            let library = Libraries::default().of(path);
            match find(src, library.as_deref(), &filter) {
                Ok(findings) => findings
                    .iter()
                    .filter(|f| dir.ends_with(f.rule))
                    .map(|f| {
                        let label = f.message.split(' ').next().unwrap_or("");
                        let at = f.span.start;
                        format!("{}:{} {} {} {} {label}", at.line, at.col, f.severity, f.confidence, f.persona)
                    })
                    .collect(),
                Err(d) => vec![format!("error: {}:{} {}", d.pos.line, d.pos.col, d.message)],
            }
        };
        check_kinds(dir, found, &mut failures);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// What `--output-format full` prints for tests/rules/<rule>/messages/x.groovy
/// is x.txt: the words, the marked code and the hints. The rules on plugins
/// have none, as their data changes every week.
#[test]
fn rule_messages() {
    let filter = Filter {
        persona: Persona::Auditor,
        ..Filter::default()
    };
    let mut failures = Vec::new();
    for rule in RULES.iter().map(|r| r.id).filter(|id| !id.ends_with("-plugin")) {
        let files = files(&tests().join("rules").join(rule).join("messages"));
        assert!(!files.is_empty(), "{rule} needs a file in tests/rules/{rule}/messages/");
        for (name, path) in &files {
            let src = read(path);
            let mut findings = find(&src, None, &filter).unwrap_or_else(|d| panic!("{}: {d:?}", path.display()));
            findings.retain(|f| f.rule == rule);
            let shown = format!("{name}.groovy");
            let got = findings_full(&shown, &src, &findings, Mode::All, &Renderer::plain(), &mut Docs::default());
            let got = format!("{}\n", got.trim_end());
            let txt = path.with_extension("txt");
            if std::env::var_os(UPDATE).is_some() {
                std::fs::write(&txt, &got).unwrap();
            }
            // Git on Windows may check it out with CRLF.
            if got != read(&txt).replace("\r\n", "\n") {
                failures.push(format!("{}:\n{got}", txt.display()));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The warnings with an id, in tests/warnings/<id>/, as `line:column message`.
#[test]
fn warning_cases() {
    let mut failures = Vec::new();
    let dirs = entries(&tests().join("warnings"));
    let names: BTreeSet<&str> = dirs.iter().filter_map(|d| d.file_name()?.to_str()).collect();
    let ids = [
        crate::noncps::STEP_IN_NONCPS,
        crate::scripted::DECLARATIVE_IN_SCRIPTED,
        crate::placeholders::SINGLE_QUOTED_PLACEHOLDER,
        crate::quoted_variables::SINGLE_QUOTED_VARIABLE,
        crate::validate::UNKNOWN_AGENT_TYPE,
        crate::validate::MISSPELLED_NAME,
    ];
    assert_eq!(names, ids.into_iter().collect(), "every warning needs tests/warnings/<id>/");
    for dir in &dirs {
        let found = |_: &Path, src: &str| {
            let mut got = Vec::new();
            for d in &lint(src).diagnostics {
                if d.severity == Severity::Error {
                    got.push(format!("error: {}:{} {}", d.pos.line, d.pos.col, d.message));
                } else if d.code.is_some_and(|c| dir.ends_with(c)) {
                    got.push(format!("{}:{} {}", d.pos.line, d.pos.col, d.message));
                }
            }
            got
        };
        check_kinds(dir, found, &mut failures);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
