//! The jenkins-lint command: which files to check, the options, and the
//! output.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::OsString;
use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};

use clap::builder::styling::{AnsiColor, Effects, Styles};
use clap::error::ErrorKind;
use clap::parser::ValueSource;
use clap::{ColorChoice, Command, CommandFactory, FromArgMatches, Parser, ValueEnum};

use crate::baseline::{self, Baseline};
use crate::check::{fix, lint_with};
use crate::config::{self, Config};
use crate::diag::{Report, Severity};
use crate::discover::{expand_paths, is_library_dir, is_plugins_file, path_match, relative_match};
use crate::library::Libraries;
use crate::output::{
    diagnostics_full, diagnostics_text, file_json, findings_full, findings_text, fixed_text, github_annotations, renderer, Docs,
    UnreadableJson,
};
use crate::remote::{Jenkins, Verdict};
use crate::rules::fix::{Disposition, Mode};
use crate::rules::{self, Confidence, Filter, Finding, Persona};
use crate::sarif::{sarif, Checked as SarifFile};
use crate::steps::{self, Catalog};

const NAME: &str = "jenkins-lint";

const STYLES: Styles = Styles::styled()
    .header(AnsiColor::Green.on_default().effects(Effects::BOLD))
    .usage(AnsiColor::Green.on_default().effects(Effects::BOLD))
    .literal(AnsiColor::Cyan.on_default().effects(Effects::BOLD))
    .placeholder(AnsiColor::Cyan.on_default());

/// Printed with --verbose when files are checked offline only.
pub const OFFLINE_NOTE: &str = "note: checking offline: step parameters are checked against the latest version of each \
     plugin, and step names and other plugin-dependent checks are skipped. Pass --plugins, --steps or --remote to \
     check them against your plugins.";

#[derive(Debug, Clone, Copy, PartialEq, ValueEnum)]
pub enum Format {
    #[value(alias = "text")]
    Full,
    Concise,
    Json,
    Sarif,
    Github,
}

impl Format {
    /// Printed for people to read, with a summary.
    fn is_text(self) -> bool {
        matches!(self, Format::Full | Format::Concise)
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Level {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum PersonaArg {
    Regular,
    Pedantic,
    Auditor,
}

/// Check Jenkinsfiles offline: Groovy syntax, Declarative Pipeline structure and security
#[derive(Debug, Parser)]
#[command(
    name = "jenkins-lint",
    version,
    styles = STYLES,
    after_help = "Documentation: https://jenkinsci.github.io/jenkins-lint/"
)]
struct Args {
    /// Files or directories to check, or `-` for standard input
    #[arg(required = true, value_name = "PATH")]
    paths: Vec<PathBuf>,

    /// Also validate with this Jenkins; without a URL, uses JENKINS_URL
    #[arg(long, value_name = "URL", num_args = 0..=1, require_equals = true, default_missing_value = "", help_heading = "Jenkins")]
    remote: Option<String>,
    /// Jenkins username, with --remote [env: JENKINS_USER]
    #[arg(long, value_name = "USER", requires = "remote", help_heading = "Jenkins")]
    username: Option<String>,
    /// Jenkins API token, with --remote [env: JENKINS_TOKEN]
    #[arg(long, value_name = "TOKEN", requires = "remote", help_heading = "Jenkins")]
    token: Option<String>,
    /// Check steps against a steps file exported from your Jenkins
    #[arg(long, value_name = "FILE", help_heading = "Jenkins")]
    steps: Vec<PathBuf>,
    /// Check steps against the plugins in this plugins.txt
    #[arg(long, value_name = "FILE", conflicts_with = "steps", help_heading = "Jenkins")]
    plugins: Option<PathBuf>,
    /// Files to send to Jenkins at once
    #[arg(short, long, value_name = "N", default_value_t = 8, value_parser = clap::value_parser!(u16).range(1..), help_heading = "Jenkins")]
    jobs: u16,

    /// Apply fixes to the files
    #[arg(long, overrides_with = "no_fix", help_heading = "Fixes")]
    fix: bool,
    #[arg(long, overrides_with = "fix", hide = true)]
    no_fix: bool,
    /// Include fixes that can change what a pipeline does
    #[arg(long, overrides_with = "no_unsafe_fixes", help_heading = "Fixes")]
    unsafe_fixes: bool,
    #[arg(long, overrides_with = "unsafe_fixes", hide = true)]
    no_unsafe_fixes: bool,
    /// List the fixes that were applied
    #[arg(long, overrides_with = "no_show_fixes", help_heading = "Fixes")]
    show_fixes: bool,
    #[arg(long, overrides_with = "show_fixes", hide = true)]
    no_show_fixes: bool,
    /// Show the fixes as a diff, without applying them
    #[arg(long, conflicts_with = "remote", help_heading = "Fixes")]
    diff: bool,

    /// How many security findings to show
    #[arg(long, value_enum, default_value_t = PersonaArg::Regular, help_heading = "Rules")]
    persona: PersonaArg,
    /// Leave out findings below this severity
    #[arg(long, value_enum, value_name = "LEVEL", default_value_t = Level::Low, help_heading = "Rules")]
    min_severity: Level,
    /// Leave out findings below this confidence
    #[arg(long, value_enum, value_name = "LEVEL", default_value_t = Level::Low, help_heading = "Rules")]
    min_confidence: Level,
    /// Rules to turn off, such as unknown-step
    #[arg(long, value_name = "RULE", value_delimiter = ',', value_parser = rule_id, help_heading = "Rules")]
    ignore: Vec<&'static str>,

    /// Skip files that match this glob
    #[arg(long, value_name = "PATTERN", help_heading = "Files")]
    skip: Vec<String>,
    /// Check only files that match this glob
    #[arg(long, value_name = "PATTERN", help_heading = "Files")]
    include: Vec<String>,
    /// Check standard input as the file with this name
    #[arg(long, value_name = "PATH", help_heading = "Files")]
    stdin_filename: Option<PathBuf>,

