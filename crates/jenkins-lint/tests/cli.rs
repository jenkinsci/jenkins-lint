//! The jenkins-lint command, run as users run it.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex};

const VALID: &str = "pipeline {\n  agent any\n  stages { stage('a') { steps { echo 'a' } } }\n}\n";
const INVALID: &str = "pipeline {\n  agent\n  stages { stage('a') { steps { echo 'a' } } }\n}\n";
const SCRIPTED: &str = "node {\n    sh 'make'\n}\n";
const HELPER: &str = "def greet(name) {\n    echo name\n}\n";
const LEAK: &str = "withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {\n    sh \"deploy --token ${TOKEN}\"\n}\n";
const INJECTION: &str = "pipeline {\n  agent any\n  stages { stage('a') { steps {\n    sh \"echo ${env.CHANGE_TITLE}\"\n  } } }\n}\n";
const NOTE: &str = "note: checking offline: step parameters are checked against the latest version of each plugin, \
     and step names and other plugin-dependent checks are skipped. Pass --plugins, --steps or --remote to check them \
     against your plugins.";

struct Run {
    code: i32,
    out: String,
    err: String,
}

fn command(dir: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_jenkins-lint"));
    c.current_dir(dir);
    for name in ["JENKINS_URL", "JENKINS_USER", "JENKINS_TOKEN", "NO_COLOR", "FORCE_COLOR"] {
        c.env_remove(name);
    }
    c
}

fn done(o: Output) -> Run {
    Run {
        code: o.status.code().unwrap_or(-1),
        out: String::from_utf8_lossy(&o.stdout).into_owned(),
        err: String::from_utf8_lossy(&o.stderr).into_owned(),
    }
}

fn run(dir: &Path, args: &[&str]) -> Run {
    done(command(dir).args(args).output().unwrap())
}

/// Run with `input` on standard input.
fn pipe(dir: &Path, args: &[&str], input: &[u8]) -> Run {
    let mut c = command(dir);
    c.args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().unwrap();
    // A usage error exits without reading it.
    let _ = child.stdin.take().unwrap().write_all(input);
    done(child.wait_with_output().unwrap())
}

fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, text).unwrap();
    path
}

/// A stand-in for Jenkins's validate endpoint: answers like Jenkins does,
/// and records the requests.
/// The Authorization header and the file of each request.
type Requests = Arc<Mutex<Vec<(Option<String>, String)>>>;

struct FakeJenkins {
    url: String,
    requests: Requests,
}

fn fake_jenkins(status: u16) -> FakeJenkins {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let requests = Arc::new(Mutex::new(Vec::new()));
    let seen = requests.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let seen = seen.clone();
            std::thread::spawn(move || {
                let mut reader = BufReader::new(stream);
                loop {
                    let mut auth = None;
                    let mut length = 0;
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 {
                        return;
                    }
                    loop {
                        let mut header = String::new();
                        reader.read_line(&mut header).unwrap();
                        let header = header.trim_end();
                        if header.is_empty() {
                            break;
                        }
                        let (name, value) = header.split_once(':').unwrap();
                        match name.to_ascii_lowercase().as_str() {
                            "content-length" => length = value.trim().parse().unwrap(),
                            "authorization" => auth = Some(value.trim().to_string()),
                            _ => {}
                        }
                    }
                    let mut body = vec![0; length];
                    reader.read_exact(&mut body).unwrap();
                    let form = String::from_utf8(body).unwrap();
                    let source = decode(form.strip_prefix("jenkinsfile=").unwrap_or(""));
                    seen.lock().unwrap().push((auth, source.clone()));
                    let text = if source.trim_start().starts_with("pipeline") {
                        "Jenkinsfile successfully validated.".to_string()
                    } else {
                        format!("Jenkinsfile content '{source}' did not contain the 'pipeline' step")
                    };
                    let reason = if status == 200 { "OK" } else { "Unauthorized" };
                    let response = format!(
                        "HTTP/1.1 {status} {reason}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{text}",
                        text.len()
                    );
                    reader.get_mut().write_all(response.as_bytes()).unwrap();
                }
            });
        }
    });
    FakeJenkins { url, requests }
}

fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' => {
                out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
                i += 2;
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8(out).unwrap()
}

#[test]
fn a_valid_file_passes_with_one_line() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Jenkinsfile", VALID);
    let r = run(dir.path(), &["Jenkinsfile"]);
    assert_eq!((r.code, r.out.as_str(), r.err.as_str()), (0, "No problems found in 1 file.\n", ""));
}

#[test]
fn errors_and_findings_in_one_run() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Jenkinsfile", &INJECTION.replace("agent any", "agent"));
    for command in [&[][..], &["check"]] {
        let r = run(dir.path(), &[command, &["Jenkinsfile"]].concat());
        assert_eq!(r.code, 1);
        assert!(r.err.starts_with("error: Not a valid section definition: \"agent\"."), "{}", r.err);
        assert!(r.err.contains("\n --> Jenkinsfile:2:3\n"), "{}", r.err);
        assert!(
            r.out.starts_with("high[script-injection]: CHANGE_TITLE is the pull request title"),
            "{}",
            r.out
        );
        assert!(r.out.contains("\n --> Jenkinsfile:4:14\n"), "{}", r.out);
        assert!(
            r.out
                .contains("4 |     sh \"echo ${env.CHANGE_TITLE}\"\n  |              ^^^^^^^^^^^^^^^^^^^\n"),
            "{}",
            r.out
        );
        assert!(r
            .out
            .contains("\n  = docs: https://jenkinsci.github.io/jenkins-lint/rules/script-injection/\n"));
        assert!(r
            .out
            .ends_with("1 finding (1 high)\nNo fixes available (1 hidden fix can be enabled with the `--unsafe-fixes` option).\n"));
        let r = run(dir.path(), &[command, &["--output-format", "concise", "Jenkinsfile"]].concat());
        assert_eq!(r.code, 1);
        assert!(
            r.err.starts_with("Jenkinsfile:2:3: error: Not a valid section definition"),
            "{}",
            r.err
        );
        assert!(
            r.out.starts_with("Jenkinsfile:4:14: high: script-injection: CHANGE_TITLE"),
            "{}",
            r.out
        );
        assert!(r
            .out
            .contains("\n  docs: https://jenkinsci.github.io/jenkins-lint/rules/script-injection/\n"));
        assert!(r
            .out
            .ends_with("1 finding (1 high)\nNo fixes available (1 hidden fix can be enabled with the `--unsafe-fixes` option).\n"));
    }
}

#[test]
fn docs_show_once_per_rule() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a/Jenkinsfile", INJECTION);
    write(dir.path(), "b/Jenkinsfile", INJECTION);
    let noncps = "@NonCPS\ndef f() {\n  sh 'make'\n  sh 'test'\n}\n";
    write(dir.path(), "c/Jenkinsfile", noncps);
    for format in ["full", "concise"] {
        let r = run(dir.path(), &["--output-format", format, "."]);
        assert_eq!(
            r.out.matches("docs: https://jenkinsci.github.io/jenkins-lint/").count(),
            1,
            "{}",
            r.out
        );
        assert!(r.out.contains("2 findings (2 high)"), "{}", r.out);
        assert_eq!(r.err.matches("step-in-noncps").count(), 3, "{}", r.err);
        let link = "docs: https://jenkinsci.github.io/jenkins-lint/errors/#step-in-noncps\n";
        assert_eq!(r.err.matches(link).count(), 1, "{}", r.err);
    }
}

#[test]
fn full_output_shows_where_a_value_was_read() {
    let dir = tempfile::tempdir().unwrap();
    let text = "pipeline {\n  agent any\n  stages { stage('a') { steps { script {\n    def t = \"${env.CHANGE_TITLE}\"\n    echo 'next'\n    sh \"echo ${t}\"\n  } } } }\n}\n";
    write(dir.path(), "Jenkinsfile", text);
    let r = run(dir.path(), &["Jenkinsfile"]);
    assert_eq!(r.code, 1);
    assert!(
        r.out
            .contains("4 |     def t = \"${env.CHANGE_TITLE}\"\n  |              ------------------- CHANGE_TITLE is read here, into t\n"),
        "{}",
        r.out
    );
    assert!(r.out.contains("6 |     sh \"echo ${t}\"\n  |              ^^^^\n"), "{}", r.out);
    assert!(!r.out.contains('\x1b'), "no color when piped: {}", r.out);
    // The JSON and SARIF reports carry the same place.
    let r = run(dir.path(), &["--output-format", "json", "Jenkinsfile"]);
    assert!(
        r.out
            .contains(r#""related":[{"line":4,"column":14,"end_line":4,"end_column":33,"message":"CHANGE_TITLE is read here, into t"}]"#),
        "{}",
        r.out
    );
    let r = run(dir.path(), &["--output-format", "sarif", "Jenkinsfile"]);
    assert!(r.out.contains("relatedLocations"), "{}", r.out);
    // Color on request, and never with NO_COLOR alone off a terminal.
    let r = done(command(dir.path()).env("FORCE_COLOR", "1").arg("Jenkinsfile").output().unwrap());
    assert!(r.out.contains('\x1b'), "{}", r.out);
}

#[test]
fn passing_files_are_named_only_with_verbose() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Jenkinsfile", VALID);
    write(dir.path(), "Jenkinsfile.fail", INVALID);
    write(dir.path(), "scripted.groovy", SCRIPTED);
    let r = run(
        dir.path(),
        &["--output-format", "concise", "Jenkinsfile", "Jenkinsfile.fail", "scripted.groovy"],
    );
    assert_eq!(r.code, 1);
    assert_eq!(r.out, "1 error.\n");
    assert!(r.err.starts_with("Jenkinsfile.fail:2:3: error: "));
}

#[test]
fn directory_scan_checks_jenkinsfile_suffixes() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["web-Jenkinsfile", "deploy_Jenkinsfile", "devJenkinsfile"] {
        write(dir.path(), name, INVALID);
    }
    write(dir.path(), "notes-Jenkinsfile", HELPER);
    write(dir.path(), "web-Jenkinsfile.bak", INVALID);
    let r = run(dir.path(), &["--output-format", "concise", "."]);
    assert_eq!(r.code, 1, "{}{}", r.out, r.err);
    assert_eq!(r.out, "3 errors.\n");
    for name in ["web-Jenkinsfile", "deploy_Jenkinsfile", "devJenkinsfile"] {
        assert!(r.err.contains(&format!("{name}:2:3: error:")), "{}", r.err);
    }
    assert!(!r.err.contains("notes-Jenkinsfile"), "{}", r.err);
    assert!(!r.err.contains(".bak"), "{}", r.err);
}

