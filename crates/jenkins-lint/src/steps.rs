//! The steps a Jenkins has, read from a `jenkins-lint-steps` file, and the
//! checks of step names and parameters against them.
//!
//! The format is versioned: fields are only ever added, and a reader
//! ignores the fields it does not know.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::ast::{visit, Arg, Expr, Node, Stmt};
use crate::diag::{Diagnostic, Pos};

pub const FORMAT: &str = "jenkins-lint-steps";
pub const VERSION: u64 = 1;

/// A step name that is not in the steps file.
pub const UNKNOWN_STEP: &str = "unknown-step";
/// A parameter that the step does not take, or a required one left out.
pub const INVALID_PARAMETER: &str = "invalid-step-parameter";
/// The codes of errors and warnings, which `--ignore` and ignore comments name.
pub const CODES: &[&str] = &[
    UNKNOWN_STEP,
    INVALID_PARAMETER,
    crate::scripted::DECLARATIVE_IN_SCRIPTED,
    crate::noncps::STEP_IN_NONCPS,
    crate::placeholders::SINGLE_QUOTED_PLACEHOLDER,
    crate::quoted_variables::SINGLE_QUOTED_VARIABLE,
    crate::validate::UNKNOWN_AGENT_TYPE,
    crate::validate::MISSPELLED_NAME,
];

#[derive(Deserialize)]
struct File {
    version: Option<u64>,
    #[serde(default)]
    steps: Vec<StepJson>,
    #[serde(default)]
    globals: Vec<String>,
    /// Symbols of every plugin, which code can build as values: the bundled
    /// catalog has them, whatever the plugins.
    #[serde(default)]
    symbols: Vec<String>,
    /// The plugins each plugin needs: the bundled catalog has them.
    #[serde(default)]
    dependencies: HashMap<String, Vec<String>>,
}

#[derive(Deserialize)]
struct StepJson {
    name: String,
    plugin: Option<String>,
    #[serde(default)]
    aliases: Vec<String>,
    /// None: the parameters are not known, and are not checked.
    params: Option<serde_json::Map<String, serde_json::Value>>,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub required: bool,
    pub kind: Kind,
}

/// What a parameter takes, as far as the checks need it.
#[derive(Debug, Clone)]
pub enum Kind {
    String,
    Boolean,
    Integer,
    Number,
    Enum(Vec<String>),
    List,
    /// An object, with its parameters when the file has them.
    Object(Option<Vec<Param>>),
    /// One of several classes, named by symbols.
    Choice,
    Other,
}

/// The parameters of a `params` object, and the symbols of the choices in
/// them, at any depth.
fn params_of(m: &serde_json::Map<String, serde_json::Value>, symbols: &mut HashSet<String>) -> Vec<Param> {
    m.iter()
        .map(|(name, p)| Param {
            name: name.clone(),
            required: p.get("required").and_then(|r| r.as_bool()).unwrap_or(false),
            kind: kind_of(p, symbols),
        })
        .collect()
}

fn kind_of(p: &serde_json::Value, symbols: &mut HashSet<String>) -> Kind {
    let nested =
        |p: &serde_json::Value, symbols: &mut HashSet<String>| p.get("params").and_then(|x| x.as_object()).map(|m| params_of(m, symbols));
    match p.get("type").and_then(|t| t.as_str()) {
        Some("string") => Kind::String,
        Some("boolean") => Kind::Boolean,
        Some("integer") => Kind::Integer,
        Some("number") => Kind::Number,
        Some("enum") => Kind::Enum(
            p.get("values")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str())
                .map(String::from)
                .collect(),
        ),
        Some("object") => Kind::Object(nested(p, symbols)),
        Some("choice") => {
            for o in p.get("of").and_then(|o| o.as_array()).into_iter().flatten() {
                let names = o.get("aliases").and_then(|a| a.as_array()).into_iter().flatten();
                symbols.extend(
                    std::iter::once(o.get("name"))
                        .flatten()
                        .chain(names)
                        .filter_map(|n| n.as_str())
                        .map(String::from),
                );
                nested(o, symbols);
            }
            Kind::Choice
        }
        Some("list") => {
            if let Some(of) = p.get("of") {
                kind_of(of, symbols);
            }
            Kind::List
        }
        _ => Kind::Other,
    }
}