    /// Findings in this file do not fail the run [default: .jenkins-lint-baseline.json]
    #[arg(long, value_name = "FILE", help_heading = "Baseline")]
    baseline: Option<PathBuf>,
    /// Write all findings to the baseline file
    #[arg(long, conflicts_with_all = ["fix", "diff", "no_baseline"], help_heading = "Baseline")]
    write_baseline: bool,
    /// Remove fixed findings from the baseline file
    #[arg(long, conflicts_with_all = ["fix", "diff", "no_baseline", "write_baseline"], help_heading = "Baseline")]
    prune_baseline: bool,
    /// Ignore the baseline file
    #[arg(long, conflicts_with = "baseline", help_heading = "Baseline")]
    no_baseline: bool,

    /// Use this settings file instead of .jenkins-lint.yml
    #[arg(long, value_name = "FILE", conflicts_with = "no_config", help_heading = "Settings")]
    config: Option<PathBuf>,
    /// Read no .jenkins-lint.yml
    #[arg(long, help_heading = "Settings")]
    no_config: bool,

    /// Exit with 1 on warnings too, or when no files are found
    #[arg(long, conflicts_with = "diff")]
    fail_on_warning: bool,
    /// Output format
    #[arg(long, value_enum, value_name = "FORMAT", default_value_t = Format::Full)]
    output_format: Format,
    /// Show what is checked, skipped and found
    #[arg(short, long)]
    verbose: bool,
}

/// Help and errors in color like the output: NO_COLOR is handled by clap, FORCE_COLOR here.
fn command() -> Command {
    let force = std::env::var_os("FORCE_COLOR").is_some_and(|v| !v.is_empty());
    let (lit, ph) = (STYLES.get_literal(), STYLES.get_placeholder());
    Args::command()
        .color(if force { ColorChoice::Always } else { ColorChoice::Auto })
        .override_usage(format!(
            "{lit}jenkins-lint{lit:#} [{lit}check{lit:#}] {ph}[OPTIONS] <PATH>...{ph:#}"
        ))
}

fn rule_id(name: &str) -> Result<&'static str, String> {
    let name = name.trim();
    let code = steps::CODES.iter().copied().find(|c| *c == name);
    rules::rule_id(name).or(code).ok_or_else(|| {
        let ids: Vec<&str> = rules::RULES.iter().map(|r| r.id).chain(steps::CODES.iter().copied()).collect();
        format!("unknown rule; the rules are {}", ids.join(", "))
    })
}

fn level(l: Level) -> (rules::Severity, Confidence) {
    match l {
        Level::Low => (rules::Severity::Low, Confidence::Low),
        Level::Medium => (rules::Severity::Medium, Confidence::Medium),
        Level::High => (rules::Severity::High, Confidence::High),
    }
}

/// Standard input, checked as a file.
#[derive(Debug)]
pub struct Stdin {
    /// --stdin-filename, or `<stdin>`.
    pub path: PathBuf,
    /// --stdin-filename was given: --skip and --include apply to a name.
    pub named: bool,
    /// Read when the run starts.
    text: Result<String, String>,
}

#[derive(Debug)]
pub struct Options {
    pub paths: Vec<PathBuf>,
    /// `-`: check standard input instead of `paths`.
    pub stdin: Option<Stdin>,
    /// The Jenkins to validate with, or None to check offline only.
    pub remote: Option<String>,
    pub username: Option<String>,
    pub token: Option<String>,
    pub jobs: usize,
    /// --steps or --plugins, merged: they replace a config file's.
    pub steps: Option<Arc<Catalog>>,
    /// --persona, --min-severity and --min-confidence, where given: they
    /// win over a config file.
    pub persona: Option<Persona>,
    pub min_severity: Option<rules::Severity>,
    pub min_confidence: Option<Confidence>,
    /// --ignore: added to the rules a config file turns off.
    pub ignore: Vec<&'static str>,
    pub config: ConfigChoice,
    /// --fix: rewrite the files with the fixes.
    pub fix: bool,
    /// --unsafe-fixes: the fixes include those that can change behaviour.
    pub unsafe_fixes: bool,
    /// --show-fixes: name each fix made.
    pub show_fixes: bool,
    /// --diff: print what the fixes would change instead.
    pub diff: bool,
    pub format: Format,
    /// --fail-on-warning: warnings fail the run, as errors do.
    pub fail_on_warning: bool,
    pub skip: Vec<String>,
    pub include: Vec<String>,
    pub verbose: bool,
    /// The baseline file to read, and with --write-baseline to write, where
    /// a config file names none.
    pub baseline: Option<PathBuf>,
    /// --baseline or --no-baseline: a config file's baseline is not used.
    pub baseline_given: bool,
    pub write_baseline: bool,
    pub prune_baseline: bool,
}

/// Which config files to read.
#[derive(Debug)]
pub enum ConfigChoice {
    /// The nearest .jenkins-lint.yml of each file.
    Find,
    /// --config: this one for every file.
    File(Box<Config>),
    /// --no-config.
    Off,
}