#[test]
fn verbose() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Jenkinsfile", VALID);
    write(dir.path(), "vars/step.groovy", HELPER);
    write(dir.path(), "empty/README.md", "");
    let r = run(dir.path(), &["-v", "--skip", "vars/*", ".", "empty"]);
    assert_eq!(r.code, 0);
    assert_eq!(
        r.out,
        format!(
            "note: no files to check found in empty\n{NOTE}\n✓ Jenkinsfile: Valid\n⊘ {}: Skipped (matches skip pattern)\nNo problems found in 1 file.\n",
            Path::new("vars").join("step.groovy").display()
        )
    );
}

#[test]
fn shared_library_files_are_checked() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Jenkinsfile", VALID);
    write(dir.path(), "vars/deploy.groovy", LEAK);
    write(dir.path(), "vars/broken.groovy", "def x = {\n");
    write(dir.path(), "vars/fine.groovy", HELPER);
    let r = run(dir.path(), &["--output-format", "concise", "."]);
    assert_eq!(r.code, 1);
    let broken = Path::new("vars").join("broken.groovy");
    let deploy = Path::new("vars").join("deploy.groovy");
    assert!(r.err.starts_with(&format!("{}:", broken.display())), "{}", r.err);
    assert!(
        r.out
            .contains(&format!("{}:2:24: high: secret-interpolation: TOKEN", deploy.display())),
        "{}",
        r.out
    );
    // Passing files are not named without -v.
    assert!(!r.out.contains("Valid"), "{}", r.out);
}

#[test]
fn trusted_libraries_are_not_sandboxed() {
    let dir = tempfile::tempdir().unwrap();
    let code = "node {\n    echo Jenkins.instance.rootUrl\n}\n";
    write(dir.path(), "Jenkinsfile", code);
    write(dir.path(), "vars/rootUrl.groovy", code);
    let r = run(dir.path(), &["--persona", "pedantic", "--output-format", "concise", "."]);
    assert!(r.out.contains("Jenkinsfile:2:10: medium: sandbox-rejected: "), "{}", r.out);
    assert!(!r.out.contains("rootUrl.groovy"), "{}", r.out);
}

#[test]
fn a_src_directory_above_the_repository_is_not_a_library() {
    // As in ~/src/app, or Docker's /src.
    let outer = tempfile::tempdir().unwrap();
    let repo = outer.path().join("src/app");
    std::fs::create_dir_all(repo.join(".git")).unwrap();
    let file = write(&repo, "Jenkinsfile", "node {\n    echo Jenkins.instance.rootUrl\n}\n");
    let r = run(
        outer.path(),
        &["--persona", "pedantic", "--output-format", "concise", file.to_str().unwrap()],
    );
    assert!(r.out.contains("sandbox-rejected"), "{}", r.out);
    write(&repo, "scripts/broken.groovy", "def x = {\n");
    let r = run(&repo, &["."]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}

#[test]
fn declarative_directives_in_scripted_code() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Jenkinsfile", "node {\n    environment {\n        A = '1'\n    }\n}\n");
    let r = run(dir.path(), &["--output-format", "concise", "Jenkinsfile"]);
    // A warning: the file still passes.
    assert_eq!(r.code, 0, "{}", r.out);
    // Warnings go to stderr, as unknown-step does.
    assert!(
        r.err.contains("Jenkinsfile:2:5: warning: declarative-in-scripted: environment is"),
        "{}",
        r.err
    );
    let r = run(dir.path(), &["--ignore", "declarative-in-scripted", "Jenkinsfile"]);
    assert!(!r.err.contains("declarative-in-scripted"), "{}", r.err);
}

#[test]
fn steps_in_noncps_methods() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "Jenkinsfile",
        "@NonCPS\ndef tag() {\n    sh 'git describe'\n}\nnode {\n    tag()\n}\n",
    );
    let r = run(dir.path(), &["--output-format", "concise", "Jenkinsfile"]);
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.err.contains("Jenkinsfile:3:5: warning: step-in-noncps: sh is"), "{}", r.err);
    let r = run(dir.path(), &["--ignore", "step-in-noncps", "Jenkinsfile"]);
    assert!(!r.err.contains("step-in-noncps"), "{}", r.err);
}

#[test]
fn variables_in_shell_single_quotes() {
    let dir = tempfile::tempdir().unwrap();
    let file = "node {\n    withEnv(['TARGET=prod']) {\n        sh \"./deploy.sh TARGET='\\$TARGET'\"\n    }\n}\n";
    write(dir.path(), "Jenkinsfile", file);
    let r = run(dir.path(), &["--output-format", "concise", "Jenkinsfile"]);
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(
        r.err
            .contains("Jenkinsfile:3:34: warning: single-quoted-variable: The shell does not expand $TARGET in single quotes"),
        "{}",
        r.err
    );
    let r = run(dir.path(), &["--fail-on-warning", "Jenkinsfile"]);
    assert_eq!(r.code, 1, "{}", r.err);
    let r = run(dir.path(), &["--ignore", "single-quoted-variable", "Jenkinsfile"]);
    assert!(!r.err.contains("single-quoted-variable"), "{}", r.err);
}

#[test]
fn placeholders_in_single_quotes() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Jenkinsfile", "node {\n    sh 'make ${params.TARGET}'\n}\n");
    let r = run(dir.path(), &["--output-format", "concise", "Jenkinsfile"]);
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(
        r.err
            .contains("Jenkinsfile:2:8: warning: single-quoted-placeholder: Groovy does not fill in ${params.TARGET}"),
        "{}",
        r.err
    );
    let r = run(dir.path(), &["--ignore", "single-quoted-placeholder", "Jenkinsfile"]);
    assert!(!r.err.contains("single-quoted-placeholder"), "{}", r.err);
}

#[test]
fn include_and_skip() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Jenkinsfile", VALID);
    write(dir.path(), "src/Utils.groovy", "def x = {\n");
    write(dir.path(), "ci/Jenkinsfile.prod", INVALID);
    let r = run(dir.path(), &["--include", "Jenkinsfile*", "--skip", "ci/*", "."]);
    assert_eq!((r.code, r.out.as_str(), r.err.as_str()), (0, "No problems found in 1 file.\n", ""));
}

#[test]
fn nothing_to_check() {
    let dir = tempfile::tempdir().unwrap();
    let warning = "warning: no files to check found in .\n";
    for args in [&["."][..], &["-v", "."], &["--diff", "."], &["--write-baseline", "."]] {
        let r = run(dir.path(), args);
        assert_eq!((r.code, r.out.as_str(), r.err.as_str()), (0, "", warning), "{args:?}");
    }
    let r = run(dir.path(), &["--output-format", "sarif", "."]);
    assert_eq!((r.code, r.err.as_str()), (0, warning));
    assert!(r.out.starts_with("{\"$schema\""));
    // Said for each directory, but only when nothing at all was found.
    write(dir.path(), "a/README.md", "");
    write(dir.path(), "b/README.md", "");
    let r = run(dir.path(), &["a", "b"]);
    assert_eq!((r.code, r.err.as_str()), (0, "warning: no files to check found in a, b\n"));
    write(dir.path(), "Jenkinsfile", VALID);
    let r = run(dir.path(), &["a", "Jenkinsfile"]);
    assert_eq!((r.code, r.err.as_str()), (0, ""));
}

#[test]
fn unreadable_file() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("Jenkinsfile"), b"pipeline { agent \xff }").unwrap();
    let r = run(dir.path(), &["Jenkinsfile", "missing"]);
    assert_eq!(r.code, 1);
    assert!(
        r.err
            .contains("Error reading file Jenkinsfile: not UTF-8; Jenkins reads Jenkinsfiles as UTF-8"),
        "{}",
        r.err
    );
    assert!(r.err.contains("Error reading file missing: "), "{}", r.err);
}

#[test]
fn security_options() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "Jenkinsfile",
        "withCredentials([usernamePassword(credentialsId: 'c', usernameVariable: 'USER', passwordVariable: 'PASS')]) {\n    sh \"curl -u ${USER}:${PASS} https://example.com\"\n}\n",
    );
    let r = run(dir.path(), &["--persona", "pedantic", "Jenkinsfile"]);
    assert_eq!(r.code, 1);
    assert!(r.out.contains("2 findings (1 high, 1 low)"), "{}", r.out);
    let r = run(dir.path(), &["--persona", "pedantic", "--min-severity", "high", "Jenkinsfile"]);
    assert!(r.out.contains("1 finding (1 high)"), "{}", r.out);
    let r = run(dir.path(), &["--ignore", "secret-interpolation", "Jenkinsfile"]);
    assert_eq!((r.code, r.out.as_str()), (0, "No problems found in 1 file.\n"));
}

#[test]
fn fix_options() {
    let dir = tempfile::tempdir().unwrap();
    let f = write(dir.path(), "Jenkinsfile", LEAK);
    // --fix makes only safe fixes, and this one is unsafe.
    let r = run(dir.path(), &["--fix", "Jenkinsfile"]);
    assert_eq!(r.code, 1);
    assert!(r.out.ends_with(
        "Found 1 finding (0 fixed, 1 remaining).\nNo fixes available (1 hidden fix can be enabled with the `--unsafe-fixes` option).\n"
    ));
    assert_eq!(std::fs::read_to_string(&f).unwrap(), LEAK);
    // --unsafe-fixes alone fixes nothing, but marks the fix as available.
    let r = run(dir.path(), &["--unsafe-fixes", "Jenkinsfile"]);
    assert_eq!(r.code, 1);
    assert!(r.out.contains("\n  = help: [*] fixable with the `--fix` option\n"), "{}", r.out);
    assert!(r.out.ends_with("[*] 1 fixable with the `--fix` option.\n"), "{}", r.out);
    let r = run(dir.path(), &["--output-format", "concise", "--unsafe-fixes", "Jenkinsfile"]);
    assert_eq!(r.code, 1);
    assert!(r.out.contains(": [*] TOKEN is a secret"), "{}", r.out);
    assert!(r.out.ends_with("[*] 1 fixable with the `--fix` option.\n"), "{}", r.out);
    assert_eq!(std::fs::read_to_string(&f).unwrap(), LEAK);
    let r = run(dir.path(), &["--diff", "--unsafe-fixes", "Jenkinsfile"]);
    assert_eq!(r.code, 1);
    assert!(
        r.out
            .contains("-    sh \"deploy --token ${TOKEN}\"\n+    sh 'deploy --token \"$TOKEN\"'\n"),
        "{}",
        r.out
    );
    assert_eq!(std::fs::read_to_string(&f).unwrap(), LEAK);
    let r = run(dir.path(), &["--diff", "Jenkinsfile"]);
    assert_eq!((r.code, r.out.as_str()), (0, ""));
    // --no-fix and --no-unsafe-fixes undo the flag before them.
    let r = run(dir.path(), &["--fix", "--unsafe-fixes", "--no-fix", "Jenkinsfile"]);
    assert_eq!(r.code, 1);
    assert_eq!(std::fs::read_to_string(&f).unwrap(), LEAK);
    let r = run(dir.path(), &["--fix", "--unsafe-fixes", "--no-unsafe-fixes", "Jenkinsfile"]);
    assert_eq!(r.code, 1);
    assert_eq!(std::fs::read_to_string(&f).unwrap(), LEAK);
    // Fixed: only the summary, and each fix with --show-fixes.
    let r = run(dir.path(), &["--fix", "--unsafe-fixes", "Jenkinsfile"]);
    assert_eq!((r.code, r.out.as_str()), (0, "Found 1 finding (1 fixed, 0 remaining).\n"));
    assert!(std::fs::read_to_string(&f).unwrap().contains("sh 'deploy --token \"$TOKEN\"'"));
    std::fs::write(&f, LEAK).unwrap();
    let r = run(dir.path(), &["--fix", "--unsafe-fixes", "--show-fixes", "Jenkinsfile"]);
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.out.starts_with("Jenkinsfile:2:24: fixed: secret-interpolation: TOKEN"));
    assert!(r.out.ends_with("Found 1 finding (1 fixed, 0 remaining).\n"));
}