/// One step as a file has it. A step name can come from more than one
/// plugin: a call is fine when one of them takes it.
#[derive(Debug, Clone)]
pub struct Step {
    pub params: Option<Vec<Param>>,
    pub plugin: Option<String>,
}

/// The steps of one or more files.
#[derive(Debug, Default)]
pub struct Catalog {
    steps: HashMap<String, Vec<Step>>,
    globals: HashSet<String>,
    /// Names of the classes that parameters take, such as `scmGit`: code
    /// can build those as values, as in `def s = scmGit(...)`.
    symbols: HashSet<String>,
    /// Built from a plugins file and the bundled catalog: the latest
    /// version of each plugin is assumed, so every problem only warns.
    bundled: bool,
    /// False when some plugins are not in the bundled catalog: their steps
    /// are not known, so unknown steps are not reported.
    complete: bool,
    /// The steps of every plugin, as no plugins or steps file was given:
    /// a call that may be another step of the same name is let be.
    every: bool,
}

/// The steps of the latest version of each plugin, made by
/// scripts/steps_catalog.py and compressed by build.rs.
const BUNDLED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/steps.json.deflate"));

impl Catalog {
    /// Read steps files and merge them.
    pub fn load(paths: &[impl AsRef<Path>]) -> Result<Catalog, String> {
        let mut c = Catalog {
            complete: true,
            ..Catalog::default()
        };
        for path in paths {
            let path = path.as_ref();
            let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            c.add(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        Ok(c)
    }

    /// The steps of these plugins and of the plugins they need, from the
    /// bundled catalog, and the plugins it does not have.
    pub fn bundled(plugins: &[String]) -> (Catalog, Vec<String>) {
        let text = miniz_oxide::inflate::decompress_to_vec(BUNDLED).expect("the bundled catalog");
        let file = parse(std::str::from_utf8(&text).expect("the bundled catalog")).expect("the bundled catalog");
        // Plugins it does not have: only those of the file count, as a
        // dependency it lacks has no steps of its own.
        let mut missing: Vec<String> = plugins.iter().filter(|p| !file.dependencies.contains_key(*p)).cloned().collect();
        missing.sort();
        missing.dedup();
        let mut have: HashSet<&str> = HashSet::from(["core"]);
        let mut todo: Vec<&str> = plugins.iter().map(|p| p.as_str()).collect();
        while let Some(p) = todo.pop() {
            if let Some(deps) = file.dependencies.get(p) {
                if have.insert(p) {
                    todo.extend(deps.iter().map(|d| d.as_str()));
                }
            }
        }
        let have: HashSet<String> = have.into_iter().map(String::from).collect();
        let mut c = Catalog {
            bundled: true,
            complete: missing.is_empty(),
            ..Catalog::default()
        };
        c.add_file(File {
            steps: file
                .steps
                .into_iter()
                .filter(|s| s.plugin.as_ref().is_some_and(|p| have.contains(p)))
                .collect(),
            ..file
        });
        (c, missing)
    }

    /// The steps of every plugin in the bundled catalog, but deprecated
    /// ones: what is checked when no plugins or steps file is given.
    pub fn every() -> &'static Catalog {
        static EVERY: OnceLock<Catalog> = OnceLock::new();
        EVERY.get_or_init(|| {
            let text = miniz_oxide::inflate::decompress_to_vec(BUNDLED).expect("the bundled catalog");
            let file = parse(std::str::from_utf8(&text).expect("the bundled catalog")).expect("the bundled catalog");
            let mut c = Catalog {
                bundled: true,
                every: true,
                ..Catalog::default()
            };
            c.add_file(File {
                steps: file
                    .steps
                    .into_iter()
                    .filter(|s| !s.plugin.as_deref().is_some_and(crate::rules::plugin_health::deprecated))
                    .collect(),
                ..file
            });
            c
        })
    }

    /// Add the steps of one file's text.
    pub fn add(&mut self, text: &str) -> Result<(), String> {
        self.add_file(parse(text)?);
        Ok(())
    }

    fn add_file(&mut self, file: File) {
        for s in file.steps {
            let params = s.params.map(|m| params_of(&m, &mut self.symbols));
            let step = Step { params, plugin: s.plugin };
            for name in std::iter::once(s.name).chain(s.aliases) {
                self.steps.entry(name).or_default().push(step.clone());
            }
        }
        self.globals.extend(file.globals);
        self.symbols.extend(file.symbols);
    }

    pub fn get(&self, name: &str) -> Option<&[Step]> {
        self.steps.get(name).map(|v| v.as_slice())
    }

    /// A step or global, or with `value` a symbol: `def s = scmGit(...)`.
    pub(crate) fn knows(&self, name: &str, value: bool) -> bool {
        self.steps.contains_key(name) || self.globals.contains(name) || (value && self.symbols.contains(name))
    }

    /// The step name closest to a misspelled one, if any is close.
    fn nearest(&self, name: &str) -> Option<&str> {
        nearest(name, self.steps.keys().map(|k| k.as_str()), 2)
    }

    /// The step or symbol one edit from a misspelled name.
    pub(crate) fn nearest_name(&self, name: &str) -> Option<&str> {
        nearest(name, self.steps.keys().chain(&self.symbols).map(|k| k.as_str()), 1)
    }
}

/// The plugin names of a plugins.txt, as jenkins-plugin-cli and
/// install-plugins.sh read it: one `name[:version[:url]]` a line, with
/// `#` comments. Versions are not used. Err names the first line that is
/// not a plugin, such as one of a plugins.yaml.
pub fn plugin_names(text: &str) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    for (i, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let name = line.split(':').next().unwrap_or(line).trim();
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) {
            return Err(format!(
                "line {} is not a plugin: {line:?}. The file has one name[:version[:url]] a line",
                i + 1
            ));
        }
        names.push(name.to_string());
    }
    if names.is_empty() {
        return Err("no plugins in the file".into());
    }
    Ok(names)
}