/// The options, read from the command line and the environment: an `env`
/// lookup. Err is the exit code after --help, --version or a usage error.
pub fn parse_args(args: impl IntoIterator<Item = OsString>, env: impl Fn(&str) -> Option<String>) -> Result<Options, ExitCode> {
    let mut args: Vec<OsString> = args.into_iter().collect();
    // `jenkins-lint check PATH` is `jenkins-lint PATH`.
    if args.first().and_then(|a| a.to_str()) == Some("check") {
        args.remove(0);
    }
    // pre-commit puts the file names right after a hook's args, so --remote
    // only takes the next argument as its URL when it is one:
    // `--remote Jenkinsfile` checks Jenkinsfile with JENKINS_URL.
    let mut argv = vec![OsString::from(NAME)];
    let mut rest = args.into_iter().peekable();
    while let Some(arg) = rest.next() {
        if arg == "--" {
            argv.push(arg);
            argv.extend(rest.by_ref());
            break;
        }
        if arg == "--remote" {
            match rest.peek().and_then(|a| a.to_str()) {
                Some(next) if next.contains("://") => {
                    let url = rest.next().unwrap_or_default();
                    let mut joined = OsString::from("--remote=");
                    joined.push(url);
                    argv.push(joined);
                }
                _ => argv.push(OsString::from("--remote=")),
            }
            continue;
        }
        argv.push(arg);
    }
    let fail = |e: clap::Error| {
        let _ = e.print();
        ExitCode::from(e.exit_code() as u8)
    };
    let matches = command().try_get_matches_from(argv).map_err(fail)?;
    let a = Args::from_arg_matches(&matches).map_err(fail)?;
    let given = |id: &str| matches.value_source(id) == Some(ValueSource::CommandLine);
    let error = |kind: ErrorKind, message: &str| fail(command().error(kind, message));
    if a.diff && !a.output_format.is_text() {
        return Err(error(
            ErrorKind::ArgumentConflict,
            "--diff cannot be used with --output-format json, sarif or github",
        ));
    }
    if a.fail_on_warning && matches!(a.output_format, Format::Sarif) {
        return Err(error(
            ErrorKind::ArgumentConflict,
            "--fail-on-warning cannot be used with --output-format sarif",
        ));
    }
    let remote = match a.remote {
        None => None,
        Some(url) => {
            let url = if url.is_empty() {
                env("JENKINS_URL").unwrap_or_default()
            } else {
                url
            };
            if url.is_empty() {
                return Err(error(
                    ErrorKind::MissingRequiredArgument,
                    "--remote needs a URL: pass --remote=URL or set JENKINS_URL",
                ));
            }
            if !a.output_format.is_text() {
                return Err(error(
                    ErrorKind::ArgumentConflict,
                    "--output-format json, sarif or github cannot be used with --remote",
                ));
            }
            Some(url)
        }
    };
    let (username, token) = match remote {
        Some(_) => (a.username.or_else(|| env("JENKINS_USER")), a.token.or_else(|| env("JENKINS_TOKEN"))),
        None => (None, None),
    };
    // Basic auth needs both: with one, Jenkins is called without credentials.
    if username.is_some() != token.is_some() {
        let (given, missing) = if username.is_some() {
            ("username", "--token or JENKINS_TOKEN")
        } else {
            ("token", "--username or JENKINS_USER")
        };
        eprintln!("warning: a Jenkins {given} without {missing}: Jenkins is called without credentials");
    }
    if (a.write_baseline || a.prune_baseline) && !a.output_format.is_text() {
        return Err(error(
            ErrorKind::ArgumentConflict,
            "--write-baseline and --prune-baseline cannot be used with --output-format json, sarif or github",
        ));
    }
    let stdin = a.paths.iter().any(|p| p.as_os_str() == "-");
    let conflict = match () {
        _ if stdin && a.paths.len() > 1 => Some("`-` reads standard input and cannot be used with other paths"),
        _ if !stdin && a.stdin_filename.is_some() => Some("--stdin-filename needs `-` as the path"),
        _ if stdin && a.fix => Some("--fix cannot be used with standard input: --diff shows the fixes"),
        _ if stdin && (a.write_baseline || a.prune_baseline) => {
            Some("--write-baseline and --prune-baseline cannot be used with standard input")
        }
        _ => None,
    };
    if let Some(message) = conflict {
        return Err(error(ErrorKind::ArgumentConflict, message));
    }
    let stdin = stdin.then(|| Stdin {
        named: a.stdin_filename.is_some(),
        path: a.stdin_filename.unwrap_or_else(|| PathBuf::from("<stdin>")),
        text: Ok(String::new()),
    });
    let cwd = std::env::current_dir().unwrap_or_default();
    let baseline = match a.baseline {
        _ if a.no_baseline => None,
        Some(path) => {
            if !a.write_baseline && !path.is_file() {
                return Err(error(
                    ErrorKind::ValueValidation,
                    &format!("baseline file not found: {}", path.display()),
                ));
            }
            Some(path)
        }
        None => baseline::find(&cwd).or_else(|| a.write_baseline.then(|| baseline::default_path(&cwd))),
    };
    let catalog = load_catalog(&a.steps, a.plugins.as_deref()).map_err(|e| error(ErrorKind::ValueValidation, &e))?;
    let config = match a.config {
        _ if a.no_config => ConfigChoice::Off,
        Some(path) => ConfigChoice::File(Box::new(config::load(&path).map_err(|e| error(ErrorKind::ValueValidation, &e))?)),
        None => ConfigChoice::Find,
    };
    let mut ignore = a.ignore;
    ignore.dedup();
    Ok(Options {
        paths: a.paths,
        stdin,
        remote,
        username,
        token,
        jobs: a.jobs as usize,
        steps: catalog.map(Arc::new),
        persona: given("persona").then_some(match a.persona {
            PersonaArg::Regular => Persona::Regular,
            PersonaArg::Pedantic => Persona::Pedantic,
            PersonaArg::Auditor => Persona::Auditor,
        }),
        min_severity: given("min_severity").then_some(level(a.min_severity).0),
        min_confidence: given("min_confidence").then_some(level(a.min_confidence).1),
        ignore,
        config,
        fix: a.fix,
        unsafe_fixes: a.unsafe_fixes,
        show_fixes: a.show_fixes,
        diff: a.diff,
        format: a.output_format,
        fail_on_warning: a.fail_on_warning,
        skip: a.skip,
        include: a.include,
        verbose: a.verbose,
        baseline,
        baseline_given: a.no_baseline || given("baseline"),
        write_baseline: a.write_baseline,
        prune_baseline: a.prune_baseline,
    })
}

impl Options {
    /// The fixes that --fix makes, --diff shows and `[*]` marks.
    fn mode(&self) -> Mode {
        if self.unsafe_fixes {
            Mode::All
        } else {
            Mode::Safe
        }
    }

    /// A file's text, or why it cannot be read.
    fn read(&self, path: &Path) -> Result<String, String> {
        match &self.stdin {
            Some(stdin) => stdin.text.clone(),
            None => std::fs::read_to_string(path).map_err(read_error),
        }
    }
}