#[test]
fn a_fixed_file_is_not_called_valid() {
    let dir = tempfile::tempdir().unwrap();
    let text = INJECTION.replace(
        "sh \"echo ${env.CHANGE_TITLE}\"",
        "withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) { sh \"deploy ${TOKEN}\" }",
    );
    let f = write(dir.path(), "Jenkinsfile", &text);
    write(dir.path(), "Other.jenkinsfile", VALID);
    let args = [
        "--fix",
        "--unsafe-fixes",
        "--output-format",
        "concise",
        "Jenkinsfile",
        "Other.jenkinsfile",
    ];
    let r = run(dir.path(), &args);
    assert_eq!((r.code, r.out.as_str()), (0, "Found 1 finding (1 fixed, 0 remaining).\n"));
    assert_ne!(std::fs::read_to_string(&f).unwrap(), text);
    // Nothing left to fix.
    let r = run(dir.path(), &args);
    assert!(r.out.starts_with("No problems found in "), "{}", r.out);
}

#[test]
fn github_annotations() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Jenkinsfile", &INJECTION.replace("agent any", "agent"));
    let r = run(dir.path(), &["--output-format", "github", "Jenkinsfile"]);
    assert_eq!(r.code, 1);
    let lines: Vec<&str> = r.out.lines().collect();
    assert!(
        lines[0].starts_with("::error file=Jenkinsfile,line=2,col=3,title=jenkins-lint::Not a valid section"),
        "{}",
        r.out
    );
    assert!(lines[1].starts_with("::error file=Jenkinsfile,line=4,col=14,"), "{}", r.out);
    assert!(
        lines[1].contains("title=jenkins-lint (script-injection)::CHANGE_TITLE"),
        "{}",
        r.out
    );
    assert_eq!(lines.len(), 2);
    write(dir.path(), "Jenkinsfile", VALID);
    let r = run(dir.path(), &["--output-format", "github", "Jenkinsfile"]);
    assert_eq!((r.code, r.out.as_str()), (0, ""));
}

#[test]
fn usage_errors() {
    let dir = tempfile::tempdir().unwrap();
    for (args, message) in [
        (&[][..], "the following required arguments were not provided"),
        (&["--bogus", "J"], "unexpected argument '--bogus' found"),
        (
            &["--username", "u", "J"],
            "the following required arguments were not provided:\n  --remote",
        ),
        (
            &["--token", "t", "J"],
            "the following required arguments were not provided:\n  --remote",
        ),
        (&["--remote", "J"], "--remote needs a URL: pass --remote=URL or set JENKINS_URL"),
        (
            &["--output-format", "sarif", "--remote", "http://j", "J"],
            "--output-format json, sarif or github cannot be used with --remote",
        ),
        (&["--diff", "--remote", "http://j", "J"], "'--diff' cannot be used with '--remote"),
        (
            &["--diff", "--output-format", "json", "J"],
            "--diff cannot be used with --output-format json, sarif or github",
        ),
        (
            &["--diff", "--fail-on-warning", "J"],
            "'--diff' cannot be used with '--fail-on-warning'",
        ),
        (&["--fix=all", "J"], "unexpected value 'all' for '--fix' found"),
        (
            &["--persona", "everyone", "J"],
            "invalid value 'everyone' for '--persona <PERSONA>'",
        ),
        (
            &["--ignore", "no-such-rule", "J"],
            "invalid value 'no-such-rule' for '--ignore <RULE>': unknown rule",
        ),
        (&["-j", "0", "J"], "invalid value '0' for '--jobs <N>'"),
        (&["--jobs", "x", "J"], "invalid value 'x' for '--jobs <N>'"),
        (&["--local", "J"], "unexpected argument '--local' found"),
        (&["--offline", "J"], "unexpected argument '--offline' found"),
        (&["--audit", "J"], "unexpected argument '--audit' found"),
        (&["--jenkins-url", "http://j", "J"], "unexpected argument '--jenkins-url' found"),
    ] {
        let r = run(dir.path(), args);
        assert_eq!(r.code, 2, "{args:?}");
        assert!(r.err.contains(message), "{args:?}: {}", r.err);
    }
}

#[test]
fn help_and_version() {
    let dir = tempfile::tempdir().unwrap();
    let r = run(dir.path(), &["--version"]);
    assert_eq!((r.code, r.out.trim()), (0, concat!("jenkins-lint ", env!("CARGO_PKG_VERSION"))));
    let r = run(dir.path(), &["--help"]);
    assert_eq!(r.code, 0);
    assert!(r.out.contains("Usage: jenkins-lint [check] [OPTIONS] <PATH>..."), "{}", r.out);
}

#[test]
fn files_after_double_dash() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "--fix", VALID);
    let r = run(dir.path(), &["--", "--fix"]);
    assert_eq!(r.code, 0, "{}", r.err);
}

#[test]
fn the_environment_alone_stays_offline() {
    let jenkins = fake_jenkins(200);
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Jenkinsfile", VALID);
    let r = done(
        command(dir.path())
            .env("JENKINS_URL", &jenkins.url)
            .env("JENKINS_USER", "u")
            .env("JENKINS_TOKEN", "t")
            .arg("Jenkinsfile")
            .output()
            .unwrap(),
    );
    assert_eq!(r.code, 0);
    assert!(jenkins.requests.lock().unwrap().is_empty());
}

#[test]
fn remote_sends_what_passes_offline() {
    let jenkins = fake_jenkins(200);
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Jenkinsfile", VALID);
    write(dir.path(), "Jenkinsfile.fail", INVALID);
    write(dir.path(), "scripted.groovy", SCRIPTED);
    let r = run(
        dir.path(),
        &[
            "--remote",
            &jenkins.url,
            "--output-format",
            "concise",
            "-v",
            "Jenkinsfile",
            "Jenkinsfile.fail",
            "scripted.groovy",
        ],
    );
    assert_eq!(r.code, 1);
    assert!(r.err.starts_with("Jenkinsfile.fail:2:3: error: "), "{}", r.err);
    assert_eq!(
        r.out,
        "✓ scripted.groovy: Valid (Scripted)\n1 error.\nValidating Jenkinsfile...\n✓ Jenkinsfile: Valid\n  Jenkinsfile successfully validated.\n"
    );
    let requests = jenkins.requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0], (None, VALID.to_string()));
}

#[test]
fn bare_remote_and_credentials_from_the_environment() {
    let jenkins = fake_jenkins(200);
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Jenkinsfile", VALID);
    let r = done(
        command(dir.path())
            .env("JENKINS_URL", &jenkins.url)
            .env("JENKINS_USER", "user")
            .env("JENKINS_TOKEN", "token")
            .args(["--remote", "Jenkinsfile"])
            .output()
            .unwrap(),
    );
    assert_eq!(r.code, 0, "{}", r.err);
    let requests = jenkins.requests.lock().unwrap();
    assert_eq!(requests[0].0.as_deref(), Some("Basic dXNlcjp0b2tlbg=="));
}

#[test]
fn a_username_without_a_token_is_called_out() {
    let jenkins = fake_jenkins(200);
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Jenkinsfile", VALID);
    let r = run(dir.path(), &["--remote", &jenkins.url, "--username", "u", "Jenkinsfile"]);
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(
        r.err.contains("warning: a Jenkins username without --token or JENKINS_TOKEN"),
        "{}",
        r.err
    );
    assert_eq!(jenkins.requests.lock().unwrap()[0].0, None);
}

#[test]
fn a_refusal_is_printed_once_and_never_shows_the_token() {
    let jenkins = fake_jenkins(401);
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Jenkinsfile", VALID);
    write(dir.path(), "Jenkinsfile.prod", VALID);
    let r = run(
        dir.path(),
        &[
            "--remote",
            &jenkins.url,
            "--username",
            "u",
            "--token",
            "secret-token",
            "Jenkinsfile",
            "Jenkinsfile.prod",
        ],
    );
    assert_eq!(r.code, 1);
    assert_eq!(r.err.matches("401 Client Error: Unauthorized").count(), 1, "{}", r.err);
    assert!(!r.err.contains("secret-token") && !r.out.contains("secret-token"));
}

#[test]
fn jobs_keep_the_output_in_order() {
    let jenkins = fake_jenkins(200);
    let dir = tempfile::tempdir().unwrap();
    let names: Vec<String> = (0..12).map(|i| format!("Jenkinsfile.{i:02}")).collect();
    for name in &names {
        write(dir.path(), name, VALID);
    }
    let mut args = vec!["--remote", &jenkins.url, "-j", "4", "-v"];
    args.extend(names.iter().map(String::as_str));
    let r = run(dir.path(), &args);
    assert_eq!(r.code, 0, "{}", r.err);
    let mut want: String = names
        .iter()
        .map(|n| format!("Validating {n}...\n✓ {n}: Valid\n  Jenkinsfile successfully validated.\n"))
        .collect();
    want.push_str("No problems found in 12 files.\n");
    assert_eq!(r.out, want);
    assert_eq!(jenkins.requests.lock().unwrap().len(), 12);
}