/// Read the text of a steps file.
fn parse(text: &str) -> Result<File, String> {
    let head: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("not valid JSON: {e}"))?;
    if head.get("format").and_then(|f| f.as_str()) != Some(FORMAT) {
        return Err(format!("not a steps file: it needs \"format\": \"{FORMAT}\""));
    }
    let file: File = serde_json::from_value(head).map_err(|e| format!("not a valid steps file: {e}"))?;
    match file.version {
        Some(VERSION) => Ok(file),
        Some(v) => Err(format!("version {v} needs a newer jenkins-lint, which reads version {VERSION}")),
        None => Err("no \"version\"".into()),
    }
}

/// Edit distance, as Jenkins counts it for "did you mean".
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = if ca == *cb { prev } else { 1 + prev.min(row[j]).min(cur) };
            prev = cur;
        }
    }
    row[b.len()]
}

/// Edit distance for our own suggestions: two letters swapped, `corn` for
/// `cron`, are one edit.
fn typo_distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut before: Vec<usize> = Vec::new();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut row = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let same = a[i - 1] == b[j - 1];
            row[j] = (prev[j - 1] + usize::from(!same)).min(prev[j] + 1).min(row[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                row[j] = row[j].min(before[j - 2] + 1);
            }
        }
        before = std::mem::replace(&mut prev, row);
    }
    prev[b.len()]
}

/// The candidate nearest to `name`, within `max` edits; ties go to the
/// one with the closest letter case, then the first in sorted order.
pub(crate) fn nearest<'a>(name: &str, candidates: impl Iterator<Item = &'a str>, max: usize) -> Option<&'a str> {
    let mut all: Vec<&str> = candidates.collect();
    all.sort_unstable();
    all.into_iter()
        .map(|c| (typo_distance(&name.to_lowercase(), &c.to_lowercase()), typo_distance(name, c), c))
        .filter(|(d, ..)| *d <= max)
        .min_by_key(|(d, case, _)| (*d, *case))
        .map(|(.., c)| c)
}

/// Where a call is: what Jenkins makes of a problem there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Context {
    /// A step of a Declarative Pipeline, outside `script`: Jenkins checks
    /// its parameters when it compiles the file.
    Declarative,
    /// Scripted Pipeline code: Jenkins only warns at run time.
    Scripted,
}

/// What the file can call besides steps: its own methods and variables,
/// and Groovy's.
pub struct Scope {
    names: HashSet<String>,
    /// Steps of a shared library can be called: unknown names are not
    /// reported.
    library: bool,
}

const GROOVY: &[&str] = &[
    "println",
    "print",
    "printf",
    "sprintf",
    "evaluate",
    "getProperty",
    "setProperty",
    "invokeMethod",
    "getBinding",
    "setBinding",
    "run",
    "use",
    "with",
    "identity",
    "tap",
    "getClass",
    "super",
    "this",
];