/// The steps of --steps files, or of the plugins in a plugins.txt.
fn load_catalog(steps: &[PathBuf], plugins: Option<&Path>) -> Result<Option<Catalog>, String> {
    if let Some(path) = plugins {
        let text = std::fs::read_to_string(path).map_err(|e| format!("--plugins {}: {e}", path.display()))?;
        let names = steps::plugin_names(&text).map_err(|e| format!("--plugins {}: {e}", path.display()))?;
        let (catalog, missing) = Catalog::bundled(&names);
        if !missing.is_empty() {
            eprintln!(
                "note: not in the step catalog: {}. Their steps are not known, so unknown steps are not reported.",
                missing.join(", ")
            );
        }
        return Ok(Some(catalog));
    }
    if steps.is_empty() {
        return Ok(None);
    }
    Catalog::load(steps).map(Some).map_err(|e| format!("--steps {e}"))
}

/// What applies to the files of one config file, or of none: the config
/// file with the command line over it.
struct Settings {
    config: Option<Config>,
    filter: Filter,
    steps: Option<Arc<Catalog>>,
    baseline: Option<PathBuf>,
}

impl Settings {
    fn new(o: &Options, config: Option<Config>) -> Result<Settings, String> {
        let c = config.as_ref();
        let mut ignore = o.ignore.clone();
        for id in c.map(|c| c.disable.as_slice()).unwrap_or_default() {
            if !ignore.contains(id) {
                ignore.push(id);
            }
        }
        let filter = Filter {
            persona: o.persona.or(c.and_then(|c| c.persona)).unwrap_or(Persona::Regular),
            min_severity: o.min_severity.or(c.and_then(|c| c.min_severity)).unwrap_or(rules::Severity::Low),
            min_confidence: o.min_confidence.or(c.and_then(|c| c.min_confidence)).unwrap_or(Confidence::Low),
            ignore,
        };
        let name = |c: &Config| c.path.display().to_string();
        let steps = match c {
            _ if o.steps.is_some() => o.steps.clone(),
            Some(c) => load_catalog(&c.steps, c.plugins.as_deref())
                .map_err(|e| format!("{}: {}", name(c), e.trim_start_matches("--")))?
                .map(Arc::new),
            None => None,
        };
        let baseline = match c.and_then(|c| c.baseline.as_ref()) {
            Some(path) if !o.baseline_given => {
                if !o.write_baseline && !path.is_file() {
                    return Err(format!("{}: baseline file not found: {}", name(c.unwrap()), path.display()));
                }
                Some(path.clone())
            }
            _ => o.baseline.clone(),
        };
        Ok(Settings {
            config,
            filter,
            steps,
            baseline,
        })
    }
}

/// A file to check, and what applies to it.
struct Job {
    path: PathBuf,
    /// Its settings, in Plan::settings.
    settings: usize,
    /// Why it is skipped.
    skip: Option<&'static str>,
    filter: Filter,
}

struct Plan {
    settings: Vec<Settings>,
    jobs: Vec<Job>,
}

/// The settings of each file: its nearest config file's, or --config's.
fn plan(files: &[PathBuf], o: &Options) -> Result<Plan, String> {
    let mut settings: Vec<Settings> = Vec::new();
    let mut by_config: HashMap<Option<PathBuf>, usize> = HashMap::new();
    let mut by_dir: HashMap<PathBuf, Option<PathBuf>> = HashMap::new();
    let cwd = std::env::current_dir().unwrap_or_default();
    let cwd = dunce::canonicalize(&cwd).unwrap_or(cwd);
    let mut jobs = Vec::new();
    // The rules.<id>.ignore patterns that match a file: (settings, pattern).
    let mut used: HashSet<(usize, usize)> = HashSet::new();
    for path in files {
        let full = dunce::canonicalize(path).unwrap_or_else(|_| cwd.join(path));
        let key = match &o.config {
            ConfigChoice::Off => None,
            ConfigChoice::File(c) => Some(c.path.clone()),
            ConfigChoice::Find => {
                let dir = full.parent().map(Path::to_path_buf).unwrap_or_default();
                match by_dir.get(&dir) {
                    Some(found) => found.clone(),
                    None => {
                        // Named from here when it is under here.
                        let found = config::find(&dir)?.map(|p| p.strip_prefix(&cwd).map(Path::to_path_buf).unwrap_or(p));
                        by_dir.insert(dir, found.clone());
                        found
                    }
                }
            }
        };
        let index = match by_config.get(&key) {
            Some(i) => *i,
            None => {
                let config = match (&o.config, &key) {
                    (ConfigChoice::File(c), _) => Some((**c).clone()),
                    (_, Some(path)) => Some(config::load(path)?),
                    (_, None) => None,
                };
                settings.push(Settings::new(o, config)?);
                by_config.insert(key, settings.len() - 1);
                settings.len() - 1
            }
        };
        let s = &settings[index];
        // Outside the config file's directory, globs match the path as given.
        let rel = s.config.as_ref().map(|c| {
            let r = full.strip_prefix(&c.dir).unwrap_or(path);
            let r = r.strip_prefix(".").unwrap_or(r);
            r.to_string_lossy().replace('\\', "/")
        });
        let mut filter = s.filter.clone();
        if let (Some(c), Some(rel)) = (&s.config, &rel) {
            for (k, (id, pattern)) in c.ignore.iter().enumerate() {
                if relative_match(rel, pattern) {
                    used.insert((index, k));
                    if !filter.ignore.contains(id) {
                        filter.ignore.push(id);
                    }
                }
            }
        }
        jobs.push(Job {
            skip: skip_reason(path, rel.as_deref(), o, s),
            path: path.clone(),
            settings: index,
            filter,
        });
    }
    if o.verbose {
        let say = |line: String| {
            if o.format.is_text() {
                println!("{line}");
            } else {
                eprintln!("{line}");
            }
        };
        for (i, s) in settings.iter().enumerate() {
            let Some(c) = &s.config else { continue };
            let off = if c.disable.is_empty() {
                String::new()
            } else {
                format!(" (rules off: {})", c.disable.join(", "))
            };
            say(format!("note: using {}{off}", c.path.display()));
            for (k, (id, pattern)) in c.ignore.iter().enumerate() {
                if !used.contains(&(i, k)) {
                    say(format!(
                        "note: {}: rules.{id}.ignore `{pattern}` matches no file checked",
                        c.path.display()
                    ));
                }
            }
        }
    }
    Ok(Plan { settings, jobs })
}