#[test]
fn cannot_reach_jenkins() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Jenkinsfile", VALID);
    let r = run(dir.path(), &["--remote", &url, "Jenkinsfile"]);
    assert_eq!(r.code, 1);
    assert!(r.err.starts_with("✗ Jenkinsfile: Error connecting to Jenkins: "), "{}", r.err);
}

const TWO: &str = "pipeline {\n  agent any\n  stages { stage('a') { steps {\n    sh \"echo ${env.CHANGE_TITLE}\"\n    sh \"git checkout ${env.CHANGE_BRANCH}\"\n  } } }\n}\n";

/// A repository whose two findings are in the baseline.
fn baselined() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    write(dir.path(), "Jenkinsfile", TWO);
    let r = run(dir.path(), &["--write-baseline", "."]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(
        r.out.ends_with(
            "Wrote 2 findings to {}\n"
                .replace(
                    "{}",
                    &dunce::canonicalize(dir.path())
                        .unwrap()
                        .join(".jenkins-lint-baseline.json")
                        .display()
                        .to_string()
                )
                .as_str()
        ),
        "{}",
        r.out
    );
    dir
}

#[test]
fn the_baseline_hides_the_findings_it_holds() {
    let dir = baselined();
    let text = std::fs::read_to_string(dir.path().join(".jenkins-lint-baseline.json")).unwrap();
    assert_eq!(
        text,
        "{\"version\": 1, \"findings\": [\n  \
         {\"file\":\"Jenkinsfile\",\"rule\":\"script-injection\",\"code\":\"${env.CHANGE_BRANCH}\",\"count\":1},\n  \
         {\"file\":\"Jenkinsfile\",\"rule\":\"script-injection\",\"code\":\"${env.CHANGE_TITLE}\",\"count\":1}\n]}\n"
    );
    let r = run(dir.path(), &["."]);
    assert_eq!((r.code, r.out.as_str()), (0, "No new findings, 2 in the baseline\n"));
    let r = run(dir.path(), &["--no-baseline", "--output-format", "concise", "."]);
    assert_eq!(r.code, 1);
    assert!(r.out.contains("2 findings (2 high)\n"), "{}", r.out);
    // A warning leads the summary, and does not fail the run.
    write(dir.path(), "plugins.txt", "workflow-aggregator\n");
    write(dir.path(), "Warn.jenkinsfile", &step_pipeline("shh 'make'"));
    let r = run(dir.path(), &["--plugins", "plugins.txt", "Jenkinsfile", "Warn.jenkinsfile"]);
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(r.out.ends_with("1 warning. No new findings, 2 in the baseline\n"), "{}", r.out);
}

#[test]
fn a_new_finding_fails() {
    let dir = baselined();
    let more = TWO.replace("  } } }", "    sh \"echo ${env.CHANGE_AUTHOR_DISPLAY_NAME}\"\n  } } }");
    write(dir.path(), "Jenkinsfile", &more);
    let r = run(dir.path(), &["--output-format", "concise", "Jenkinsfile"]);
    assert_eq!(r.code, 1);
    assert!(
        r.out
            .starts_with("Jenkinsfile:6:14: high: script-injection: CHANGE_AUTHOR_DISPLAY_NAME"),
        "{}",
        r.out
    );
    assert!(r.out.contains("1 finding (1 high), 2 in the baseline\n"), "{}", r.out);
}

#[test]
fn a_file_named_twice_is_checked_once() {
    let dir = baselined();
    let full = dir.path().join("Jenkinsfile").canonicalize().unwrap();
    let r = run(dir.path(), &["Jenkinsfile", "./Jenkinsfile", full.to_str().unwrap()]);
    assert_eq!((r.code, r.out.as_str()), (0, "No new findings, 2 in the baseline\n"), "{}", r.err);
}

#[test]
fn moved_code_still_matches() {
    let dir = baselined();
    write(
        dir.path(),
        "Jenkinsfile",
        &format!("// one\n// two\n{}", TWO.replace("    sh \"echo", "      sh \"echo")),
    );
    let r = run(dir.path(), &["Jenkinsfile"]);
    assert_eq!((r.code, r.out.as_str()), (0, "No new findings, 2 in the baseline\n"));
}