impl Scope {
    /// `library`: the file is part of a shared library, or loads one.
    pub fn new(stmts: &[Stmt], library: bool) -> Scope {
        let mut names: HashSet<String> = GROOVY.iter().map(|s| s.to_string()).collect();
        visit(stmts, &mut |n| match n {
            Node::Stmt(Stmt::MethodDef { name, params, .. }) => {
                names.insert(name.clone());
                names.extend(params.iter().cloned());
            }
            Node::Stmt(Stmt::Decl { names: ns, .. }) => names.extend(ns.iter().cloned()),
            Node::Expr(Expr::Assign { target, .. }) => {
                if let Expr::Ident { name, .. } = target.as_ref() {
                    names.insert(name.clone());
                }
            }
            Node::Expr(Expr::Closure { params, .. }) => names.extend(params.iter().cloned()),
            _ => {}
        });
        // `library('x')` and Declarative `libraries { }` load a library.
        let library = library || stmts_call(stmts, "library") || stmts_call(stmts, "libraries");
        Scope { names, library }
    }
}

fn stmts_call(stmts: &[Stmt], name: &str) -> bool {
    let mut found = false;
    visit(stmts, &mut |n| {
        if let Node::Expr(Expr::Call { callee, .. }) = n {
            found |= callee.method_name() == Some(name);
        }
    });
    found
}

/// Check one step call: its name, and its arguments when the steps file
/// has its parameters.
#[allow(clippy::too_many_arguments)]
pub fn check_call(
    catalog: &Catalog,
    scope: &Scope,
    name: &str,
    args: &[Arg],
    pos: Pos,
    ctx: Context,
    value: bool,
    out: &mut Vec<Diagnostic>,
) {
    // Branch names are parameters of parallel.
    if scope.names.contains(name) || name == "parallel" {
        return;
    }
    let Some(steps) = catalog.get(name) else {
        if !scope.library && catalog.complete && !catalog.knows(name, value) {
            let mut message = match catalog.bundled {
                true => format!("Unknown step \"{name}\": no plugin in the plugins file has it"),
                false => format!("Unknown step \"{name}\": it is not in the steps file"),
            };
            if let Some(near) = catalog.nearest(name) {
                message = format!("{message}. Did you mean \"{near}\"?");
            }
            out.push(Diagnostic::warning(pos, message).code(UNKNOWN_STEP));
        }
        return;
    };
    // The problems of the closest match, or none if any of the steps
    // with this name takes the call.
    let mut best: Option<(&Step, Vec<(Pos, String)>)> = None;
    for step in steps {
        let Some(params) = &step.params else { return };
        let args: Vec<&Arg> = args.iter().collect();
        let problems = arguments(name, params, &args, pos, ctx, catalog.every);
        if problems.is_empty() {
            return;
        }
        if best.as_ref().is_none_or(|(_, b)| problems.len() < b.len()) {
            best = Some((step, problems));
        }
    }
    let Some((step, problems)) = best else { return };
    // In a shared library, a call that the step takes none of the
    // parameters of is likely the library's own step of the same name.
    let named = args.iter().filter(|a| matches!(a, Arg::Named { .. })).count();
    if catalog.every && scope.library && problems.len() >= named {
        return;
    }
    for (at, mut message) in problems {
        // The catalog has the latest version of each plugin: an older one
        // may differ, so this only warns.
        if catalog.bundled {
            match step.plugin.as_deref() {
                Some("core") | None => message.push_str(" (latest Jenkins)"),
                Some(plugin) => message.push_str(&format!(" (latest {plugin} plugin)")),
            }
        }
        let d = match ctx {
            Context::Declarative if !catalog.bundled => Diagnostic::error(at, message),
            _ => Diagnostic::warning(at, message),
        };
        out.push(d.code(INVALID_PARAMETER));
    }
}