/// Why a file is not checked: --include, --skip and the config file's.
/// `rel` is its path from the config file's directory, or as given.
fn skip_reason(path: &Path, rel: Option<&str>, o: &Options, s: &Settings) -> Option<&'static str> {
    if o.stdin.as_ref().is_some_and(|stdin| !stdin.named) {
        return None;
    }
    let p = path.to_string_lossy();
    let (include, skip) = match &s.config {
        Some(c) => (c.include.as_slice(), c.skip.as_slice()),
        None => (&[][..], &[][..]),
    };
    let in_config = |patterns: &[String]| rel.is_some_and(|r| patterns.iter().any(|pat| relative_match(r, pat)));
    let given = |patterns: &[String]| patterns.iter().any(|pat| path_match(&p, pat));
    let has_include = !(o.include.is_empty() && include.is_empty());
    if has_include && !(given(&o.include) || in_config(include)) {
        return Some("does not match include pattern");
    }
    if given(&o.skip) || in_config(skip) {
        return Some("matches skip pattern");
    }
    None
}

fn in_library(path: &Path) -> bool {
    path.parent().is_some_and(is_library_dir)
}

/// What checking one file found.
struct Checked {
    /// Read error, as printed.
    unreadable: Option<String>,
    report: Report,
    /// The text that `report` and `findings` are about: the file, or what
    /// --fix made of it.
    text: String,
    findings: Vec<Finding>,
    fixed: Vec<Finding>,
    /// How many findings the baseline holds.
    known: usize,
    /// It was read and parsed, so its findings are complete.
    analyzed: bool,
}

impl Checked {
    fn valid(&self) -> bool {
        self.unreadable.is_none() && !self.report.diagnostics.iter().any(|d| d.severity == Severity::Error)
    }

    /// Whether it fails the run.
    fn fails(&self, o: &Options) -> bool {
        !self.valid() || !self.findings.is_empty() || (o.fail_on_warning && !self.report.diagnostics.is_empty())
    }
}

fn read_error(e: std::io::Error) -> String {
    match e.kind() {
        // Jenkins reads a Jenkinsfile as UTF-8: other bytes become U+FFFD.
        std::io::ErrorKind::InvalidData => "not UTF-8; Jenkins reads Jenkinsfiles as UTF-8, so save it as UTF-8".to_string(),
        _ => e.to_string(),
    }
}

/// Check one file, and with --fix rewrite it with the fixes made.
fn check_file(path: &Path, o: &Options, filter: &Filter, steps: Option<&Catalog>, libraries: &mut Libraries) -> Checked {
    let mode = o.mode();
    let src = match o.read(path) {
        Ok(s) => s,
        Err(e) => {
            return Checked {
                unreadable: Some(e),
                report: Report::default(),
                text: String::new(),
                findings: Vec::new(),
                fixed: Vec::new(),
                known: 0,
                analyzed: false,
            }
        }
    };
    if is_plugins_file(path, &src) {
        return check_plugins_file(src, filter);
    }
    let parsed = fix(&src, libraries.of(path).as_deref(), filter, mode);
    let analyzed = parsed.is_ok();
    let (fixed, findings, text, unreadable) = match parsed {
        Ok(f) if o.fix && f.src != src => match std::fs::write(path, &f.src) {
            Ok(()) => (f.fixed, f.remaining, f.src, None),
            Err(e) => (Vec::new(), f.findings, src, Some(e.to_string())),
        },
        Ok(f) => (Vec::new(), f.findings, src, None),
        // A syntax error: lint() below reports it.
        Err(_) => (Vec::new(), Vec::new(), src, None),
    };
    // Shared libraries that Jenkins trusts run outside the sandbox.
    let findings = if in_library(path) {
        findings.into_iter().filter(|f| f.rule != "sandbox-rejected").collect()
    } else {
        findings
    };
    let mut report = report(&text, path, filter, steps);
    if o.remote.is_some() {
        // Jenkins knows the types it has.
        report
            .diagnostics
            .retain(|d| d.code != Some(crate::validate::UNKNOWN_AGENT_TYPE) && d.code != Some(crate::validate::MISSPELLED_NAME));
    }
    Checked {
        analyzed: analyzed && unreadable.is_none(),
        unreadable,
        report,
        text,
        findings,
        fixed,
        known: 0,
    }
}

/// A plugins.txt: the findings of the plugins it names.
fn check_plugins_file(text: String, filter: &Filter) -> Checked {
    let (findings, report, analyzed) = match rules::plugin_health::check_plugins(&text) {
        Ok(f) => (f.into_iter().filter(|f| filter.shows(f)).collect(), Report::default(), true),
        Err(d) => (
            Vec::new(),
            Report {
                diagnostics: vec![d],
                declarative: false,
            },
            false,
        ),
    };
    Checked {
        unreadable: None,
        report,
        text,
        findings,
        fixed: Vec::new(),
        known: 0,
        analyzed,
    }
}

/// The errors and warnings of a file, less the codes that are turned off.
fn report(text: &str, path: &Path, filter: &Filter, steps: Option<&Catalog>) -> Report {
    let steps = steps.unwrap_or_else(|| Catalog::every());
    let mut r = lint_with(text, Some(steps), in_library(path));
    r.diagnostics.retain(|d| d.code.is_none_or(|c| !filter.ignore.contains(&c)));
    r
}

/// The baseline files of the settings, read once each.
type Baselines = BTreeMap<PathBuf, Baseline>;