#[test]
fn a_fixed_finding_gives_a_hint() {
    let dir = baselined();
    write(
        dir.path(),
        "Jenkinsfile",
        &TWO.replace("${env.CHANGE_TITLE}", "$CHANGE_TITLE")
            .replace("sh \"echo", "sh 'echo")
            .replace("TITLE\"", "TITLE'"),
    );
    let r = run(dir.path(), &["Jenkinsfile"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert_eq!(
        r.out,
        "No new findings, 1 in the baseline\n\
         note: 1 finding in the baseline no longer occurs: run with --prune-baseline to remove it\n  \
         Jenkinsfile: script-injection: ${env.CHANGE_TITLE}\n"
    );
    // The JSON output has the note on stderr.
    let r = run(dir.path(), &["--output-format", "json", "Jenkinsfile"]);
    assert!(
        r.err.ends_with("  Jenkinsfile: script-injection: ${env.CHANGE_TITLE}\n"),
        "{}",
        r.err
    );
}

#[test]
fn the_hint_keeps_a_baseline_entry_on_one_line() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    write(dir.path(), "Jenkinsfile", "node {\n}\n");
    write(
        dir.path(),
        ".jenkins-lint-baseline.json",
        r#"{"version": 1, "findings": [{"file":"Jenkinsfile","rule":"script-injection","code":"x\n::error::y\u001b[31m","count":1}]}"#,
    );
    let r = run(dir.path(), &["--output-format", "github", "Jenkinsfile"]);
    assert!(
        r.err.ends_with("\n  Jenkinsfile: script-injection: x ::error::y [31m\n"),
        "{}",
        r.err
    );
}

#[test]
fn the_hint_names_the_baseline_when_there_are_several() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    for d in ["a", "b"] {
        write(
            dir.path(),
            &format!("{d}/.jenkins-lint.yml"),
            "persona: auditor\nbaseline: base.json\n",
        );
        write(
            dir.path(),
            &format!("{d}/Jenkinsfile"),
            "node {\n  sh \"echo ${env.CHANGE_TITLE}\"\n}\n",
        );
    }
    let r = run(dir.path(), &["--write-baseline", "."]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    for d in ["a", "b"] {
        write(dir.path(), &format!("{d}/Jenkinsfile"), "node {\n}\n");
    }
    let r = run(dir.path(), &["."]);
    let note: Vec<&str> = r.out.lines().collect();
    for (line, d) in [(1, "a"), (2, "b")] {
        assert!(
            note[line].starts_with("  Jenkinsfile: script-injection: ${env.CHANGE_TITLE}, in ")
                && note[line].replace('\\', "/").ends_with(&format!("/{d}/base.json")),
            "{}",
            r.out
        );
    }
}

#[test]
fn the_hint_lists_ten_fixed_findings() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    let twice = "node {\n  sh \"a ${env.CHANGE_BRANCH}\"\n  sh \"b ${env.CHANGE_BRANCH}\"\n}\n";
    write(dir.path(), "Jenkinsfile", twice);
    for i in 10..22 {
        write(
            dir.path(),
            &format!("{i}.jenkinsfile"),
            "node {\n  sh \"echo ${env.CHANGE_TITLE}\"\n}\n",
        );
    }
    let r = run(dir.path(), &["--write-baseline", "--persona", "auditor", "."]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    write(dir.path(), "Jenkinsfile", "node {\n}\n");
    for i in 10..22 {
        write(dir.path(), &format!("{i}.jenkinsfile"), "node {\n}\n");
    }
    let r = run(dir.path(), &["--persona", "auditor", "."]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let note: Vec<&str> = r.out.lines().take_while(|l| !l.starts_with("No problems")).collect();
    assert_eq!(note.len(), 12, "{}", r.out);
    assert!(
        note[0].starts_with("note: 14 findings in the baseline no longer occur"),
        "{}",
        r.out
    );
    assert_eq!(note[1], "  10.jenkinsfile: script-injection: ${env.CHANGE_TITLE}");
    assert_eq!(note[11], "  and 3 more");
    write(dir.path(), "Jenkinsfile", "node {\n  sh \"a ${env.CHANGE_BRANCH}\"\n}\n");
    let r = run(dir.path(), &["--persona", "auditor", "Jenkinsfile"]);
    assert!(
        r.out.ends_with("\n  Jenkinsfile: script-injection: ${env.CHANGE_BRANCH}\n"),
        "{}",
        r.out
    );
    write(dir.path(), "Jenkinsfile", "node {\n}\n");
    let r = run(dir.path(), &["--persona", "auditor", "Jenkinsfile"]);
    assert!(
        r.out
            .contains("\n  Jenkinsfile: script-injection: ${env.CHANGE_BRANCH} (2 times)\n"),
        "{}",
        r.out
    );
}

#[test]
fn another_finding_in_the_same_file_fails() {
    let dir = baselined();
    // One fixed and one added: the count is the same, the code is not.
    let swapped = TWO.replace("${env.CHANGE_TITLE}", "${env.CHANGE_AUTHOR_DISPLAY_NAME}");
    write(dir.path(), "Jenkinsfile", &swapped);
    let r = run(dir.path(), &["--output-format", "concise", "Jenkinsfile"]);
    assert_eq!(r.code, 1);
    assert!(r.out.contains("CHANGE_AUTHOR"), "{}", r.out);
    assert!(!r.out.contains("CHANGE_BRANCH"), "{}", r.out);
}

#[test]
fn baseline_paths_do_not_depend_on_the_working_directory() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    write(dir.path(), "ci/Jenkinsfile", TWO);
    write(dir.path(), "Jenkinsfile", TWO);
    let ci = dir.path().join("ci");
    let ok = |r: Run| {
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
        assert!(r.out.ends_with("No new findings, 4 in the baseline\n"), "{}", r.out);
    };
    // Written from inside ci/ with a bare file name, read from the root, and the other way round.
    let r = run(
        &ci,
        &["--baseline", "base.json", "--write-baseline", "Jenkinsfile", "../Jenkinsfile"],
    );
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let text = std::fs::read_to_string(ci.join("base.json")).unwrap();
    assert!(
        text.contains(r#""file":"Jenkinsfile""#) && text.contains(r#""file":"../Jenkinsfile""#),
        "{text}"
    );
    ok(run(
        dir.path(),
        &[
            "--baseline",
            "ci/base.json",
            "--output-format",
            "concise",
            "ci/Jenkinsfile",
            "Jenkinsfile",
        ],
    ));
    run(
        dir.path(),
        &["--baseline", "ci/base.json", "--write-baseline", "ci/Jenkinsfile", "Jenkinsfile"],
    );
    assert_eq!(std::fs::read_to_string(ci.join("base.json")).unwrap(), text);
    ok(run(
        &ci,
        &[
            "--baseline",
            "./base.json",
            "--output-format",
            "concise",
            "Jenkinsfile",
            "../Jenkinsfile",
        ],
    ));
}

#[test]
fn a_baseline_with_absolute_paths_still_matches() {
    let dir = baselined();
    let path = dir.path().join(".jenkins-lint-baseline.json");
    let abs = dir.path().canonicalize().unwrap().join("Jenkinsfile");
    let abs = serde_json::to_string(&abs.to_string_lossy()).unwrap();
    let text = std::fs::read_to_string(&path).unwrap().replace(r#""Jenkinsfile""#, &abs);
    std::fs::write(&path, text).unwrap();
    let r = run(dir.path(), &["--output-format", "concise", "Jenkinsfile"]);
    assert_eq!((r.code, r.out.as_str()), (0, "No new findings, 2 in the baseline\n"), "{}", r.err);
}

#[test]
fn errors_are_never_in_the_baseline() {
    let dir = baselined();
    write(dir.path(), "Jenkinsfile", &TWO.replace("agent any", "agent"));
    let r = run(dir.path(), &["Jenkinsfile"]);
    assert_eq!(r.code, 1);
    assert!(r.err.starts_with("error: Not a valid section definition"), "{}", r.err);
}

#[test]
fn sarif_marks_the_baseline_as_suppressed() {
    let dir = baselined();
    let r = run(dir.path(), &["--output-format", "sarif", "Jenkinsfile"]);
    assert_eq!(r.code, 0, "{}", r.err);
    let v: serde_json::Value = serde_json::from_str(&r.out).unwrap();
    let results = v["runs"][0]["results"].as_array().unwrap();
    assert_eq!(results.len(), 2);
    for result in results {
        assert_eq!(result["suppressions"][0]["kind"], "external");
    }
    let r = run(dir.path(), &["--output-format", "github", "Jenkinsfile"]);
    assert_eq!((r.code, r.out.as_str()), (0, ""));
}

#[test]
fn a_missing_baseline_file_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Jenkinsfile", VALID);
    let r = run(dir.path(), &["--baseline", "nope.json", "Jenkinsfile"]);
    assert_eq!(r.code, 2);
    assert!(r.err.contains("baseline file not found: nope.json"), "{}", r.err);
}

#[test]
fn prune_removes_fixed_findings_and_adds_none() {
    let dir = baselined();
    // CHANGE_TITLE fixed, CHANGE_AUTHOR_DISPLAY_NAME added.
    write(
        dir.path(),
        "Jenkinsfile",
        &TWO.replace("${env.CHANGE_TITLE}", "${env.CHANGE_AUTHOR_DISPLAY_NAME}"),
    );
    let r = run(dir.path(), &["--prune-baseline", "--output-format", "concise", "."]);
    assert_eq!(r.code, 1);
    assert!(r.out.contains("CHANGE_AUTHOR_DISPLAY_NAME"), "{}", r.out);
    assert!(r.out.contains("Removed 1 fixed finding from "), "{}", r.out);
    let text = std::fs::read_to_string(dir.path().join(".jenkins-lint-baseline.json")).unwrap();
    assert!(
        text.contains("CHANGE_BRANCH") && !text.contains("CHANGE_TITLE") && !text.contains("CHANGE_AUTHOR"),
        "{text}"
    );
    let r = run(dir.path(), &["--output-format", "concise", "."]);
    assert_eq!(r.code, 1, "the new finding still fails: {}", r.out);
}

#[test]
fn a_moved_file_leaves_no_entries_behind() {
    let dir = baselined();
    std::fs::create_dir(dir.path().join("ci")).unwrap();
    std::fs::rename(dir.path().join("Jenkinsfile"), dir.path().join("ci/Jenkinsfile")).unwrap();
    let path = dir.path().join(".jenkins-lint-baseline.json");
    let r = run(dir.path(), &["--prune-baseline", "--output-format", "concise", "."]);
    assert!(r.out.contains("Removed 2 fixed findings from "), "{}", r.out);
    assert!(!std::fs::read_to_string(&path).unwrap().contains("\"file\""));
    let r = run(dir.path(), &["--write-baseline", "."]);
    assert!(r.out.contains("Wrote 2 findings to "), "{}", r.out);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("\"Jenkinsfile\"") && text.contains("\"ci/Jenkinsfile\""), "{text}");
}

#[test]
fn a_broken_baseline_says_how_to_recover() {
    let dir = baselined();
    write(dir.path(), ".jenkins-lint-baseline.json", "{\"version\": 1, \"findings\": [");
    let r = run(dir.path(), &["--write-baseline", "."]);
    assert_eq!(r.code, 2);
    assert!(
        r.err.contains("Fix the file or delete it, then run --write-baseline again."),
        "{}",
        r.err
    );
    assert!(!r.err.contains(r"\\?\"), "{}", r.err);
}

#[test]
fn a_file_that_does_not_parse_keeps_its_entries() {
    let dir = baselined();
    let before = std::fs::read_to_string(dir.path().join(".jenkins-lint-baseline.json")).unwrap();
    write(dir.path(), "Jenkinsfile", &TWO.replace("stages {", "stages {{"));
    for args in [&["."][..], &["--prune-baseline", "."]] {
        let r = run(dir.path(), args);
        assert_eq!(r.code, 1);
        assert!(r.err.contains("error: "), "{}", r.err);
        assert!(!r.out.contains("no longer occur"), "{}", r.out);
    }
    let after = std::fs::read_to_string(dir.path().join(".jenkins-lint-baseline.json")).unwrap();
    assert_eq!(after, before);
}

const STEPS: &str = r#"{"format": "jenkins-lint-steps", "version": 1, "steps": [
  {"name": "sh", "params": {"script": {"type": "string", "required": true}, "returnStdout": {"type": "boolean"}}},
  {"name": "echo", "params": {"message": {"type": "string", "required": true}}}
]}"#;

fn step_pipeline(step: &str) -> String {
    format!("pipeline {{\n  agent any\n  stages {{ stage('a') {{ steps {{\n    {step}\n  }} }} }}\n}}\n")
}

#[test]
fn steps_file() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "jenkins-steps.json", STEPS);
    write(dir.path(), "Jenkinsfile", &step_pipeline("sh script: 'make', returnStdot: true"));
    write(dir.path(), "Typo.jenkinsfile", &step_pipeline("shh 'make'"));
    write(dir.path(), "vars/build.groovy", "def call() {\n    buildHelper()\n}\n");

    // A parameter Jenkins would reject fails, an unknown step only warns.
    let r = run(
        dir.path(),
        &["--steps", "jenkins-steps.json", "--output-format", "concise", "Jenkinsfile"],
    );
    assert_eq!(r.code, 1, "{}", r.err);
    assert_eq!(
        r.err,
        "Jenkinsfile:4:24: error: invalid-step-parameter: Invalid parameter \"returnStdot\", did you mean \"returnStdout\"?\n\
         \x20 docs: https://jenkinsci.github.io/jenkins-lint/errors/#invalid-step-parameter\n"
    );
    let r = run(
        dir.path(),
        &[
            "--steps=jenkins-steps.json",
            "--output-format=concise",
            "Typo.jenkinsfile",
            "vars/build.groovy",
        ],
    );
    assert_eq!(r.code, 0, "{}", r.err);
    assert_eq!(
        r.err,
        "Typo.jenkinsfile:4:5: warning: unknown-step: Unknown step \"shh\": it is not in the steps file. Did you mean \"sh\"?\n\
         \x20 docs: https://jenkinsci.github.io/jenkins-lint/errors/#unknown-step\n"
    );

    // The summary counts both, also before the findings.
    let both = ["--steps", "jenkins-steps.json", "Jenkinsfile", "Typo.jenkinsfile"];
    let r = run(dir.path(), &both);
    assert_eq!(r.code, 1, "{}", r.err);
    assert!(r.out.ends_with("1 error, 1 warning.\n"), "{}", r.out);
    write(dir.path(), "Injection.jenkinsfile", INJECTION);
    let r = run(dir.path(), &[&both[..], &["Injection.jenkinsfile"]].concat());
    assert!(r.out.contains("\n1 error, 1 warning. 1 finding (1 high)\n"), "{}", r.out);

    // --ignore takes the codes, and JSON and SARIF name them.
    let r = run(
        dir.path(),
        &["--steps", "jenkins-steps.json", "--ignore", "unknown-step", "Typo.jenkinsfile"],
    );
    assert_eq!((r.code, r.err.as_str()), (0, ""));
    let r = run(
        dir.path(),
        &["--steps", "jenkins-steps.json", "--output-format", "json", "Typo.jenkinsfile"],
    );
    assert!(r.out.contains("\"severity\":\"warning\",\"code\":\"unknown-step\""), "{}", r.out);
    let r = run(
        dir.path(),
        &["--steps", "jenkins-steps.json", "--output-format", "sarif", "Jenkinsfile"],
    );
    assert!(r.out.contains("\"ruleId\":\"invalid-step-parameter\""), "{}", r.out);

    // Without --steps, parameters are checked against the latest plugins,
    // and only warn. Step names are not checked.
    let r = run(dir.path(), &["--output-format", "concise", "Jenkinsfile", "Typo.jenkinsfile"]);
    assert_eq!(
        (r.code, r.err.as_str()),
        (
            0,
            "Jenkinsfile:4:24: warning: invalid-step-parameter: Invalid parameter \"returnStdot\", did you mean \"returnStdout\"? (latest workflow-durable-task-step plugin)\n\
             \x20 docs: https://jenkinsci.github.io/jenkins-lint/errors/#invalid-step-parameter\n"
        )
    );
}