/// What is wrong with the arguments of a call to a step with these
/// parameters, in the words of Jenkins's Declarative validator. Calls
/// whose arguments are only known at run time, such as a map in a
/// variable, have nothing wrong. Literal values are checked against the
/// parameter types in Declarative code, where Jenkins rejects a mismatch
/// when it compiles the file. Scripted code is only checked for
/// parameters the step does not take: Jenkins fills in the rest at run
/// time. `lenient`, when the plugins are not known: parameter names and
/// literal types are checked, but not which parameters are required.
fn arguments(name: &str, params: &[Param], args: &[&Arg], pos: Pos, ctx: Context, lenient: bool) -> Vec<(Pos, String)> {
    let mut args = args.to_vec();
    // The block of a block step.
    if let Some(Arg::Pos(Expr::Closure { .. })) = args.last() {
        args.pop();
    }
    let named: Vec<(&str, &Expr, Pos)> = args
        .iter()
        .filter_map(|a| match a {
            Arg::Named { key, value, pos } => Some((key.as_str(), value, *pos)),
            _ => None,
        })
        .collect();
    let positional = args.len() - named.len();
    if ctx == Context::Scripted && positional > 0 {
        return Vec::new();
    }
    if lenient && positional > 0 {
        // A single positional argument is the sole required parameter:
        // its literal type can be checked without knowing the plugins.
        // Anything else may be a parameter of another step of this name.
        if positional == 1 && named.is_empty() {
            if let Arg::Pos(value) = args[0] {
                let required: Vec<&Param> = params.iter().filter(|p| p.required).collect();
                if let [sole] = required[..] {
                    return type_problem(name, value, sole, false).into_iter().collect();
                }
            }
        }
        return Vec::new();
    }
    if positional > 1 || (positional == 1 && !named.is_empty()) {
        return vec![(pos, format!("Arguments to \"{name}\" must be explicitly named."))];
    }
    if positional == 1 {
        let required: Vec<&Param> = params.iter().filter(|p| p.required).collect();
        return match args[0] {
            Arg::Pos(Expr::Map { .. }) => Vec::new(),
            Arg::Pos(value) if required.len() == 1 => type_problem(name, value, required[0], false).into_iter().collect(),
            _ => vec![(
                pos,
                "Step does not take a single required parameter - use named parameters instead".into(),
            )],
        };
    }
    if named.iter().any(|(k, _, _)| *k == "$class" || *k == "*") {
        return Vec::new();
    }
    // `withDockerRegistry(url: 'u', credentialsId: 'c')`: Jenkins takes the
    // parameters of the sole required object, which is not named.
    let required: Vec<&Param> = params.iter().filter(|p| p.required).collect();
    let mut params = params;
    if let [sole] = required[..] {
        if !named.is_empty() && !named.iter().any(|(k, _, _)| *k == sole.name) {
            match &sole.kind {
                Kind::Object(Some(nested)) if !nested.is_empty() && ctx == Context::Declarative => params = nested,
                Kind::Object(_) | Kind::Choice => return Vec::new(),
                _ => {}
            }
        }
    }
    let mut problems = Vec::new();
    for (key, value, at) in &named {
        if let Some(param) = params.iter().find(|p| p.name == *key) {
            if ctx == Context::Declarative {
                problems.extend(type_problem(name, value, param, true));
            }
            continue;
        }
        // As Jenkins, which says `did you mean "null"` when there are none.
        // Scripted code and unknown plugins are ours to word: only a close
        // name is suggested.
        let near = nearest_param(key, params).filter(|(d, _)| (ctx == Context::Declarative && !lenient) || *d <= 2);
        let message = match near {
            Some((_, near)) => format!("Invalid parameter \"{key}\", did you mean \"{near}\"?"),
            None if params.is_empty() => format!("Invalid parameter \"{key}\": \"{name}\" takes no parameters"),
            None => format!("Invalid parameter \"{key}\""),
        };
        problems.push((*at, message));
    }
    // Jenkins reports missing parameters only when the others are right.
    if !problems.is_empty() || ctx == Context::Scripted || lenient {
        return problems;
    }
    for p in params.iter().filter(|p| p.required) {
        if !named.iter().any(|(k, _, _)| *k == p.name) {
            problems.push((pos, format!("Missing required parameter: \"{}\"", p.name)));
        }
    }
    problems
}