fn load_baselines(plan: &Plan, o: &Options) -> Result<Baselines, ExitCode> {
    let mut out = Baselines::new();
    for path in plan.settings.iter().filter_map(|s| s.baseline.as_ref()) {
        if out.contains_key(&baseline_key(path)) {
            continue;
        }
        let b = Baseline::load(path).map_err(|e| {
            eprintln!("Error reading the baseline {e}");
            eprintln!("Fix the file or delete it, then run --write-baseline again.");
            ExitCode::from(2)
        })?;
        out.insert(baseline_key(path), b);
    }
    if o.prune_baseline && !out.values().any(|b| b.path.is_file()) {
        eprintln!("error: --prune-baseline needs a baseline file");
        return Err(ExitCode::from(2));
    }
    Ok(out)
}

/// One key for the paths of the same baseline file.
fn baseline_key(path: &Path) -> PathBuf {
    match (path.parent().and_then(|p| dunce::canonicalize(p).ok()), path.file_name()) {
        (Some(dir), Some(name)) => dir.join(name),
        _ => path.to_path_buf(),
    }
}

/// The baseline of a file's settings.
fn baseline_of<'a>(baselines: &'a mut Baselines, plan: &Plan, job: &Job) -> Option<&'a mut Baseline> {
    let path = plan.settings[job.settings].baseline.as_ref()?;
    baselines.get_mut(&baseline_key(path))
}

/// The findings that are new, and how many are in the baseline.
fn split(baseline: Option<&mut Baseline>, path: &Path, c: &mut Checked, write: bool) -> Vec<Finding> {
    let all = std::mem::take(&mut c.findings);
    match baseline {
        // A file that does not parse keeps its entries.
        Some(b) if c.analyzed => {
            let (new, known) = b.split(path, &c.text, all);
            c.known = known.len() + if write { new.len() } else { 0 };
            if write {
                Vec::new()
            } else {
                new
            }
        }
        _ => all,
    }
}

/// How many fixed baseline entries the note lists.
const FIXED_SHOWN: usize = 10;