/// Warnings, and finding nothing to check, fail the run when asked.
#[test]
fn fail_on_warning() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Warn.jenkinsfile", &step_pipeline("junit testResultz: 'a.xml'"));
    write(dir.path(), "Jenkinsfile", VALID);
    for format in ["full", "concise", "json", "github"] {
        let args = ["--output-format", format, "Warn.jenkinsfile"];
        let plain = run(dir.path(), &args);
        let strict = run(dir.path(), &[&["--fail-on-warning"], &args[..]].concat());
        assert_eq!((plain.code, strict.code), (0, 1), "{format}");
        assert_eq!((plain.out, plain.err), (strict.out, strict.err), "{format}");
        let r = run(dir.path(), &["--fail-on-warning", "--output-format", format, "Jenkinsfile"]);
        assert_eq!(r.code, 0, "{format}");
    }
    // SARIF exits with 0 so that the report can be uploaded: the two do not go together.
    let r = run(dir.path(), &["--fail-on-warning", "--output-format", "sarif", "Warn.jenkinsfile"]);
    assert_eq!(r.code, 2);
    assert!(
        r.err
            .starts_with("error: --fail-on-warning cannot be used with --output-format sarif\n"),
        "{}",
        r.err
    );
    // A warning that is turned off does not count.
    let r = run(
        dir.path(),
        &["--fail-on-warning", "--ignore", "invalid-step-parameter", "Warn.jenkinsfile"],
    );
    assert_eq!(r.code, 0, "{}", r.err);

    // With --remote, Jenkins decides about an agent type from a plugin.
    let jenkins = fake_jenkins(200);
    write(
        dir.path(),
        "Ecs.jenkinsfile",
        &VALID.replace("agent any", "agent { ecs { inheritFrom 'a' } }"),
    );
    let r = run(dir.path(), &["--fail-on-warning", "Ecs.jenkinsfile"]);
    assert_eq!(r.code, 1);
    let r = run(dir.path(), &["--fail-on-warning", "--remote", &jenkins.url, "Ecs.jenkinsfile"]);
    assert_eq!((r.code, r.err.as_str()), (0, ""));

    let empty = tempfile::tempdir().unwrap();
    for args in [
        &["--fail-on-warning", "."][..],
        &["--fail-on-warning", "--output-format", "json", "."],
    ] {
        let r = run(empty.path(), args);
        assert_eq!((r.code, r.err.as_str()), (1, "warning: no files to check found in .\n"), "{args:?}");
    }
}

#[test]
fn every_file_skipped() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Jenkinsfile", VALID);
    write(dir.path(), "ci/Jenkinsfile", VALID);
    let warning = "warning: no files to check found in .: --include, --skip or the config file skips every file found\n";
    // A pattern that leaves nothing, such as a typo.
    for args in [
        &["--include", "*.jenkinsfle", "."][..],
        &["--skip", "Jenkinsfile", "."],
        &["--output-format", "json", "--include", "*.jenkinsfle", "."],
    ] {
        let r = run(dir.path(), args);
        assert_eq!((r.code, r.err.as_str()), (0, warning), "{args:?}");
        let r = run(dir.path(), &[&["--fail-on-warning"], args].concat());
        assert_eq!((r.code, r.err.as_str()), (1, warning), "{args:?}");
    }
    write(dir.path(), ".jenkins-lint.yml", "skip: [\"**\"]\n");
    let r = run(dir.path(), &["--fail-on-warning", "."]);
    assert_eq!((r.code, r.err.as_str()), (1, warning));
    // Not when some file is checked.
    let r = run(dir.path(), &["--no-config", "--fail-on-warning", "--skip", "ci/*", "."]);
    assert_eq!((r.code, r.err.as_str()), (0, ""));
    // Not for files named one by one, which a pre-commit hook passes.
    let r = run(dir.path(), &["--fail-on-warning", "Jenkinsfile", "ci/Jenkinsfile"]);
    assert_eq!((r.code, r.out.as_str(), r.err.as_str()), (0, "", ""));
}

#[test]
fn a_pipeline_in_a_text_file() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Jenkinsfile.txt", INJECTION);
    write(dir.path(), "old/release.txt", SCRIPTED);
    write(dir.path(), "docker/jenkins-plugins.txt", "git\n");
    let r = run(dir.path(), &["Jenkinsfile.txt"]);
    assert_eq!(r.code, 1, "{}{}", r.out, r.err);
    assert!(
        r.out.contains("high[script-injection]") && r.out.contains(" --> Jenkinsfile.txt:4:14"),
        "{}",
        r.out
    );
    // By name, a .txt file is a plugins.txt unless it holds a pipeline.
    let r = run(dir.path(), &["-v", "old/release.txt", "docker/jenkins-plugins.txt"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("old/release.txt: Valid (Scripted)"), "{}", r.out);
    assert!(r.out.contains("docker/jenkins-plugins.txt: Valid (plugins file)"), "{}", r.out);
    // A list of plugins named after a Jenkinsfile is still one.
    write(dir.path(), "docker/Jenkinsfile-plugins.txt", "git\n");
    let r = run(dir.path(), &["-v", "docker/Jenkinsfile-plugins.txt"]);
    assert!(
        r.out.contains("Jenkinsfile-plugins.txt: Valid (plugins file)"),
        "{}{}",
        r.out,
        r.err
    );
    // A search finds only the one named after a Jenkinsfile.
    let r = run(dir.path(), &["--output-format", "concise", "."]);
    assert_eq!(r.code, 1, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("Jenkinsfile.txt:4:14: high: script-injection"), "{}", r.out);
    assert!(!r.out.contains("release.txt") && !r.out.contains("plugins.txt"), "{}", r.out);
}

#[test]
fn plugins_file() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "plugins.txt",
        "# Our plugins\nworkflow-aggregator:600.vb_57cdd26fdd7\njunit\n",
    );
    write(dir.path(), "Jenkinsfile", &step_pipeline("junit testResultz: 'x.xml'"));
    write(dir.path(), "Typo.jenkinsfile", &step_pipeline("shh 'make'"));
    // Symbols of any plugin are known as values, but not steps of other plugins.
    write(
        dir.path(),
        "Values.jenkinsfile",
        "def s = scmGit(branches: [[name: 'main']])\ncheckout s\ndef f = copyArtifacts(projectName: 'a')\n",
    );

    // The catalog has the latest plugins: every problem only warns.
    let r = run(
        dir.path(),
        &[
            "--plugins",
            "plugins.txt",
            "--output-format",
            "concise",
            "Jenkinsfile",
            "Typo.jenkinsfile",
            "Values.jenkinsfile",
        ],
    );
    assert_eq!(r.code, 0, "{}", r.err);
    assert_eq!(
        r.err,
        "Jenkinsfile:4:11: warning: invalid-step-parameter: Invalid parameter \"testResultz\", did you mean \"testResults\"? (latest junit plugin)\n\
         \x20 docs: https://jenkinsci.github.io/jenkins-lint/errors/#invalid-step-parameter\n\
         Typo.jenkinsfile:4:5: warning: unknown-step: Unknown step \"shh\": no plugin in the plugins file has it. Did you mean \"sh\"?\n\
         \x20 docs: https://jenkinsci.github.io/jenkins-lint/errors/#unknown-step\n\
         Values.jenkinsfile:3:9: warning: unknown-step: Unknown step \"copyArtifacts\": no plugin in the plugins file has it\n"
    );
    // Warnings are counted, apart from findings.
    assert!(r.out.ends_with("3 warnings.\n"), "{}", r.out);

    // Without the steps of a plugin, unknown steps are not reported.
    write(dir.path(), "plugins.txt", "workflow-aggregator\njunit\nour-private-plugin\n");
    let r = run(dir.path(), &["--plugins", "plugins.txt", "Typo.jenkinsfile"]);
    assert_eq!(r.code, 0);
    assert_eq!(
        r.err,
        "note: not in the step catalog: our-private-plugin. Their steps are not known, so unknown steps are not reported.\n"
    );

    let r = run(dir.path(), &["--plugins", "plugins.txt", "--steps", "x.json", "Jenkinsfile"]);
    assert_eq!(r.code, 2);
    let r = run(dir.path(), &["--plugins", "missing.txt", "Jenkinsfile"]);
    assert_eq!(r.code, 2);
    assert!(r.err.contains("--plugins missing.txt: "), "{}", r.err);
    // A file with no plugins would make every step unknown.
    write(dir.path(), "empty.txt", "# none yet\n\n");
    let r = run(dir.path(), &["--plugins", "empty.txt", "Jenkinsfile"]);
    assert_eq!(r.code, 2);
    assert!(r.err.contains("--plugins empty.txt: no plugins in the file"), "{}", r.err);
    write(dir.path(), "plugins.yaml", "plugins:\n  - artifactId: git\n");
    let r = run(dir.path(), &["--plugins", "plugins.yaml", "Jenkinsfile"]);
    assert_eq!(r.code, 2);
    assert!(r.err.contains("--plugins plugins.yaml: line 2 is not a plugin"), "{}", r.err);
}

#[test]
fn bad_steps_files() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Jenkinsfile", VALID);
    write(dir.path(), "gdsl.json", "{\"steps\": []}");
    write(dir.path(), "new.json", "{\"format\": \"jenkins-lint-steps\", \"version\": 2}");
    for (file, error) in [
        ("missing.json", "missing.json: "),
        ("gdsl.json", "not a steps file"),
        ("new.json", "version 2 needs a newer jenkins-lint"),
    ] {
        let r = run(dir.path(), &["--steps", file, "Jenkinsfile"]);
        assert_eq!(r.code, 2, "{file}");
        assert!(r.err.contains(error), "{file}: {}", r.err);
    }
}

const IMAGE: &str =
    "pipeline {\n  agent { docker { image 'maven' } }\n  stages { stage('a') { steps {\n    sh \"echo ${env.CHANGE_TITLE}\"\n  } } }\n}\n";

/// A repository with a Jenkinsfile in the root, test/ and sub/, each with an
/// unpinned-image and a script-injection finding.
fn configured(config: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    for name in ["Jenkinsfile", "test/Jenkinsfile", "sub/Jenkinsfile"] {
        write(dir.path(), name, IMAGE);
    }
    write(dir.path(), ".jenkins-lint.yml", config);
    dir
}

/// file:rule of each finding in concise output.
fn found(out: &str) -> Vec<String> {
    let mut v: Vec<String> = out
        .lines()
        .filter_map(|l| {
            let (file, rest) = l.split_once(':')?;
            let rule = rest.split(": ").nth(2)?;
            Some(format!("{}:{rule}", file.replace('\\', "/")))
        })
        .collect();
    v.sort();
    v
}

#[test]
fn each_file_uses_its_nearest_config() {
    let dir = configured("rules:\n  unpinned-image:\n    ignore: [\"test/**\"]\n");
    write(
        dir.path(),
        "sub/.jenkins-lint.yml",
        "rules:\n  script-injection:\n    disable: true\n",
    );
    let r = run(dir.path(), &["--output-format", "concise", "."]);
    assert_eq!(r.code, 1, "{}{}", r.out, r.err);
    assert_eq!(
        found(&r.out),
        [
            "Jenkinsfile:script-injection",
            "Jenkinsfile:unpinned-image",
            "sub/Jenkinsfile:unpinned-image",
            "test/Jenkinsfile:script-injection",
        ]
    );
    // The same from inside test/: the result does not depend on where it runs.
    let r = run(&dir.path().join("test"), &["--output-format", "concise", "Jenkinsfile"]);
    assert_eq!(found(&r.out), ["Jenkinsfile:script-injection"]);
}