/// The parameters of a built-in `when` condition: the name, whether it is
/// required, whether it takes a string. In Jenkins's order, which decides
/// the name it suggests: required ones, then the others by name.
fn when_params(condition: &str) -> Option<&'static [(&'static str, bool, bool)]> {
    Some(match condition {
        "branch" | "tag" => &[("pattern", true, true), ("comparator", false, true)],
        "buildingTag" => &[("comparator", false, true)],
        "changeRequest" => &[
            ("author", false, true),
            ("authorDisplayName", false, true),
            ("authorEmail", false, true),
            ("branch", false, true),
            ("comparator", false, true),
            ("fork", false, true),
            ("id", false, true),
            ("target", false, true),
            ("title", false, true),
            ("url", false, true),
        ],
        "changelog" => &[("pattern", true, true)],
        "changeset" => &[
            ("pattern", true, true),
            ("caseSensitive", false, false),
            ("comparator", false, true),
        ],
        "environment" => &[("name", true, true), ("value", true, true), ("ignoreCase", false, false)],
        "equals" => &[("expected", true, false), ("actual", true, false)],
        "isRestartedRun" => &[],
        "triggeredBy" => &[("cause", true, true), ("detail", false, true)],
        _ => return None,
    })
}

/// What is wrong with the arguments of a built-in `when` condition, in
/// Jenkins's words. Nothing for a condition that takes a block.
pub fn when_arguments(condition: &str, args: &[&Arg], pos: Pos) -> Vec<(Pos, String)> {
    let Some(params) = when_params(condition) else {
        return Vec::new();
    };
    let params: Vec<Param> = params
        .iter()
        .map(|&(name, required, string)| Param {
            name: name.into(),
            required,
            kind: if string { Kind::String } else { Kind::Other },
        })
        .collect();
    arguments(condition, &params, args, pos, Context::Declarative, false)
}

/// A constant, the only kind of value whose type Jenkins checks: it
/// leaves lists, maps, GStrings and anything computed to run time.
enum Literal<'a> {
    String(&'a str),
    Number(&'a str),
    Boolean(&'a str),
}

fn literal(e: &Expr) -> Option<Literal<'_>> {
    match e {
        Expr::Str { value, interp: false, .. } => Some(Literal::String(value)),
        // Jenkins takes 1.5 or 10L for a string, so only whole numbers count.
        Expr::Num { text, .. } if text.bytes().all(|b| b.is_ascii_digit()) => Some(Literal::Number(text)),
        Expr::Ident { name, .. } if name == "true" || name == "false" => Some(Literal::Boolean(name)),
        _ => None,
    }
}

/// Steps whose number is an `int`, which the catalog does not tell from
/// an Integer: Jenkins rejects `'5'` for these only.
const INT_STEPS: &[&str] = &["retry", "sleep", "timeout"];

/// What is wrong with a literal value for this parameter, if anything.
/// Only a mismatch Jenkins rejects is reported: a boolean parameter
/// takes a string, an integer takes 1.5, and a value Groovy computes
/// could be anything. `named`: say which parameter it is.
fn type_problem(step: &str, value: &Expr, param: &Param, named: bool) -> Option<(Pos, String)> {
    let literal = literal(value)?;
    // Jenkins takes a one-character string for an Integer, a long or a double.
    if matches!((&param.kind, &literal), (Kind::Integer | Kind::Number, Literal::String(s)) if s.chars().count() == 1)
        && !INT_STEPS.contains(&step)
    {
        return None;
    }
    let (expected, ok) = match &param.kind {
        Kind::String => ("class java.lang.String", matches!(literal, Literal::String(_))),
        Kind::Integer => ("int", matches!(literal, Literal::Number(_))),
        Kind::Number => ("number", matches!(literal, Literal::Number(_))),
        Kind::List => ("interface java.util.List", false),
        Kind::Enum(values) => {
            if matches!(literal, Literal::String(got) if values.iter().any(|v| v == got)) {
                return None;
            }
            let expected = format!("one of [{}]", values.join(", "));
            return Some((value.pos(), expecting(&expected, param, named, &literal)));
        }
        // Jenkins converts these, or the catalog does not say enough.
        Kind::Boolean | Kind::Object(_) | Kind::Choice | Kind::Other => return None,
    };
    (!ok).then(|| (value.pos(), expecting(expected, param, named, &literal)))
}

fn expecting(expected: &str, param: &Param, named: bool, literal: &Literal) -> String {
    let (got, class) = match literal {
        Literal::String(text) => (*text, "class java.lang.String"),
        Literal::Number(text) => (*text, "class java.lang.Integer"),
        Literal::Boolean(text) => (*text, "class java.lang.Boolean"),
    };
    match named {
        true => format!(
            "Expecting \"{expected}\" for parameter \"{}\" but got \"{got}\" of type {class} instead",
            param.name
        ),
        false => format!("Expecting \"{expected}\" but got \"{got}\" of type {class} instead"),
    }
}

/// The nearest parameter, as Jenkins picks it: the first one with the
/// smallest edit distance.
fn nearest_param<'a>(key: &str, params: &'a [Param]) -> Option<(usize, &'a str)> {
    let mut best: Option<(usize, &str)> = None;
    for p in params {
        let d = distance(key, &p.name);
        if best.is_none_or(|(b, _)| d < b) {
            best = Some((d, &p.name));
        }
    }
    best
}