/// A baseline is a file anyone can edit: keep its text on one line.
fn one_line(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

fn fixed_note(baselines: &Baselines) -> Option<String> {
    let n: usize = baselines.values().map(Baseline::fixed).sum();
    let (findings, occur, them) = if n == 1 {
        ("finding", "occurs", "it")
    } else {
        ("findings", "occur", "them")
    };
    if n == 0 {
        return None;
    }
    let mut note = format!("note: {n} {findings} in the baseline no longer {occur}: run with --prune-baseline to remove {them}");
    // With several baselines, say which one an entry is in.
    let several = baselines.values().filter(|b| b.fixed() > 0).count() > 1;
    let mut entries = Vec::new();
    for b in baselines.values() {
        for (file, rule, code, count) in b.fixed_entries() {
            let times = if count > 1 { format!(" ({count} times)") } else { String::new() };
            let of = if several {
                format!(", in {}", b.path.display())
            } else {
                String::new()
            };
            entries.push(one_line(&format!("{file}: {rule}: {code}{times}{of}")));
        }
    }
    for entry in entries.iter().take(FIXED_SHOWN) {
        note.push_str(&format!("\n  {entry}"));
    }
    if entries.len() > FIXED_SHOWN {
        note.push_str(&format!("\n  and {} more", entries.len() - FIXED_SHOWN));
    }
    Some(note)
}

pub fn run(mut o: Options) -> ExitCode {
    if let Some(stdin) = &mut o.stdin {
        let mut text = String::new();
        stdin.text = std::io::stdin().read_to_string(&mut text).map(|_| text).map_err(read_error);
    }
    let (files, empty) = match &o.stdin {
        Some(stdin) => (vec![stdin.path.clone()], Vec::new()),
        None => expand_paths(&o.paths),
    };
    let report = !o.format.is_text();
    if files.is_empty() {
        let dirs: Vec<String> = empty.iter().map(|d| d.display().to_string()).collect();
        eprintln!("warning: no files to check found in {}", dirs.join(", "));
    } else if o.verbose {
        for dir in &empty {
            let line = format!("note: no files to check found in {}", dir.display());
            if report {
                eprintln!("{line}");
            } else {
                println!("{line}");
            }
        }
    }
    // Nothing to check: don't call Jenkins. A report is still written, so
    // that a tool reading it gets an empty one.
    if files.is_empty() && !report {
        return if o.fail_on_warning { ExitCode::FAILURE } else { ExitCode::SUCCESS };
    }
    let plan = match plan(&files, &o) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    // A directory whose files are all skipped has nothing to check either.
    // Not for files named one by one, which a pre-commit hook passes.
    let dirs: Vec<String> = o.paths.iter().filter(|p| p.is_dir()).map(|d| d.display().to_string()).collect();
    let skipped = !files.is_empty() && !dirs.is_empty() && plan.jobs.iter().all(|j| j.skip.is_some());
    if skipped {
        eprintln!(
            "warning: no files to check found in {}: --include, --skip or the config file skips every file found",
            dirs.join(", ")
        );
    }
    let nothing = o.fail_on_warning && (files.is_empty() || skipped);
    let offline = plan.settings.iter().all(|s| s.steps.is_none());
    if o.verbose && o.remote.is_none() && offline && !report && !o.diff {
        println!("{OFFLINE_NOTE}");
    }
    let mut baselines = match load_baselines(&plan, &o) {
        Ok(b) => b,
        Err(code) => return code,
    };
    if report || o.diff {
        return write_report(&plan, &o, &mut baselines, nothing);
    }

    let mode = o.mode();
    let checked = plan.jobs.iter().filter(|j| j.skip.is_none()).count();
    let mut counts = [0usize; 3]; // high, medium, low
    let mut fixed = 0;
    let mut fixable = [0usize; 2]; // safe, unsafe
    let mut passed = !nothing;
    let mut known = 0;
    let mut errors = 0;
    let mut warnings = 0;
    let mut send: HashSet<&Path> = HashSet::new();
    let stdout = std::io::stdout();
    let full = o.format == Format::Full;
    let out_renderer = renderer(stdout.is_terminal());
    let err_renderer = renderer(std::io::stderr().is_terminal());
    let mut out = stdout.lock();
    let mut docs = Docs::default();
    let mut libraries = Libraries::default();
    for job in &plan.jobs {
        let path = &job.path;
        if let Some(reason) = job.skip {
            // With --remote, said in file order with the files Jenkins checks.
            if o.verbose && o.remote.is_none() {
                let _ = writeln!(out, "⊘ {}: Skipped ({reason})", path.display());
            }
            continue;
        }
        let name = path.to_string_lossy();
        let steps = plan.settings[job.settings].steps.as_deref();
        let mut c = check_file(path, &o, &job.filter, steps, &mut libraries);
        c.findings = split(baseline_of(&mut baselines, &plan, job), path, &mut c, o.write_baseline);
        known += c.known;
        if o.show_fixes {
            let _ = write!(out, "{}", fixed_text(&name, &c.fixed));
        }
        fixed += c.fixed.len();
        let problems = match &c.unreadable {
            Some(e) => format!("Error reading file {name}: {e}\n"),
            None if full => diagnostics_full(&name, &c.text, &c.report, &err_renderer, &mut docs),
            None => diagnostics_text(&name, &c.report, &mut docs),
        };
        if !problems.is_empty() {
            let _ = out.flush(); // keep the output in file order when piped
            eprint!("{problems}");
        }
        let found = if full {
            findings_full(&name, &c.text, &c.findings, mode, &out_renderer, &mut docs)
        } else {
            findings_text(&name, &c.findings, mode, &mut docs)
        };
        let _ = write!(out, "{found}");
        for f in &c.findings {
            counts[match f.severity {
                rules::Severity::High => 0,
                rules::Severity::Medium => 1,
                rules::Severity::Low => 2,
            }] += 1;
            if let Some(fix) = &f.fix {
                fixable[(fix.disposition == Disposition::Unsafe) as usize] += 1;
            }
        }
        for d in &c.report.diagnostics {
            match d.severity {
                Severity::Error => errors += 1,
                Severity::Warning => warnings += 1,
            }
        }
        passed &= !c.fails(&o);
        if !c.valid() {
            continue;
        }
        if c.report.declarative && o.remote.is_some() {
            send.insert(path.as_path());
        } else if c.report.declarative {
            // A file that --fix changed is in the summary, not valid as it was.
            if o.verbose && c.findings.is_empty() && c.fixed.is_empty() {
                let _ = writeln!(out, "✓ {}: Valid", path.display());
            }
        } else if c.findings.is_empty() && c.fixed.is_empty() {
            // Shared library files are never pipelines.
            let library = in_library(path);
            if o.verbose {
                let kind = if is_plugins_file(path, &c.text) {
                    "plugins file"
                } else if library {
                    "shared library"
                } else {
                    "Scripted"
                };
                let _ = writeln!(out, "✓ {}: Valid ({kind})", path.display());
            }
        }
    }

    let total: usize = counts.iter().sum();
    let plural = |n: usize| if n == 1 { "" } else { "s" };
    let mut clean = false;
    if o.fix && fixed + total > 0 {
        let found = fixed + total;
        let _ = writeln!(out, "Found {found} finding{} ({fixed} fixed, {total} remaining).", plural(found));
    } else if total > 0 {
        let parts: Vec<String> = ["high", "medium", "low"]
            .iter()
            .zip(counts)
            .filter(|(_, n)| *n > 0)
            .map(|(s, n)| format!("{n} {s}"))
            .collect();
        let more = if known > 0 {
            format!(", {known} in the baseline")
        } else {
            String::new()
        };
        let _ = writeln!(
            out,
            "{}{total} finding{} ({}){more}",
            tally(errors, warnings),
            plural(total),
            parts.join(", ")
        );
    } else if known > 0 && !o.write_baseline {
        let _ = writeln!(out, "{}No new findings, {known} in the baseline", tally(errors, warnings));
    } else if errors + warnings > 0 {
        let _ = writeln!(out, "{}", tally(errors, warnings).trim_end());
    } else if !o.write_baseline {
        clean = true;
    }
    for b in baselines.values() {
        if o.write_baseline {
            match b.write() {
                Ok(n) => {
                    let _ = writeln!(out, "Wrote {n} finding{} to {}", plural(n), b.path.display());
                }
                Err(e) => {
                    eprintln!("Error writing the baseline {e}");
                    passed = false;
                }
            }
        } else if o.prune_baseline {
            match b.prune() {
                Ok(n) => {
                    let _ = writeln!(out, "Removed {n} fixed finding{} from {}", plural(n), b.path.display());
                }
                Err(e) => {
                    eprintln!("Error writing the baseline {e}");
                    passed = false;
                }
            }
        }
    }
    if !o.write_baseline && !o.prune_baseline {
        if let Some(note) = fixed_note(&baselines) {
            let _ = writeln!(out, "{note}");
        }
    }
    // What --fix would fix, and the unsafe fixes
    // that --unsafe-fixes would add.
    let (applicable, hidden) = if o.unsafe_fixes {
        (fixable[0] + fixable[1], 0)
    } else {
        (fixable[0], fixable[1])
    };
    let hidden_note = |n: usize| {
        let fixes = if n == 1 { "fix" } else { "fixes" };
        format!("{n} hidden {fixes} can be enabled with the `--unsafe-fixes` option")
    };
    if applicable > 0 {
        let more = if hidden > 0 {
            format!(" ({})", hidden_note(hidden))
        } else {
            String::new()
        };
        let _ = writeln!(out, "[*] {applicable} fixable with the `--fix` option{more}.");
    } else if hidden > 0 {
        let _ = writeln!(out, "No fixes available ({}).", hidden_note(hidden));
    }
    drop(out);

    if let Some(url) = &o.remote {
        let jenkins = Jenkins::new(url, o.username.as_deref(), o.token.as_deref());
        passed &= validate_remote(&jenkins, &plan.jobs, &send, &o);
    }
    // Said last, so that it is not said before Jenkins rejects a file.
    if clean && passed && checked > 0 {
        println!("No problems found in {checked} file{}.", if checked == 1 { "" } else { "s" });
    }
    if passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Validate the files in `send` with Jenkins, up to --jobs at a time, and
/// print each result in the order of `files`. Returns whether all passed.
fn validate_remote(jenkins: &Jenkins, jobs: &[Job], send: &HashSet<&Path>, o: &Options) -> bool {
    let queue: Vec<&PathBuf> = jobs.iter().map(|j| &j.path).filter(|f| send.contains(f.as_path())).collect();
    let next = AtomicUsize::new(0);
    let (tx, rx) = mpsc::channel::<(usize, Verdict)>();
    let mut all_valid = true;
    let mut printed: HashSet<String> = HashSet::new();
    std::thread::scope(|scope| {
        for _ in 0..o.jobs.min(queue.len()) {
            let tx = tx.clone();
            let (next, queue) = (&next, &queue);
            scope.spawn(move || loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                let Some(path) = queue.get(i) else { break };
                let verdict = match o.read(path) {
                    Ok(src) => jenkins.validate(&src),
                    Err(e) => Verdict::Invalid(format!("Error reading file: {e}")),
                };
                if tx.send((i, verdict)).is_err() {
                    break;
                }
            });
        }
        drop(tx);
        let mut results: Vec<Option<Verdict>> = vec![None; queue.len()];
        let mut index = 0;
        let mut pending = rx.iter();
        for job in jobs {
            let path = &job.path;
            if let Some(reason) = job.skip {
                if o.verbose {
                    println!("⊘ {}: Skipped ({reason})", path.display());
                }
                continue;
            }
            if !send.contains(path.as_path()) {
                continue;
            }
            if o.verbose {
                println!("Validating {}...", path.display());
            }
            while results[index].is_none() {
                match pending.next() {
                    Some((i, v)) => results[i] = Some(v),
                    None => break,
                }
            }
            match results[index].take() {
                Some(Verdict::NotDeclarative) if o.verbose => {
                    println!("⊘ {}: Skipped (not a Declarative Pipeline)", path.display())
                }
                Some(Verdict::NotDeclarative) => {}
                Some(Verdict::Valid(message)) => {
                    if o.verbose {
                        println!("✓ {}: Valid", path.display());
                    }
                    if o.verbose && !message.is_empty() {
                        println!("  {message}");
                    }
                }
                Some(Verdict::Invalid(message)) => {
                    all_valid = false;
                    let _ = std::io::stdout().flush();
                    // The same connection or credentials error for every file
                    // is printed once.
                    if message.starts_with("Error connecting to Jenkins") {
                        if printed.insert(message.clone()) {
                            eprintln!("✗ {}: {message}", path.display());
                        }
                    } else {
                        eprintln!("✗ {}: rejected by Jenkins", path.display());
                        for line in message.lines() {
                            eprintln!("  {line}");
                        }
                    }
                }
                None => all_valid = false,
            }
            index += 1;
        }
    });
    all_valid
}

/// --output-format json, sarif or github, or --diff: the report of every
/// file. `nothing`: --fail-on-warning with no file to check.
fn write_report(plan: &Plan, o: &Options, baselines: &mut Baselines, nothing: bool) -> ExitCode {
    let mode = o.mode();
    let mut unreadable = false;
    let mut flagged = nothing;
    let mut changed = false;
    let mut items = Vec::new();
    let mut checked = Vec::new();
    let mut libraries = Libraries::default();
    for job in plan.jobs.iter().filter(|j| j.skip.is_none()) {
        let path = &job.path;
        let name = path.to_string_lossy().into_owned();
        if o.diff {
            let src = match o.read(path) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("{name}: {e}");
                    unreadable = true;
                    continue;
                }
            };
            match fix(&src, libraries.of(path).as_deref(), &job.filter, mode) {
                Ok(f) => {
                    let diff = rules::fix::diff(&name, &src, &f.src);
                    changed |= !diff.is_empty();
                    print!("{diff}");
                }
                Err(d) => {
                    eprintln!("{name}:{}:{}: error: {}", d.pos.line, d.pos.col, d.message);
                    unreadable = true;
                }
            }
            continue;
        }
        let mut c = check_file(path, o, &job.filter, plan.settings[job.settings].steps.as_deref(), &mut libraries);
        let all = std::mem::take(&mut c.findings);
        let (new, known) = match baseline_of(baselines, plan, job) {
            Some(b) if c.analyzed => b.split(path, &c.text, all),
            _ => (all, Vec::new()),
        };
        c.findings = new;
        if let Some(e) = &c.unreadable {
            unreadable = true;
            if o.format == Format::Json {
                items.push(serde_json::to_value(UnreadableJson { file: &name, error: e }).unwrap_or_default());
            } else {
                eprintln!("{name}: {e}");
            }
            continue;
        }
        flagged |= c.fails(o);
        match o.format {
            Format::Json => items.push(serde_json::to_value(file_json(&name, &c.report, &c.findings, &c.fixed)).unwrap_or_default()),
            Format::Github => print!("{}", github_annotations(&name, &c.report, &c.findings)),
            _ => checked.push(SarifFile {
                path: name,
                findings: c.findings,
                baselined: known,
                diagnostics: c.report.diagnostics,
            }),
        }
    }
    match o.format {
        Format::Json => println!("{}", serde_json::Value::Array(items)),
        Format::Sarif => println!("{}", sarif(&checked)),
        Format::Full | Format::Concise | Format::Github => {}
    }
    if let Some(note) = fixed_note(baselines) {
        eprintln!("{note}");
    }
    let failed = if o.diff { changed } else { flagged && o.format != Format::Sarif };
    if unreadable || failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// "1 error, 3 warnings. ", to lead the summary: they are not findings.
fn tally(errors: usize, warnings: usize) -> String {
    let parts: Vec<String> = [(errors, "error"), (warnings, "warning")]
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, what)| format!("{n} {what}{}", if *n == 1 { "" } else { "s" }))
        .collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!("{}. ", parts.join(", "))
    }
}