#[test]
fn the_command_line_wins() {
    let dir = configured("min-severity: high\nrules:\n  script-injection:\n    disable: true\n");
    let r = run(dir.path(), &["--output-format", "concise", "Jenkinsfile"]);
    assert_eq!((r.code, r.out.as_str()), (0, "No problems found in 1 file.\n"), "{}", r.err);
    let r = run(dir.path(), &["--min-severity", "low", "--output-format", "concise", "Jenkinsfile"]);
    assert_eq!(found(&r.out), ["Jenkinsfile:unpinned-image"]);
    let r = run(
        dir.path(),
        &[
            "--no-config",
            "--ignore",
            "unpinned-image",
            "--output-format",
            "concise",
            "Jenkinsfile",
        ],
    );
    assert_eq!(found(&r.out), ["Jenkinsfile:script-injection"]);
    write(dir.path(), "other.yml", "rules:\n  unpinned-image:\n    disable: true\n");
    let r = run(dir.path(), &["--config", "other.yml", "--output-format", "concise", "Jenkinsfile"]);
    assert_eq!(found(&r.out), ["Jenkinsfile:script-injection"]);
}

#[test]
fn skip_applies_to_files_named_on_the_command_line() {
    let dir = configured("skip: [\"/test/**\"]\n");
    let r = run(dir.path(), &["-v", "test/Jenkinsfile"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("⊘ test/Jenkinsfile: Skipped (matches skip pattern)"), "{}", r.out);
    // Anchored to the config file's directory: sub/test/ is checked.
    write(dir.path(), "sub/test/Jenkinsfile", IMAGE);
    let r = run(dir.path(), &["sub/test/Jenkinsfile"]);
    assert_eq!(r.code, 1, "{}{}", r.out, r.err);
}

#[test]
fn a_config_elsewhere_matches_the_paths_as_given() {
    let dir = configured("");
    write(
        dir.path(),
        "ci/jl.yml",
        "include: [\"sub/**\"]\nrules:\n  unpinned-image:\n    ignore: [\"sub/**\"]\n",
    );
    let r = run(dir.path(), &["--config", "ci/jl.yml", "--output-format", "concise", "."]);
    assert_eq!(r.code, 1, "{}{}", r.out, r.err);
    assert_eq!(found(&r.out), ["sub/Jenkinsfile:script-injection"]);
}

#[test]
fn a_config_above_the_git_root_is_not_used() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), ".jenkins-lint.yml", "rules:\n  script-injection:\n    disable: true\n");
    std::fs::create_dir_all(dir.path().join("repo/.git")).unwrap();
    write(dir.path(), "repo/Jenkinsfile", INJECTION);
    let r = run(&dir.path().join("repo"), &["--output-format", "concise", "Jenkinsfile"]);
    assert_eq!(found(&r.out), ["Jenkinsfile:script-injection"]);
}

#[test]
fn config_errors_stop_the_run() {
    for (config, message) in [
        (
            "min_severity: high\n",
            ".jenkins-lint.yml:1:1: unknown key `min_severity`; did you mean `min-severity`?",
        ),
        (
            "rules:\n  unpined-image:\n    disable: true\n",
            ".jenkins-lint.yml:2:3: unknown rule `unpined-image`; did you mean `unpinned-image`?",
        ),
        ("rules:\n  unpinned-image:\n    disable: yes\n", "invalid boolean"),
        (
            "persona: everything\n",
            "unknown value `everything`; expected one of regular, pedantic, auditor",
        ),
        ("steps: [missing.json]\n", "missing.json"),
        ("baseline: missing.json\n", "baseline file not found"),
        ("skip: Jenkinsfile\n", ".jenkins-lint.yml:1:7: expected a list"),
        (
            "rules:\n  unpinned-image: ~\n",
            ".jenkins-lint.yml:2:19: expected `key: value` lines",
        ),
    ] {
        let dir = configured(config);
        let r = run(dir.path(), &["Jenkinsfile"]);
        assert_eq!(r.code, 2, "{config}: {}{}", r.out, r.err);
        assert!(r.err.contains(message), "{config}: {}", r.err);
    }
    let dir = configured("");
    write(dir.path(), ".jenkins-lint.yaml", "");
    let r = run(dir.path(), &["Jenkinsfile"]);
    assert_eq!(r.code, 2, "{}", r.err);
    assert!(r.err.contains("keep one"), "{}", r.err);
    // --no-config reads none of them.
    assert_eq!(run(dir.path(), &["--no-config", "Jenkinsfile"]).code, 1);
}

#[test]
fn the_config_names_the_baseline() {
    let dir = configured("baseline: ci/known.json\n");
    std::fs::create_dir(dir.path().join("ci")).unwrap();
    let r = run(dir.path(), &["--write-baseline", "--output-format", "concise", "Jenkinsfile"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(dir.path().join("ci/known.json").is_file());
    let r = run(dir.path(), &["--output-format", "concise", "Jenkinsfile"]);
    assert_eq!((r.code, r.out.as_str()), (0, "No new findings, 2 in the baseline\n"), "{}", r.err);
}

const CREDS: &str = "withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {";
const CURL: &str = "sh \"curl -u admin:${token} https://nexus.example.com\"";

/// A shared library whose steps put their argument into a script, with a
/// Jenkinsfile that passes them a secret.
fn library() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    write(
        dir.path(),
        "Jenkinsfile",
        &format!("node {{\n  {CREDS}\n    deploy(TOKEN)\n    deploy.toProd(TOKEN)\n    publish(token: TOKEN)\n  }}\n}}\n"),
    );
    write(
        dir.path(),
        "vars/deploy.groovy",
        &format!("def call(String token) {{\n  {CURL}\n}}\ndef toProd(String token) {{\n  {CURL}\n}}\n"),
    );
    write(
        dir.path(),
        "vars/publish.groovy",
        "def call(Map config) {\n  sh \"curl -u admin:${config.token} https://nexus.example.com\"\n}\n",
    );
    dir
}

/// line:column of each finding in a Jenkinsfile with this code inside
/// `withCredentials`, which is on line 1.
fn passed(dir: &Path, code: &str) -> Vec<String> {
    write(dir, "Jenkinsfile", &format!("{CREDS}\n{code}\n}}\n"));
    let r = run(dir, &["--output-format", "concise", "Jenkinsfile"]);
    assert_eq!(r.err, "");
    r.out
        .lines()
        .filter_map(|l| l.strip_prefix("Jenkinsfile:")?.split_once(": ").map(|(at, _)| at.to_string()))
        .collect()
}

#[test]
fn values_are_followed_into_library_steps() {
    let dir = library();
    let r = run(dir.path(), &["--output-format", "concise", "."]);
    assert_eq!(r.code, 1);
    for (at, step) in [
        ("3:12", "vars/deploy.groovy:2"),
        ("4:19", "vars/deploy.groovy:5"),
        ("5:20", "vars/publish.groovy:2"),
    ] {
        let line = format!("Jenkinsfile:{at}: high: secret-interpolation: TOKEN is a secret, and in {step}, Groovy puts it into ");
        assert!(r.out.contains(&line), "{line}\n{}", r.out);
    }
    assert!(r.out.contains("3 findings (3 high)"), "{}", r.out);
    // Alone, as a pre-commit hook gets it, the file has the same findings.
    let alone = run(dir.path(), &["--output-format", "concise", "Jenkinsfile"]);
    assert_eq!(alone.out, r.out);
    let json = run(dir.path(), &["--output-format", "json", "."]);
    assert_eq!(json.out.matches("\"rule\":\"secret-interpolation\"").count(), 3, "{}", json.out);
    let github = run(dir.path(), &["--output-format", "github", "."]);
    assert_eq!(github.out.matches("file=Jenkinsfile,").count(), 3, "{}", github.out);
    let sarif = run(dir.path(), &["--output-format", "sarif", "."]);
    assert_eq!(sarif.out.matches("\"ruleId\":\"secret-interpolation\"").count(), 3, "{}", sarif.out);
}

#[test]
fn input_is_followed_into_library_steps() {
    let dir = library();
    write(dir.path(), "Jenkinsfile", "node {\n  deploy(env.CHANGE_TITLE)\n}\n");
    let r = run(dir.path(), &["--output-format", "concise", "Jenkinsfile"]);
    assert!(
        r.out
            .contains("Jenkinsfile:2:10: high: script-injection: CHANGE_TITLE is the pull request title")
            && r.out.contains("in vars/deploy.groovy:2, "),
        "{}",
        r.out
    );
}

#[test]
fn values_are_followed_into_library_classes() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    write(
        dir.path(),
        "src/org/example/Git.groovy",
        "package org.example\nclass Git {\n  def steps\n  void checkout(String branch) {\n    steps.sh \"git checkout ${branch}\"\n  }\n}\n",
    );
    write(
        dir.path(),
        "ci/Jenkinsfile",
        "node {\n  def git = new org.example.Git(steps: this)\n  git.checkout(env.CHANGE_BRANCH)\n}\n",
    );
    let r = run(dir.path(), &["--output-format", "concise", "."]);
    assert_eq!(r.code, 1);
    // Without `ci/`, which is `ci\` on Windows.
    let line = "Jenkinsfile:3:16: high: script-injection: CHANGE_BRANCH is the name of the pull request's branch, \
                and in src/org/example/Git.groovy:5, Groovy puts it into branch ";
    assert!(r.out.contains(line), "{}", r.out);
    assert!(r.out.contains("1 finding (1 high)"), "{}", r.out);
    // Alone, the file has the same finding, and the class has none of its own.
    let alone = run(&dir.path().join("ci"), &["--output-format", "concise", "Jenkinsfile"]);
    assert!(alone.out.contains("in src/org/example/Git.groovy:5, "), "{}", alone.out);
    let class = run(dir.path(), &["src"]);
    assert_eq!((class.code, class.out.as_str()), (0, "No problems found in 1 file.\n"));
    // A class that does not parse is not followed.
    write(
        dir.path(),
        "src/org/example/Git.groovy",
        "class Git {\n  void checkout(String branch) {\n",
    );
    let r = run(dir.path(), &["ci/Jenkinsfile"]);
    assert_eq!((r.code, r.out.as_str()), (0, "No problems found in 1 file.\n"));
}