/// Check every step call in Scripted code: statements, and the values of
/// declarations and assignments. Calls in the arguments of other calls
/// are left out: those are symbols, such as `string(...)` in
/// `withCredentials([string(...)])`. `pipeline { }` blocks are left to the
/// Declarative checks.
pub fn check_scripted(catalog: &Catalog, scope: &Scope, stmts: &[Stmt], out: &mut Vec<Diagnostic>) {
    scripted_block(catalog, scope, stmts, false, out);
}

/// `returns`: the block is a closure or method, whose last statement is
/// its value.
fn scripted_block(catalog: &Catalog, scope: &Scope, stmts: &[Stmt], returns: bool, out: &mut Vec<Diagnostic>) {
    for (i, s) in stmts.iter().enumerate() {
        match s {
            Stmt::Expr(e) => scripted_expr(catalog, scope, e, returns && i + 1 == stmts.len(), out),
            Stmt::Decl { value: Some(e), .. } => scripted_expr(catalog, scope, e, true, out),
            Stmt::Decl { .. } | Stmt::Class { .. } | Stmt::Other { .. } => {}
            Stmt::MethodDef { body, .. } => scripted_block(catalog, scope, body, true, out),
            Stmt::Control { bodies, .. } => bodies.iter().for_each(|b| scripted_block(catalog, scope, b, false, out)),
        }
    }
}

/// `value`: the result is used, so a symbol is fine, unless the call has
/// a block, as `environment { }` has.
fn scripted_expr(catalog: &Catalog, scope: &Scope, e: &Expr, value: bool, out: &mut Vec<Diagnostic>) {
    match e {
        Expr::Assign { value: v, .. } => scripted_expr(catalog, scope, v, true, out),
        Expr::Call { callee, args, pos, .. } => {
            let Some(name) = callee.method_name() else {
                // `obj.method { ... }`: only the blocks.
                closures(catalog, scope, args, out);
                return;
            };
            if name == "pipeline" {
                return;
            }
            let block = matches!(args.last(), Some(Arg::Pos(Expr::Closure { .. })));
            check_call(catalog, scope, name, args, *pos, Context::Scripted, value && !block, out);
            closures(catalog, scope, args, out);
        }
        _ => {}
    }
}