#[test]
fn a_library_step_s_own_problems_stay_in_its_file() {
    let dir = library();
    write(
        dir.path(),
        "vars/deploy.groovy",
        "def call(String token) {\n  sh \"echo ${env.CHANGE_TITLE}\"\n  env.TITLE = env.CHANGE_TITLE\n}\n",
    );
    write(
        dir.path(),
        "Jenkinsfile",
        &format!("{CREDS}\n  deploy(TOKEN)\n  sh \"$TITLE\"\n}}\n"),
    );
    let r = run(dir.path(), &["--output-format", "concise", "."]);
    assert_eq!(r.out.matches(": script-injection: ").count(), 1, "{}", r.out);
    assert!(!r.out.contains("Jenkinsfile:"), "{}", r.out);
}

#[test]
fn library_steps_are_followed_into_their_methods_and_other_steps() {
    let dir = library();
    write(
        dir.path(),
        "vars/ship.groovy",
        "def call(Map config) {\n  upload(config.token)\n}\ndef upload(t) {\n  deploy.toProd(t)\n}\n",
    );
    assert_eq!(passed(dir.path(), "ship(token: TOKEN)"), ["2:13"]);
    // Between the steps of a library too.
    write(
        dir.path(),
        "vars/all.groovy",
        &format!("def call() {{\n  {CREDS}\n    deploy(TOKEN)\n  }}\n}}\n"),
    );
    let r = run(dir.path(), &["--output-format", "concise", "vars/all.groovy"]);
    assert!(r.out.contains("all.groovy:3:12: high: secret-interpolation"), "{}", r.out);
    // A step that calls itself.
    write(dir.path(), "vars/loop.groovy", "def call(t) {\n  loop(t)\n  sh t\n}\n");
    assert_eq!(passed(dir.path(), "loop(TOKEN)"), ["2:6"]);
}

#[test]
fn a_library_call_is_reported_once_per_value() {
    let dir = library();
    write(
        dir.path(),
        "vars/deploy.groovy",
        "def call(a, b = '') {\n  echo \"$a\"\n  sh \"one $a\"\n  sh \"two $a $b\"\n  bat \"three $a\"\n}\n",
    );
    // At each call, where the value goes in.
    assert_eq!(passed(dir.path(), "def t = TOKEN\ndeploy(t)\ndeploy(t)"), ["3:8", "4:8"]);
    let r = run(dir.path(), &["--persona", "auditor", "--output-format", "concise", "Jenkinsfile"]);
    assert_eq!(r.out.matches(": secret-interpolation: ").count(), 2, "{}", r.out);
    let r = run(dir.path(), &["Jenkinsfile"]);
    assert!(r.out.contains("----- TOKEN is read here, into t\n"), "{}", r.out);
    // Through a Map, at the call too.
    assert_eq!(passed(dir.path(), "def c = [token: TOKEN]\npublish(c)"), ["3:9"]);
    // The step's own argument is said by the finding in its script.
    write(dir.path(), "Jenkinsfile", &format!("{CREDS}\n  deploy(\"x $TOKEN\")\n}}\n"));
    let r = run(dir.path(), &["--persona", "auditor", "--output-format", "concise", "Jenkinsfile"]);
    assert_eq!(r.out.matches(": secret-interpolation: ").count(), 1, "{}", r.out);
    assert!(r.out.contains("Jenkinsfile:2:13: high: "), "{}", r.out);
}

#[test]
fn steps_come_from_the_nearest_library() {
    let dir = library();
    let safe = "def call(String token) {\n  echo 'safe'\n}\n";
    write(dir.path(), "team/vars/deploy.groovy", safe);
    let call = format!("{CREDS}\n  deploy(TOKEN)\n}}\n");
    write(dir.path(), "team/jobs/Jenkinsfile", &call);
    write(dir.path(), "jobs/Jenkinsfile", &call);
    write(dir.path(), "nested/.git/HEAD", "");
    write(dir.path(), "nested/Jenkinsfile", &call);
    std::fs::remove_file(dir.path().join("Jenkinsfile")).unwrap();
    let r = run(dir.path(), &["--output-format", "concise", "."]);
    assert_eq!(found(&r.out), ["jobs/Jenkinsfile:secret-interpolation"], "{}", r.out);
    // From inside a directory too.
    let r = run(&dir.path().join("jobs"), &["--output-format", "concise", "Jenkinsfile"]);
    assert_eq!(found(&r.out), ["Jenkinsfile:secret-interpolation"], "{}", r.out);
}

#[test]
fn a_fix_leaves_calls_into_the_library() {
    let dir = library();
    assert_eq!(passed(dir.path(), "deploy(TOKEN)\nsh \"x $TOKEN\""), ["2:8", "3:7"]);
    let r = run(
        dir.path(),
        &["--fix", "--unsafe-fixes", "--output-format", "concise", "Jenkinsfile"],
    );
    assert!(r.out.contains("Found 2 findings (1 fixed, 1 remaining)."), "{}", r.out);
    let text = std::fs::read_to_string(dir.path().join("Jenkinsfile")).unwrap();
    assert!(text.contains("deploy(TOKEN)\nsh 'x \"$TOKEN\"'"), "{text}");
}

#[test]
fn a_dash_checks_standard_input() {
    let dir = tempfile::tempdir().unwrap();
    for command in [&[][..], &["check"]] {
        let r = pipe(dir.path(), &[command, &["-"]].concat(), VALID.as_bytes());
        assert_eq!((r.code, r.out.as_str(), r.err.as_str()), (0, "No problems found in 1 file.\n", ""));
    }
    let broken = INJECTION.replace("agent any", "agent");
    let r = pipe(dir.path(), &["--output-format", "concise", "-"], broken.as_bytes());
    assert_eq!(r.code, 1);
    assert!(r.err.starts_with("<stdin>:2:3: error: Not a valid section definition"), "{}", r.err);
    assert!(r.out.starts_with("<stdin>:4:14: high: script-injection: CHANGE_TITLE"), "{}", r.out);
    let r = pipe(dir.path(), &["-"], broken.as_bytes());
    assert!(r.err.contains("\n --> <stdin>:2:3\n"), "{}", r.err);
    let r = pipe(dir.path(), &["--output-format", "json", "-"], INJECTION.as_bytes());
    assert_eq!(r.code, 1);
    assert!(r.out.starts_with("[{\"file\":\"<stdin>\",\"declarative\":true,"), "{}", r.out);
    let r = pipe(dir.path(), &["--diff", "--unsafe-fixes", "-"], LEAK.as_bytes());
    assert_eq!(r.code, 1);
    assert!(r.out.starts_with("--- <stdin>\n+++ <stdin>\n"), "{}", r.out);
    assert!(r.out.contains("+    sh 'deploy --token \"$TOKEN\"'\n"), "{}", r.out);
    let r = pipe(dir.path(), &["-"], b"pipeline { agent \xff }");
    assert_eq!(r.code, 1);
    assert!(r.err.starts_with("Error reading file <stdin>: not UTF-8"), "{}", r.err);
}

#[test]
fn standard_input_can_have_a_file_name() {
    // The findings of Jenkinsfile are in the baseline.
    let dir = baselined();
    let r = pipe(dir.path(), &["-"], TWO.as_bytes());
    assert_eq!(r.code, 1, "{}", r.out);
    let r = pipe(dir.path(), &["--stdin-filename", "Jenkinsfile", "-"], TWO.as_bytes());
    assert_eq!((r.code, r.out.as_str()), (0, "No new findings, 2 in the baseline\n"));
    // The file itself is not read, and need not exist.
    let r = pipe(
        dir.path(),
        &["--output-format", "concise", "--stdin-filename", "ci/Jenkinsfile", "-"],
        LEAK.as_bytes(),
    );
    assert_eq!(r.code, 1);
    assert!(r.out.starts_with("ci/Jenkinsfile:2:24: high: secret-interpolation"), "{}", r.out);
    // The name says what kind of file it is.
    std::fs::create_dir(dir.path().join("vars")).unwrap();
    let r = pipe(dir.path(), &["-v", "--stdin-filename", "vars/greet.groovy", "-"], HELPER.as_bytes());
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(r.out.contains("Valid (shared library)"), "{}", r.out);
}

#[test]
fn the_config_applies_to_standard_input() {
    let dir = configured(
        "skip: [\"/test/**\"]\ninclude: [\"Jenkinsfile\"]\nmin-severity: high\nrules:\n  script-injection:\n    disable: true\n",
    );
    let r = pipe(dir.path(), &["-"], IMAGE.as_bytes());
    assert_eq!((r.code, r.out.as_str()), (0, "No problems found in 1 file.\n"), "{}", r.err);
    let r = pipe(dir.path(), &["--no-config", "-"], IMAGE.as_bytes());
    assert_eq!(r.code, 1, "{}", r.out);
    // Without a name, no pattern leaves it out. With one, they apply.
    let r = pipe(dir.path(), &["-v", "--stdin-filename", "test/Jenkinsfile", "-"], IMAGE.as_bytes());
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(r.out.contains("Skipped (matches skip pattern)"), "{}", r.out);
}

#[test]
fn standard_input_is_sent_to_jenkins() {
    let jenkins = fake_jenkins(200);
    let dir = tempfile::tempdir().unwrap();
    let r = pipe(dir.path(), &["--remote", &jenkins.url, "-v", "-"], VALID.as_bytes());
    assert_eq!(r.code, 0, "{}", r.err);
    assert!(
        r.out.contains("✓ <stdin>: Valid\n  Jenkinsfile successfully validated.\n"),
        "{}",
        r.out
    );
    assert_eq!(*jenkins.requests.lock().unwrap(), [(None, VALID.to_string())]);
}

#[test]
fn standard_input_usage_errors() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "Jenkinsfile", VALID);
    for (args, message) in [
        (
            &["-", "Jenkinsfile"][..],
            "`-` reads standard input and cannot be used with other paths",
        ),
        (&["--stdin-filename", "J", "Jenkinsfile"], "--stdin-filename needs `-` as the path"),
        (&["--fix", "-"], "--fix cannot be used with standard input: --diff shows the fixes"),
        (
            &["--write-baseline", "-"],
            "--write-baseline and --prune-baseline cannot be used with standard input",
        ),
        (
            &["--prune-baseline", "-"],
            "--write-baseline and --prune-baseline cannot be used with standard input",
        ),
    ] {
        let r = pipe(dir.path(), args, VALID.as_bytes());
        assert_eq!(r.code, 2, "{args:?}");
        assert!(r.err.contains(message), "{args:?}: {}", r.err);
    }
}