/// The closures passed to a call, as blocks or as named values such as
/// the branches of `parallel`, and those in a map or list argument.
fn closures(catalog: &Catalog, scope: &Scope, args: &[Arg], out: &mut Vec<Diagnostic>) {
    fn walk(catalog: &Catalog, scope: &Scope, e: &Expr, out: &mut Vec<Diagnostic>) {
        match e {
            Expr::Closure { body, .. } => scripted_block(catalog, scope, body, true, out),
            Expr::Map { entries, .. } => entries.iter().for_each(|(_, v)| walk(catalog, scope, v, out)),
            _ => {}
        }
    }
    for a in args {
        match a {
            Arg::Pos(v) | Arg::Named { value: v, .. } => walk(catalog, scope, v, out),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances() {
        assert_eq!(distance("testResultz", "testResults"), 1);
        assert_eq!(distance("", "ab"), 2);
        assert_eq!(nearest("shh", ["sh", "bat"].into_iter(), 2), Some("sh"));
        assert_eq!(nearest("zzzz", ["sh", "bat"].into_iter(), 2), None);
        assert_eq!(nearest("corn", ["cron"].into_iter(), 1), Some("cron"));
        assert_eq!(nearest("gitlabs", ["gitLab", "gitlab"].into_iter(), 1), Some("gitlab"));
        assert_eq!(distance("corn", "cron"), 2);
    }

    #[test]
    fn file_format() {
        let mut c = Catalog::default();
        assert!(c.add("{}").unwrap_err().contains("not a steps file"));
        assert!(c
            .add(r#"{"format": "jenkins-lint-steps", "version": 2}"#)
            .unwrap_err()
            .contains("newer jenkins-lint"));
        // Unknown fields are fine, and a step needs only its name.
        c.add(r#"{"format": "jenkins-lint-steps", "version": 1, "new": 1, "steps": [{"name": "buildPlugin", "new": true}]}"#)
            .unwrap();
        assert!(c.get("buildPlugin").unwrap()[0].params.is_none());
    }

    #[test]
    fn plugins_files() {
        let text = "# a comment\n\ngit:5.7.0\n  junit:latest # trailing\nmy-plugin:1.0:https://example.com/x.hpi\n";
        assert_eq!(plugin_names(text).unwrap(), ["git", "junit", "my-plugin"]);
        // A byte order mark, as Windows editors write, and CRLF.
        assert_eq!(plugin_names("\u{feff}git\r\njunit\r\n").unwrap(), ["git", "junit"]);
        // A plugins.yaml or a steps file is not a plugins.txt.
        let err = plugin_names("plugins:\n  - artifactId: git\n").unwrap_err();
        assert!(err.starts_with("line 2 is not a plugin"), "{err}");
        assert!(plugin_names("{\"format\": 1}").is_err());
        assert_eq!(plugin_names("# none\n\n").unwrap_err(), "no plugins in the file");
    }

    #[test]
    fn bundled_catalog() {
        // A plugin brings the plugins it needs, and core is always there.
        let (c, missing) = Catalog::bundled(&["workflow-aggregator".into(), "no-such-plugin".into()]);
        assert_eq!(missing, ["no-such-plugin"]);
        assert!(c.bundled && !c.complete);
        for step in ["sh", "node", "stage", "archiveArtifacts", "input", "build"] {
            assert!(c.get(step).is_some(), "{step}");
        }
        assert!(c.get("junit").is_none());
        let (c, missing) = Catalog::bundled(&["junit".into()]);
        assert!(missing.is_empty() && c.complete);
        assert!(c.get("junit").is_some() && c.get("sh").is_none());
        // Steps whose arguments are free-form have no parameters.
        let (c, _) = Catalog::bundled(&["workflow-cps".into()]);
        assert!(c.get("parallel").unwrap()[0].params.is_none());
    }

    #[test]
    fn every_plugin() {
        let warnings = |src: &str, library: bool| -> Vec<String> {
            crate::check::lint_with(src, Some(Catalog::every()), library)
                .diagnostics
                .into_iter()
                .map(|d| format!("{}:{}: {}: {}", d.pos.line, d.pos.col, d.severity, d.message))
                .collect()
        };
        let pipeline = |steps: &str| format!("pipeline {{\n  agent any\n  stages {{ stage('a') {{ steps {{\n{steps}\n  }} }} }}\n}}\n");
        // Parameters only warn, and only a close name is suggested.
        let src = pipeline("    junit testResultz: 'x'\n    sh script: 'make', failOnError: true");
        assert_eq!(
            warnings(&src, false),
            [
                "4:11: warning: Invalid parameter \"testResultz\", did you mean \"testResults\"? (latest junit plugin)",
                "5:24: warning: Invalid parameter \"failOnError\" (latest workflow-durable-task-step plugin)",
            ]
        );
        // Not checked: step names, required parameters and positional ones.
        let src = pipeline("    archiveArtifact 'a'\n    junit allowEmptyResults: true\n    slackSend 'hi'");
        assert_eq!(warnings(&src, false), Vec::<String>::new());
        // In a library, a call that the step takes none of the parameters
        // of is the library's own step; one with a known parameter is not.
        let src = "def call() {\n  junit pattern: 'x'\n  archiveArtifacts artifacts: 'a', allowEmpty: true\n}\n";
        let found = warnings(src, true);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("3:36: warning: Invalid parameter \"allowEmpty\""), "{found:?}");
        assert_eq!(warnings(src, false).len(), 2);
        // The steps of deprecated plugins are left to deprecated-plugin.
        let (c, _) = Catalog::bundled(&["openshift-pipeline".into()]);
        assert!(c.get("openshiftTag").is_some() && Catalog::every().get("openshiftTag").is_none());
        assert!(Catalog::every().get("sh").is_some());
    }
}
