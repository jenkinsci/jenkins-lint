//! Where values go: the dataflow that the rules about steps read.
//!
//! The walker follows the values the rules care about, secrets and input
//! from outside the pipeline, through a file: into local variables,
//! environment variables and strings, and into the steps that receive
//! them. Each time one reaches a step, it records a flow, and each rule
//! decides which flows are findings.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::fix::Script;
use super::script_injection::{self, Input};
use super::secret_interpolation::{self, Kind};
use crate::ast::{visit, Arg, Expr, Node, Stmt, StrPart};
use crate::diag::{Pos, Span};
use crate::library::{File, Library};
use crate::shell;

/// Steps that run their argument as a script.
pub const SHELL_STEPS: &[&str] = &["sh", "bat", "powershell", "pwsh"];

/// What a value is, for the rules.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Label {
    /// From `withCredentials` or `credentials()`.
    Secret(Kind),
    /// From outside the pipeline: a pull request, a build parameter.
    Input(&'static Input),
}

/// How a value gets into a step's argument.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum How {
    /// A GString placeholder: `"... ${X} ..."`.
    Interpolated,
    /// Joined with `+`: `'... ' + X`.
    Joined,
    /// The whole argument: `sh X`.
    Whole,
    /// An argument of `String.format`, `'%s'.format(X)` or `.concat(X)`.
    Formatted,
}

/// A labeled value that ends up in a step's argument.
#[derive(Debug, Clone, PartialEq)]
pub struct Use {
    /// The variable it comes from: `PASS`, `CHANGE_TITLE`, `params.VERSION`.
    pub name: String,
    pub label: Label,
    /// Where it enters the argument: a placeholder, or the name itself.
    pub span: Span,
    pub how: How,
    /// The variable it went through: `cmd` in `def cmd = "...$PASS..."`.
    pub via: Option<String>,
    /// That variable is an environment variable.
    pub via_env: bool,
    /// Passed through something that makes it safe in a shell, such as
    /// `toInteger()` or `URLEncoder.encode`. A secret is still a secret.
    pub escaped: bool,
    /// Where it was read, when that is not where it enters the argument:
    /// `${PASS}` in `def cmd = "...${PASS}..."`, when the argument is `cmd`.
    pub origin: Option<Span>,
    /// How it is passed to a library step, once the walk is in one.
    pub entry: Option<Box<Entry>>,
}

/// An argument of a call into a library: `span`, `via` and `origin` of the
/// value, in the file that calls it.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub span: Span,
    pub via: Option<String>,
    pub origin: Option<Span>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sink {
    /// A script, or a command line that a step runs in a shell.
    Script,
    /// A string argument of any other step.
    Argument,
}

/// A labeled value that reaches a step.
#[derive(Debug, Clone)]
pub struct Flow {
    pub sink: Sink,
    /// The step: `sh`, `echo`, `docker.build`.
    pub step: String,
    pub value: Use,
    /// Where the statement it is in starts.
    pub stmt_line: usize,
    /// The script literal it is in, when that literal is the step's
    /// argument itself: an index into the walk's scripts.
    pub script: Option<usize>,
    /// Where the step is, when a library step runs it: `vars/deploy.groovy:2`.
    /// The value's span is then the argument of the call into the library.
    pub library: Option<String>,
}

/// Whether a shell can read `$name`: letters, digits and `_`, not starting with a digit.
pub fn is_shell_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with(|c: char| c.is_ascii_digit()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// What to add to the advice to read `var` in the script, when the value
/// it replaces is in the shell's single quotes.
pub fn in_single_quotes(f: &Flow, scripts: &[Script], var: &str) -> String {
    let at = f.value.span.start;
    let quoted = f
        .script
        .is_some_and(|i| scripts[i].single_quoted.iter().any(|s| s.start <= at && at < s.end));
    if !quoted {
        return String::new();
    }
    format!(" The script has it in single quotes, where the shell does not expand ${var}: use double quotes there.")
}

/// What a step runs: its script, or the command line it runs in a shell.
pub fn target(step: &str) -> String {
    match step {
        "docker.build" | "run" | "withRun" => format!("the command line that {step} runs in a shell"),
        _ => format!("the {step} script"),
    }
}

/// How a value gets into what a step runs, for messages.
pub fn how_it_gets_there(f: &Flow) -> String {
    let (u, step) = (&f.value, f.step.as_str());
    let target = target(step);
    // A shell step's argument is its script; Docker's join a command line.
    let (is, becomes) = if SHELL_STEPS.contains(&step) {
        ("is", "becomes")
    } else {
        ("goes into", "goes into")
    };
    let how = match (&u.via, u.how) {
        // A call of a method of the file: `title()`.
        (Some(call), how) if call.ends_with(')') => {
            let what = format!("what {call} returns");
            match how {
                How::Whole => format!("{what} {is} {target}"),
                How::Joined => format!("+ joins {what} into {target}"),
                How::Interpolated => format!("Groovy interpolates {what} into {target}"),
                How::Formatted => format!("format or concat puts {what} into {target}"),
            }
        }
        (Some(var), How::Whole) => format!("Groovy puts it into {var}, which {becomes} {target}"),
        (Some(var), How::Joined) => format!("Groovy puts it into {var}, which + joins into {target}"),
        (Some(var), How::Interpolated) => format!("Groovy puts it into {var} and interpolates that into {target}"),
        (Some(var), How::Formatted) => format!("Groovy puts it into {var}, which format or concat puts into {target}"),
        (None, How::Whole) => format!("it {is} {target}"),
        (None, How::Joined) => format!("+ joins it into {target}"),
        (None, How::Interpolated) => format!("Groovy interpolates it into {target}"),
        (None, How::Formatted) => format!("format or concat puts it into {target}"),
    };
    format!("{}{how}", in_library(f))
}

/// `in vars/deploy.groovy:2, `, when a library step runs the step.
pub fn in_library(f: &Flow) -> String {
    f.library.as_ref().map(|at| format!("in {at}, ")).unwrap_or_default()
}

/// Every flow in a file, in the order the walk meets them, and the script
/// literals passed straight to shell steps. `library` has the steps that the
/// file can call.
pub fn flows(stmts: &[Stmt], library: Option<&Library>) -> (Vec<Flow>, Vec<Script>) {
    let sources = script_injection::sources(stmts);
    let root = sources
        .names
        .into_iter()
        .map(|(name, input)| (name, Binding::source(Label::Input(input))))
        .collect();
    let mut w = Walker {
        scopes: vec![root],
        prefixes: sources.prefixes,
        images: docker_images(stmts),
        pipelines: pipelines(stmts),
        objects: objects(stmts),
        checked_out: has_default_declarative_checkout(stmts),
        helpers: methods(stmts),
        assigned: assigned(stmts),
        library,
        inside: None,
        calling: Vec::new(),
        closures: 0,
        returns: Vec::new(),
        results: HashMap::new(),
        shared: 1,
        jumps: Jumps::default(),
        live: true,
        flows: Vec::new(),
        scripts: Vec::new(),
    };
    w.block(stmts);
    // A call into the library is reported once for each value it passes, for
    // the worst place that value reaches.
    let (mut passed, own): (Vec<Flow>, Vec<Flow>) = w.flows.into_iter().partition(|f| f.library.is_some());
    passed.sort_by_key(|f| (f.sink != Sink::Script, f.value.escaped));
    let mut reported: Vec<(String, Span)> = Vec::new();
    passed.retain(|f| {
        let key = (f.value.name.clone(), f.value.span);
        let new = !reported.contains(&key);
        reported.push(key);
        new
    });
    let said = |f: &Flow| f.sink == Sink::Argument && passed.iter().any(|p| p.value.name == f.value.name && p.value.span == f.value.span);
    let mut flows: Vec<Flow> = own.into_iter().filter(|f| !said(f)).collect();
    // A helper's body is walked again for each call that passes it a value,
    // so the same flow can be met more than once.
    let mut seen = Vec::new();
    flows.retain(|f| {
        // One build parameter, as `params.X` and as the variable `X`.
        let name = f.value.name.strip_prefix("params.").unwrap_or(&f.value.name);
        let secret = matches!(f.value.label, Label::Secret(_));
        let key = (f.sink, f.step.clone(), name.to_string(), secret, f.value.span);
        let new = !seen.contains(&key);
        seen.push(key);
        new
    });
    flows.extend(passed);
    (flows, w.scripts)
}

/// A method or a closure of the file, which the walk follows its
/// arguments into.
#[derive(Clone, Copy)]
struct Helper<'a> {
    params: &'a [String],
    /// Which of them have a default value.
    defaults: &'a [bool],
    body: &'a [Stmt],
    /// A method sees only the build's variables; a closure, the ones
    /// around it.
    method: bool,
}

/// The methods a file defines: Groovy can call them before their
/// definition.
fn methods(stmts: &[Stmt]) -> HashMap<String, Vec<Helper<'_>>> {
    let mut out: HashMap<String, Vec<Helper>> = HashMap::new();
    for s in stmts {
        if let Stmt::MethodDef {
            name,
            params,
            defaults,
            body,
            ..
        } = s
        {
            let helper = Helper {
                params,
                defaults,
                body,
                method: true,
            };
            out.entry(name.clone()).or_default().push(helper);
        }
    }
    out
}

/// Names a file gives a value: `deploy` in `deploy = load 'deploy.groovy'`.
/// A call of one is not a library step.
fn assigned(stmts: &[Stmt]) -> HashSet<&str> {
    let mut out = HashSet::new();
    visit(stmts, &mut |node| match node {
        Node::Stmt(Stmt::Decl { names, .. }) => out.extend(names.iter().map(String::as_str)),
        Node::Expr(Expr::Assign { target, .. }) => {
            if let Expr::Ident { name, .. } = target.as_ref() {
                out.insert(name);
            }
        }
        _ => {}
    });
    out
}

/// The method a call runs: the one that takes that many arguments, or the
/// only one, which may have default values. The second result is whether
/// several take that many.
fn pick<'a>(helpers: &[Helper<'a>], args: &[Arg]) -> Option<(Helper<'a>, bool)> {
    let named = args.iter().any(|a| matches!(a, Arg::Named { .. }));
    let count = args.iter().filter(|a| matches!(a, Arg::Pos(_))).count() + usize::from(named);
    // A closure without parameters takes one, `it`.
    let arity = |h: &Helper| if h.params.is_empty() && !h.method { 1 } else { h.params.len() };
    let mut fit = helpers.iter().filter(|h| arity(h) == count);
    match (fit.next(), helpers) {
        (Some(h), _) => Some((*h, fit.next().is_some())),
        (None, [h]) if arity(h) > count => Some((*h, false)),
        _ => None,
    }
}

/// How deep the walk follows calls into helpers.
const MAX_CALL_DEPTH: usize = 4;

/// What a name refers to.
#[derive(Debug, Clone, PartialEq)]
enum Binding {
    /// A source: `PASS` in `withCredentials`, `CHANGE_TITLE`. With what one
    /// way through the code sets the variable to instead, and whether that
    /// sets only Groovy's variable, not the environment's.
    Source(Label, Vec<Use>, bool),
    /// A variable that holds these values, maybe none: a local variable,
    /// or an environment variable (`true`) set from them.
    Holds(Vec<Use>, bool),
    /// A Map: what each key holds, and under `""` what any key may hold.
    Map(BTreeMap<String, Vec<Use>>),
}

impl Binding {
    fn source(label: Label) -> Binding {
        Binding::Source(label, Vec::new(), false)
    }
}

/// The variables in scope, innermost last.
type Scopes = Vec<HashMap<String, Binding>>;

/// What the variables hold where the code leaves a block early.
#[derive(Default)]
struct Jumps {
    /// To the end of the closure or method.
    returned: Option<Scopes>,
    /// To the end of the loop or `switch`.
    broke: Option<Scopes>,
    /// To a `catch`, or out of the build.
    threw: Option<Scopes>,
}

impl Jumps {
    fn or(self, other: Jumps) -> Jumps {
        Jumps {
            returned: merge(self.returned, other.returned),
            broke: merge(self.broke, other.broke),
            threw: merge(self.threw, other.threw),
        }
    }
}

fn merge(a: Option<Scopes>, b: Option<Scopes>) -> Option<Scopes> {
    match (a, b) {
        (Some(a), Some(b)) => Some(either(a, b)),
        (a, b) => a.or(b),
    }
}

/// What the variables hold after one of two ways through the code.
fn either(mut a: Scopes, b: Scopes) -> Scopes {
    for (a, b) in a.iter_mut().zip(b) {
        for (name, y) in b {
            match a.get_mut(&name) {
                None => {
                    a.insert(name, y);
                }
                Some(x) if *x == y => {}
                Some(x) => match (x, y) {
                    (Binding::Source(_, x, changed), y) => {
                        *changed |= changes(&y);
                        join(x, set(y));
                    }
                    (x, Binding::Source(label, mut y, changed)) => {
                        let old = std::mem::replace(x, Binding::source(label));
                        let changed = changed || changes(&old);
                        join(&mut y, set(old));
                        *x = Binding::Source(label, y, changed);
                    }
                    (Binding::Map(x), Binding::Map(y)) => {
                        for (k, held) in y {
                            join(x.entry(k).or_default(), held);
                        }
                    }
                    (Binding::Holds(x, _), Binding::Holds(y, _)) => join(x, y),
                    (Binding::Map(x), Binding::Holds(y, _)) => {
                        if !y.is_empty() {
                            join(x.entry(String::new()).or_default(), y);
                        }
                    }
                    (x @ Binding::Holds(..), Binding::Map(mut y)) => {
                        let old = set(std::mem::replace(x, Binding::Map(BTreeMap::new())));
                        if !old.is_empty() {
                            join(y.entry(String::new()).or_default(), old);
                        }
                        *x = Binding::Map(y);
                    }
                },
            }
        }
    }
    a
}

/// Whether a source's variable set to this differs from the environment's.
fn changes(b: &Binding) -> bool {
    match b {
        Binding::Source(_, _, changed) => *changed,
        Binding::Holds(_, env) => !env,
        Binding::Map(_) => true,
    }
}

/// `scopes` after a `finally` that turned `before` into `after`.
fn apply(scopes: &mut Scopes, before: &Scopes, after: &Scopes) {
    for (scope, (before, after)) in scopes.iter_mut().zip(before.iter().zip(after)) {
        for (name, binding) in after {
            if before.get(name) != Some(binding) {
                scope.insert(name.clone(), binding.clone());
            }
        }
    }
}

/// The values that a variable was set to.
fn set(b: Binding) -> Vec<Use> {
    match b {
        Binding::Source(_, held, _) => held,
        Binding::Holds(held, env) => held.into_iter().map(|u| Use { via_env: env, ..u }).collect(),
        Binding::Map(keys) => keys.into_values().flatten().collect(),
    }
}

/// One value can come by several ways, so where it was read tells it apart.
fn join(a: &mut Vec<Use>, b: Vec<Use>) {
    let key = |u: &Use| (u.name.clone(), u.origin.unwrap_or(u.span).start, u.escaped);
    let mut have: HashSet<(String, Pos, bool)> = a.iter().map(key).collect();
    a.extend(b.into_iter().filter(|u| have.insert(key(u))));
}

struct Walker<'a> {
    /// Names in scope, innermost last; the first holds the inputs every
    /// build can read.
    scopes: Scopes,
    /// How many of the outermost scopes a method sees: the build's, and in a
    /// class its fields.
    shared: usize,
    /// Where the code left the blocks that the walk is in.
    jumps: Jumps,
    /// Whether the walk is at code that can run: not after a `return`.
    live: bool,
    /// Sources known by the start of their name: `pr_` for the variables
    /// that the Generic Webhook Trigger makes from a JSON object `pr`.
    prefixes: Vec<(String, &'static Input)>,
    /// Variables that hold a Docker image: `def img = docker.image(...)`.
    images: HashSet<String>,
    /// Names like `script` and `context` that the file uses as the pipeline.
    pipelines: HashSet<&'a str>,
    /// Variables set to a new object, with its class: `def h = new Helper()`.
    objects: HashMap<&'a str, &'a str>,
    /// Whether the workspace holds checked-out source (`checkout scm` or a
    /// declarative `pipeline` without `skipDefaultCheckout`).
    checked_out: bool,
    /// Methods and closures of the file, by name.
    helpers: HashMap<String, Vec<Helper<'a>>>,
    /// Names the file gives a value.
    assigned: HashSet<&'a str>,
    /// The library steps the file can call.
    library: Option<&'a Library>,
    /// The library step whose file the walk is in.
    inside: Option<Inside<'a>>,
    /// The helpers whose bodies the walk is in, for a call into them, each
    /// with the library step it is a method of.
    calling: Vec<(Option<&'a str>, String)>,
    /// How many closures and methods the walk is in.
    closures: usize,
    /// For each helper in `calling`: that count in its body, its last
    /// statement, and what it returns so far.
    returns: Vec<(usize, Option<&'a Stmt>, Vec<Use>)>,
    /// What the helper called at a place returned, by file, line and column.
    results: HashMap<(Option<&'a str>, usize, usize), Vec<Use>>,
    flows: Vec<Flow>,
    scripts: Vec<Script>,
}

#[derive(Clone, Copy)]
struct Inside<'a> {
    /// The library file: `vars/deploy.groovy`.
    file: &'a str,
    /// Where the statement that calls into the library starts.
    line: usize,
}

impl<'a> Walker<'a> {
    fn block(&mut self, stmts: &'a [Stmt]) {
        self.scopes.push(HashMap::new());
        self.environment(stmts);
        for s in stmts {
            self.stmt(s);
        }
        self.scopes.pop();
    }

    fn scoped(&mut self, names: HashMap<String, Binding>, body: &'a [Stmt]) {
        self.scopes.push(names);
        self.block(body);
        self.scopes.pop();
    }

    /// A closure, or a method: a `return` in it ends only its own body.
    fn closure(&mut self, names: HashMap<String, Binding>, body: &'a [Stmt]) {
        let (depth, live) = (self.scopes.len(), self.live);
        let outer = (self.jumps.returned.take(), self.jumps.broke.take());
        self.closures += 1;
        self.scoped(names, body);
        self.closures -= 1;
        if let Some(mut returned) = self.jumps.returned.take() {
            returned.truncate(depth);
            let end = std::mem::take(&mut self.scopes);
            self.scopes = if self.live { either(end, returned) } else { returned };
        }
        self.live = live;
        (self.jumps.returned, self.jumps.broke) = outer;
    }

    /// A method's scopes are not its caller's, so what it throws is dropped.
    fn method(&mut self, names: HashMap<String, Binding>, body: &'a [Stmt]) {
        let jumps = std::mem::take(&mut self.jumps);
        self.closure(names, body);
        self.jumps = jumps;
    }

    fn bind(&mut self, name: &str, binding: Binding) {
        self.scopes.last_mut().expect("in a block").insert(name.to_string(), binding);
    }

    /// `environment { ... }` in this block: `X = credentials('id')` binds
    /// secrets, and any other variable holds what its value holds.
    fn environment(&mut self, stmts: &'a [Stmt]) {
        for s in stmts {
            let Stmt::Expr(Expr::Call { callee, args, .. }) = s else { continue };
            if callee.method_name() != Some("environment") {
                continue;
            }
            for a in args {
                let Expr::Closure { body, .. } = arg_value(a) else { continue };
                for s in body {
                    let Stmt::Expr(Expr::Assign { target, value, .. }) = s else {
                        continue;
                    };
                    let Expr::Ident { name, .. } = target.as_ref() else { continue };
                    match secret_interpolation::credentials(name, value) {
                        Some(secrets) => {
                            for (var, kind) in secrets {
                                self.bind(&var, Binding::source(Label::Secret(kind)));
                            }
                        }
                        None => {
                            let held = self.uses(value, true);
                            self.bind(name, Binding::Holds(held, true));
                        }
                    }
                }
            }
        }
    }

    fn stmt(&mut self, s: &'a Stmt) {
        match s {
            // `case 'a': { ... }` is a block, not a closure.
            Stmt::Expr(Expr::Closure { params, body, .. }) if params.is_empty() => self.block(body),
            Stmt::Expr(e) => {
                self.expr(e, e.pos().line);
                if self.is_error(e) {
                    self.threw();
                }
                // A helper returns the value of its last statement.
                if matches!(self.returns.last(), Some((_, Some(last), _)) if std::ptr::eq(*last, s)) {
                    self.returned(e);
                }
            }
            Stmt::Decl { names, value, pos } => {
                if let Some(v) = value {
                    self.expr(v, pos.line);
                }
                // A declaration makes a new variable in this block, which
                // hides one of the same name outside it.
                let nothing = Binding::Holds(Vec::new(), false);
                for (i, name) in names.iter().enumerate() {
                    let binding = match (names.len(), value) {
                        (1, Some(v)) => self.binding(v),
                        // `def (a, b) = [x, y]`: each its own. Which part
                        // of anything else each gets is not known.
                        (_, Some(Expr::List { items, .. })) => items.get(i).map_or(nothing.clone(), |v| self.binding(v)),
                        _ => nothing.clone(),
                    };
                    self.bind(name, binding);
                }
                if let ([name], Some(Expr::Closure { params, body, .. })) = (names.as_slice(), value) {
                    let helper = Helper {
                        params,
                        defaults: &[],
                        body,
                        method: false,
                    };
                    self.helpers.insert(name.clone(), vec![helper]);
                }
            }
            // Its parameters hide the variables of the same name outside.
            Stmt::MethodDef { params, body, .. } => self.method(locals(params), body),
            Stmt::Control { kind, cond, bodies, .. } => {
                if let Some(c) = cond {
                    self.expr(c, c.pos().line);
                }
                self.branches(kind, bodies);
            }
            // Its methods see its fields, and none of the script's variables.
            Stmt::Class { body, .. } => {
                let outer = self.scopes.split_off(1);
                let (inputs, script): (HashMap<_, _>, HashMap<_, _>) = std::mem::take(&mut self.scopes[0])
                    .into_iter()
                    .partition(|(_, b)| !matches!(b, Binding::Holds(_, false) | Binding::Map(_)));
                self.scopes[0] = inputs;
                let helpers = std::mem::replace(&mut self.helpers, methods(body));
                let shared = std::mem::replace(&mut self.shared, 2);
                self.block(body);
                self.shared = shared;
                self.helpers = helpers;
                self.scopes[0].extend(script);
                self.scopes.extend(outer);
            }
            Stmt::Other { kind, value, pos } => {
                if let Some(v) = value {
                    self.expr(v, pos.line);
                }
                if let ("return", Some(v)) = (*kind, value) {
                    self.returned(v);
                }
                match *kind {
                    "throw" => self.threw(),
                    "return" if value.as_ref().is_some_and(|v| self.is_error(v)) => self.threw(),
                    "return" if self.live => {
                        self.jumps.returned = merge(self.jumps.returned.take(), Some(self.scopes.clone()));
                        self.live = false;
                    }
                    "break" if self.live => {
                        self.jumps.broke = merge(self.jumps.broke.take(), Some(self.scopes.clone()));
                        self.live = false;
                    }
                    _ => {}
                }
            }
        }
    }

    /// `return e` in the body of a helper that the walk called, not in a
    /// closure in it.
    fn returned(&mut self, e: &Expr) {
        if self.returns.last().is_some_and(|(level, ..)| *level == self.closures) {
            let held = self.held(e);
            join(&mut self.returns.last_mut().expect("checked").2, held);
        }
    }

    fn threw(&mut self) {
        if self.live {
            self.jumps.threw = merge(self.jumps.threw.take(), Some(self.scopes.clone()));
            self.live = false;
        }
    }

    /// `error 'text'`, the step.
    fn is_error(&self, e: &Expr) -> bool {
        matches!(e, Expr::Call { callee, .. } if callee.step_name() == Some("error")) && !self.helpers.contains_key("error")
    }

    /// The bodies of an `if`, a `switch`, a loop or a `try`. After them, a
    /// variable holds what any way through them leaves in it.
    fn branches(&mut self, kind: &str, bodies: &'a [Vec<Stmt>]) {
        let live = self.live;
        let after = match kind {
            "try" => self.try_catch(bodies),
            "synchronized" => {
                bodies.iter().for_each(|b| self.block(b));
                return;
            }
            "if" => {
                let before = self.scopes.clone();
                let mut after = (bodies.len() == 1).then(|| before.clone());
                for b in bodies {
                    self.scopes.clone_from(&before);
                    self.live = live;
                    self.block(b);
                    after = merge(after, self.live.then(|| self.scopes.clone()));
                }
                after
            }
            // A loop's body may not run, and neither may any `case`.
            _ => {
                let before = self.scopes.clone();
                let outer = self.jumps.broke.take();
                let is_default = |b: &Vec<Stmt>| matches!(b.first(), Some(Stmt::Other { kind: "default", .. }));
                let mut after = (!bodies.iter().any(is_default)).then(|| before.clone());
                self.live = false;
                for b in bodies {
                    // From the case before it, or straight to this one.
                    let end = std::mem::replace(&mut self.scopes, before.clone());
                    if self.live {
                        self.scopes = either(end, before.clone());
                    }
                    self.live = live;
                    self.block(b);
                }
                let end = (self.live && !bodies.is_empty()).then(|| self.scopes.clone());
                after = merge(merge(after, end), self.jumps.broke.take());
                if let Some(a) = &mut after {
                    a.truncate(before.len());
                }
                self.jumps.broke = outer;
                after
            }
        };
        self.live = live && after.is_some();
        if let Some(after) = after {
            self.scopes = after;
        }
    }

    /// A `try`, and what the variables hold where the code goes on after it.
    fn try_catch(&mut self, bodies: &'a [Vec<Stmt>]) -> Option<Scopes> {
        let (live, before) = (self.live, self.scopes.clone());
        let outer = std::mem::take(&mut self.jumps);
        let (finally, bodies) = match bodies.split_last() {
            Some((last, rest)) if matches!(last.first(), Some(Stmt::Other { kind: "finally", .. })) => (Some(last), rest),
            _ => (None, bodies),
        };
        let (body, catches) = bodies.split_first()?;
        self.block(body);
        let mut after = self.live.then(|| self.scopes.clone());
        // Any statement can throw: take the state before, at the end, and at
        // each `throw`.
        let mut thrown = either(before, std::mem::take(&mut self.scopes));
        if let Some(threw) = self.jumps.threw.take() {
            thrown = either(thrown, threw);
        }
        for c in catches {
            self.scopes.clone_from(&thrown);
            self.live = live;
            self.block(c);
            after = merge(after, self.live.then(|| self.scopes.clone()));
        }
        if catches.is_empty() {
            self.jumps.threw = Some(thrown.clone());
        }
        self.scopes = thrown;
        self.live = live;
        if let Some(finally) = finally {
            // It runs whichever way the code leaves the rest.
            let mut left = std::mem::take(&mut self.jumps);
            let mut start = std::mem::take(&mut self.scopes);
            for way in [&after, &left.returned, &left.broke, &left.threw].into_iter().flatten() {
                start = either(start, way.clone());
            }
            self.scopes.clone_from(&start);
            self.block(finally);
            let ways = [&mut after, &mut left.returned, &mut left.broke, &mut left.threw];
            if self.live {
                ways.into_iter().flatten().for_each(|way| apply(way, &start, &self.scopes));
            } else {
                ways.into_iter().for_each(|way| *way = None);
            }
            self.jumps = left.or(std::mem::take(&mut self.jumps));
        }
        self.jumps = outer.or(std::mem::take(&mut self.jumps));
        after
    }

    fn expr(&mut self, e: &'a Expr, line: usize) {
        match e {
            Expr::Call { callee, args, pos, .. } => {
                let step = match callee.as_ref() {
                    // `jenkins.deploy()` with vars/jenkins.groovy.
                    Expr::Prop { obj, .. } if matches!(obj.as_ref(), Expr::Ident { name, .. } if self.in_library(name)) => None,
                    callee => callee.step_name(),
                };
                // The arguments first: a step gets what they return.
                let own = matches!(
                    step,
                    Some("post" | "catchError" | "warnError" | "withCredentials" | "withEnv" | "environment")
                );
                if !own {
                    self.call_parts(callee, args, line);
                }
                match (step, callee.as_ref()) {
                    // What a build that failed holds reaches `post` too.
                    (Some("post"), _) => {
                        if let Some(threw) = self.jumps.threw.clone() {
                            self.scopes = either(std::mem::take(&mut self.scopes), threw);
                        }
                    }
                    (Some("catchError" | "warnError"), _) => {
                        let outer = self.jumps.threw.take();
                        args.iter().for_each(|a| self.expr(arg_value(a), line));
                        if let Some(threw) = std::mem::replace(&mut self.jumps.threw, outer) {
                            self.scopes = either(std::mem::take(&mut self.scopes), threw);
                        }
                        return;
                    }
                    (Some(name), _) => match name {
                        "withCredentials" => return self.with_credentials(args),
                        "withEnv" => return self.with_env(args, line),
                        "checkout" => {
                            self.checked_out = true;
                        }
                        // `block` binds the variables of an `environment`
                        // block; their values can still hold steps. In
                        // `when { environment name: 'X', value: "..." }`,
                        // it compares.
                        "environment" => {
                            for a in args {
                                match arg_value(a) {
                                    Expr::Closure { body, .. } => {
                                        for s in body {
                                            match s {
                                                Stmt::Expr(Expr::Assign { value, .. }) => self.expr(value, line),
                                                s => self.stmt(s),
                                            }
                                        }
                                    }
                                    other => self.expr(other, line),
                                }
                            }
                            return;
                        }
                        s if SHELL_STEPS.contains(&s) => {
                            let script = args.iter().find_map(|a| match a {
                                Arg::Pos(e) => Some(e),
                                Arg::Named { key, value, .. } if key == "script" => Some(value),
                                Arg::Named { .. } => None,
                            });
                            if let Some(script) = script {
                                let index = self.script(s, script);
                                self.sink(Sink::Script, s, script, true, line, index);
                            }
                        }
                        s => {
                            for a in args {
                                let value = arg_value(a);
                                if matches!(value, Expr::Str { .. }) {
                                    self.sink(Sink::Argument, s, value, false, line, None);
                                }
                            }
                            if let Some(helper) = self.helper(s, args).filter(|_| callee.method_name().is_some()) {
                                let returned = self.call(s, helper, args);
                                self.results.insert(self.place(*pos), returned);
                            } else {
                                self.library_step(s, "call", args, line);
                            }
                        }
                    },
                    (None, Expr::Prop { obj, name, .. }) => {
                        self.docker(obj, name, args, line);
                        if let Some(file) = self.class_of(obj) {
                            self.library_call(file, name, args, line);
                        } else if let Expr::Ident { name: step, .. } = obj.as_ref() {
                            self.library_step(step, name, args, line);
                        }
                    }
                    // `{ x -> ... }(TOKEN)`
                    (None, Expr::Closure { params, body, .. }) => {
                        let helper = Helper {
                            params,
                            defaults: &[],
                            body,
                            method: false,
                        };
                        self.call("", helper, args);
                    }
                    _ => {}
                }
                if step == Some("post") {
                    self.call_parts(callee, args, line);
                }
            }
            Expr::Closure { params, body, .. } => self.closure(closure_locals(params), body),
            Expr::Assign { op, target, value, .. } => {
                self.expr(value, line);
                let mut held = self.held(value);
                match target.as_ref() {
                    Expr::Ident { name, .. } => {
                        if *op == "+=" {
                            let mut old = self.lookup_held(name);
                            join(&mut old, held);
                            held = old;
                        }
                        // Where the variable is declared. Without `def`, it
                        // is one of the whole script, or a field of the class.
                        let level = self
                            .scopes
                            .iter()
                            .rposition(|s| s.contains_key(name))
                            .unwrap_or(self.shared.min(self.scopes.len()) - 1);
                        let env = matches!(self.scopes[level].get(name), Some(Binding::Holds(_, true)));
                        let binding = match self.binding(value) {
                            map @ Binding::Map(_) if *op == "=" => map,
                            _ => Binding::Holds(held, env),
                        };
                        self.scopes[level].insert(name.clone(), binding);
                    }
                    // `cfg.key = ...` on a Map variable sets that key.
                    target if key_of(target).is_some_and(|(map, ..)| self.is_map(map)) => {
                        let (map, key, ..) = key_of(target).expect("checked");
                        let level = self.scopes.iter().rposition(|s| s.contains_key(map)).expect("checked");
                        if let Some(Binding::Map(keys)) = self.scopes[level].get_mut(map) {
                            if *op == "+=" {
                                keys.entry(key).or_default().append(&mut held);
                            } else {
                                keys.retain(|k, _| !under(k, &key));
                                keys.insert(key, held);
                            }
                        }
                    }
                    // `env.X = ...` sets X for the rest of the build.
                    target => {
                        if let Some(name) = self.name_of(target).and_then(|(n, _)| n.strip_prefix("env.").map(String::from)) {
                            self.scopes[0].insert(name, Binding::Holds(held, true));
                        }
                    }
                }
            }
            Expr::Str { parts, .. } => {
                for p in parts {
                    if let StrPart::Placeholder(ph) = p {
                        if let Some(x) = &ph.expr {
                            self.expr(x, line);
                        }
                    }
                }
            }
            Expr::List { items, .. } => items.iter().for_each(|i| self.expr(i, line)),
            Expr::Map { entries, .. } => {
                for (k, v) in entries {
                    self.expr(k, line);
                    self.expr(v, line);
                }
            }
            Expr::Prop { obj, .. } | Expr::TypedArg { expr: obj, .. } | Expr::Unary { expr: obj, .. } => self.expr(obj, line),
            Expr::Index { obj, index, .. } => {
                self.expr(obj, line);
                index.iter().for_each(|i| self.expr(i, line));
            }
            Expr::Binary { lhs, rhs, .. } => {
                self.expr(lhs, line);
                self.expr(rhs, line);
            }
            Expr::Ternary { cond, then, other, .. } => {
                self.expr(cond, line);
                self.expr(then, line);
                self.expr(other, line);
            }
            Expr::New { args, .. } => args.iter().for_each(|a| self.expr(arg_value(a), line)),
            Expr::Ident { .. } | Expr::Num { .. } => {}
        }
    }

    /// The callee and the arguments of a call.
    fn call_parts(&mut self, callee: &'a Expr, args: &'a [Arg], line: usize) {
        self.expr(callee, line);
        let (each, items) = match callee {
            Expr::Prop { obj, name, .. } if EACH.contains(&name.as_str()) => (name.as_str(), self.uses(obj, true)),
            _ => ("", Vec::new()),
        };
        for a in args {
            match arg_value(a) {
                // `names.each { sh "... ${it}" }`
                Expr::Closure { params, body, .. } if !items.is_empty() => {
                    let mut names = closure_locals(params);
                    // Not the index of `eachWithIndex { x, i -> }`
                    // or the key of `each { key, value -> }`.
                    let item = if each == "eachWithIndex" { params.first() } else { params.last() };
                    let item = item.map_or("it", String::as_str).to_string();
                    names.insert(item, Binding::Holds(items.clone(), false));
                    self.closure(names, body);
                }
                a => self.expr(a, line),
            }
        }
    }

    /// Where a call is, as a key of `results`.
    fn place(&self, pos: Pos) -> (Option<&'a str>, usize, usize) {
        (self.inside.map(|i| i.file), pos.line, pos.col)
    }

    fn helper(&self, name: &str, args: &[Arg]) -> Option<Helper<'a>> {
        pick(self.helpers.get(name)?, args).map(|(h, _)| h)
    }

    /// `deploy(TOKEN)`: walk the body of the helper `deploy` again, with
    /// its parameters holding what the arguments hold. Gives what it returns.
    fn call(&mut self, name: &str, helper: Helper<'a>, args: &'a [Arg]) -> Vec<Use> {
        let step = self.inside.map(|i| i.file);
        if !self.can_call(step, name) {
            return Vec::new();
        }
        // A call that passes nothing is followed for what it returns.
        let held = match self.arguments(args) {
            Some(held) => held,
            None if returns_value(helper.body) => Vec::new(),
            None => return Vec::new(),
        };
        let outer = if helper.method {
            self.scopes.split_off(self.shared)
        } else {
            Vec::new()
        };
        let returned = self.enter(step, name, helper, held);
        self.scopes.extend(outer);
        returned
    }

    /// `deploy(TOKEN)` or `deploy.toProd(TOKEN)` with vars/deploy.groovy:
    /// walk its method `call` or `toProd`, as `call` does for a helper.
    fn library_step(&mut self, step: &str, method: &str, args: &'a [Arg], line: usize) {
        if !self.in_library(step) {
            return;
        }
        if let Some(file) = self.library.and_then(|l| l.step(step)) {
            self.library_call(file, method, args, line);
        }
    }

    /// The file of the library class that `obj` is: `new org.example.Helper()`,
    /// a variable set to one, or the class itself for a static method.
    fn class_of(&self, obj: &Expr) -> Option<&'a File> {
        let library = self.library?;
        match obj {
            Expr::New { ty, .. } => library.class(ty),
            Expr::Ident { name, .. } => match self.objects.get(name.as_str()) {
                Some(ty) => library.class(ty),
                None if name.starts_with(char::is_uppercase) && !self.known(name) => library.class(name),
                None => None,
            },
            Expr::Prop { .. } => library.class(&dotted(obj)?),
            _ => None,
        }
    }

    /// Walk a method of a library file with what the call passes it.
    fn library_call(&mut self, file: &'a File, method: &str, args: &'a [Arg], line: usize) {
        let name = file.name.as_str();
        if !self.can_call(Some(name), method) {
            return;
        }
        let Some(code) = file.code() else { return };
        let Some(mut held) = self.arguments(args) else { return };
        let helpers = methods(code);
        // Overloads differ by type, which the walk does not know.
        let Some((helper, false)) = helpers.get(method).and_then(|h| pick(h, args)) else {
            return;
        };
        if self.inside.is_none() {
            held.iter_mut().for_each(enter_library);
        }
        // The file has its own names, and what it sets stays in it.
        let line = self.inside.map_or(line, |i| i.line);
        let inside = self.inside.replace(Inside { file: name, line });
        let scopes = std::mem::replace(&mut self.scopes, vec![HashMap::new()]);
        let images = std::mem::replace(&mut self.images, docker_images(code));
        let pipelines = std::mem::replace(&mut self.pipelines, pipelines(code));
        let objects = std::mem::replace(&mut self.objects, objects(code));
        let shared = std::mem::replace(&mut self.shared, 1);
        let assigned = std::mem::replace(&mut self.assigned, assigned(code));
        let helpers = std::mem::replace(&mut self.helpers, helpers);
        let checked_out = self.checked_out;
        self.enter(Some(name), method, helper, held);
        self.inside = inside;
        self.scopes = scopes;
        self.images = images;
        self.pipelines = pipelines;
        self.objects = objects;
        self.shared = shared;
        self.assigned = assigned;
        self.helpers = helpers;
        self.checked_out = checked_out;
    }

    /// Whether a name is a step of the library, not something of this file.
    fn in_library(&self, name: &str) -> bool {
        !self.known(name) && self.library.is_some_and(|l| l.step(name).is_some())
    }

    /// Whether the file itself gives the name a meaning.
    fn known(&self, name: &str) -> bool {
        self.helpers.contains_key(name) || self.assigned.contains(name) || self.scopes.iter().any(|s| s.contains_key(name))
    }

    fn can_call(&self, step: Option<&str>, method: &str) -> bool {
        self.calling.len() < MAX_CALL_DEPTH && !self.calling.iter().any(|(s, m)| *s == step && m == method)
    }

    /// What a call passes for each parameter, or None when nothing is known
    /// about any of it.
    fn arguments(&self, args: &[Arg]) -> Option<Vec<Binding>> {
        // Groovy passes named arguments as a Map, first.
        let mut keys: BTreeMap<String, Vec<Use>> = BTreeMap::new();
        for a in args {
            if let Arg::Named { key, value, .. } = a {
                keys.entry(key.clone()).or_default().extend(self.uses(value, true));
            }
        }
        let has_named = args.iter().any(|a| matches!(a, Arg::Named { .. }));
        let named = has_named.then_some(Binding::Map(keys));
        let positional = args.iter().filter_map(|a| match a {
            Arg::Pos(e) => Some(self.binding(e)),
            Arg::Named { .. } => None,
        });
        let held: Vec<Binding> = named.into_iter().chain(positional).collect();
        let empty = |b: &Binding| match b {
            Binding::Map(keys) => keys.values().all(Vec::is_empty),
            Binding::Holds(held, _) => held.is_empty(),
            Binding::Source(..) => false,
        };
        (!held.iter().all(empty)).then_some(held)
    }

    /// Walk a helper's body with its parameters holding `held`. Gives what
    /// the helper returns.
    fn enter(&mut self, step: Option<&'a str>, name: &str, helper: Helper<'a>, held: Vec<Binding>) -> Vec<Use> {
        let it = [String::from("it")];
        let names = if helper.params.is_empty() && !helper.method {
            &it[..]
        } else {
            helper.params
        };
        let mut params = locals(names);
        // Parameters with a default value get the arguments that are left
        // over, from the left.
        let required = names.len() - helper.defaults.iter().filter(|d| **d).count();
        let mut spare = held.len().saturating_sub(required);
        let mut held = held.into_iter();
        for (i, name) in names.iter().enumerate() {
            if helper.defaults.get(i) == Some(&true) {
                if spare == 0 {
                    continue;
                }
                spare -= 1;
            }
            params.extend(held.next().map(|b| (name.clone(), b)));
        }
        self.calling.push((step, name.to_string()));
        self.returns.push((self.closures + 1, helper.body.last(), Vec::new()));
        if helper.method {
            self.method(params, helper.body);
        } else {
            self.closure(params, helper.body);
        }
        self.calling.pop();
        self.returns.pop().map(|(.., held)| held).unwrap_or_default()
    }

    /// Record the labeled values in `value` as flows into `step`, once per
    /// value and place.
    fn sink(&mut self, sink: Sink, step: &str, value: &Expr, deep: bool, line: usize, script: Option<usize>) {
        let mut seen = Vec::new();
        for u in self.uses(value, deep) {
            let key = (u.name.clone(), u.span);
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            let mut flow = Flow {
                sink,
                step: step.to_string(),
                value: u,
                stmt_line: line,
                script,
                library: None,
            };
            if let Some(inside) = self.inside {
                // What the caller did not pass is a finding of the step's file.
                let Some(entry) = &flow.value.entry else { continue };
                let at = flow.value.span.start.line;
                flow.library = Some(format!("{}:{at}", inside.file));
                flow.value.span = entry.span;
                flow.stmt_line = inside.line;
            }
            self.flows.push(flow);
        }
    }

    /// Record a GString passed as a shell step's script, with the
    /// environment variable each placeholder reads.
    fn script(&mut self, step: &str, e: &Expr) -> Option<usize> {
        let Expr::Str {
            interp: true, parts, pos, ..
        } = e
        else {
            return None;
        };
        // `--fix` rewrites the scripts of this file.
        if self.inside.is_some() {
            return None;
        }
        let placeholders = parts
            .iter()
            .filter_map(|p| match p {
                StrPart::Placeholder(ph) => Some((ph.span, ph.expr.as_ref().and_then(|x| self.environment_name(x)))),
                StrPart::Text(_) => None,
            })
            .collect();
        self.scripts.push(Script {
            step: step.to_string(),
            pos: *pos,
            placeholders,
            single_quoted: if step == "sh" { single_quoted(parts) } else { Vec::new() },
        });
        Some(self.scripts.len() - 1)
    }

    /// The environment variable that `e` reads, by a name the shell can
    /// read it by: `X` for `env.X`, `env['X']` and `params.X`, and for `X`
    /// when it is an environment variable here.
    fn environment_name(&self, e: &Expr) -> Option<String> {
        let (name, _) = self.name_of(e)?;
        let binding = |var: &str| self.scopes.iter().rev().find_map(|s| s.get(var));
        let var = if let Some(var) = name.strip_prefix("env.") {
            var
        } else if let Some(var) = name.strip_prefix("params.") {
            // A build parameter is an environment variable, unless another
            // one of the same name hides it. A Groovy variable does not.
            let groovy = |b: &&Binding| matches!(b, Binding::Holds(_, false) | Binding::Map(_));
            match self.scopes.iter().rev().filter_map(|s| s.get(var)).find(|b| !groovy(b)) {
                None | Some(Binding::Source(Label::Input(_), _, false)) => var,
                _ => return None,
            }
        } else {
            match binding(&name) {
                Some(Binding::Source(_, _, false) | Binding::Holds(_, true)) => &name,
                Some(_) => return None,
                None if self.prefixes.iter().any(|(p, _)| name.starts_with(p.as_str())) || JENKINS_VARIABLES.contains(&name.as_str()) => {
                    &name
                }
                None => return None,
            }
        };
        let shell_name = var.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && var.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        shell_name.then(|| var.to_string())
    }

    /// The Docker Pipeline steps that join their arguments into a shell
    /// command line: `docker.build(name, args)`, and `run(args, command)`
    /// and `withRun(args, command)` on an image. It passes the image name
    /// in the environment.
    fn docker(&mut self, obj: &Expr, method: &str, args: &[Arg], line: usize) {
        let positional = args.iter().filter_map(|a| match a {
            Arg::Pos(e) if !matches!(e, Expr::Closure { .. }) => Some(e),
            _ => None,
        });
        let (step, command_line): (&str, Vec<&Expr>) = match method {
            "build" if is_docker(obj) => ("docker.build", positional.skip(1).take(1).collect()),
            "run" | "withRun" if self.is_image(obj) => (method, positional.take(2).collect()),
            _ => return,
        };
        for e in command_line {
            self.sink(Sink::Script, step, e, true, line, None);
        }
    }

    fn is_image(&self, e: &Expr) -> bool {
        match e {
            Expr::Ident { name, .. } => self.images.contains(name),
            _ => is_image_call(e),
        }
    }

    /// `withCredentials([bindings]) { body }`: the body sees the variables.
    fn with_credentials(&mut self, args: &'a [Arg]) {
        let mut vars = HashMap::new();
        let mut bodies = Vec::new();
        for a in args {
            match arg_value(a) {
                Expr::List { items, .. } => items.iter().for_each(|b| secret_interpolation::bindings(b, &mut vars)),
                Expr::Closure { body, .. } => bodies.push(body),
                other => secret_interpolation::bindings(other, &mut vars),
            }
        }
        let names: HashMap<String, Binding> = vars
            .into_iter()
            .map(|(name, kind)| (name, Binding::source(Label::Secret(kind))))
            .collect();
        for body in bodies {
            let mut locals = closure_locals(&[]);
            locals.extend(names.clone());
            self.closure(locals, body);
        }
    }

    /// `withEnv(["NAME=${value}"]) { body }`: in the body, NAME holds what
    /// the value holds.
    fn with_env(&mut self, args: &'a [Arg], line: usize) {
        let mut names = HashMap::new();
        let mut bodies = Vec::new();
        for a in args {
            match arg_value(a) {
                Expr::List { items, .. } => {
                    for item in items {
                        self.expr(item, line);
                        if let Some(name) = env_entry_name(item) {
                            names.insert(name, Binding::Holds(self.uses(item, true), true));
                        }
                    }
                }
                Expr::Closure { body, .. } => bodies.push(body),
                other => self.expr(other, line),
            }
        }
        for body in bodies {
            let mut locals = closure_locals(&[]);
            locals.extend(names.clone());
            self.closure(locals, body);
        }
    }

    /// `name_of`, unless `env` or `params` in `env.X` or `params.X` is a
    /// variable of the file, as in `def call(Map params)`: then it is not
    /// the build's.
    fn name_of(&self, e: &Expr) -> Option<(String, Span)> {
        let found = name_of(e)?;
        if let Some((qualifier, _)) = found.0.split_once('.') {
            // Not in `script.params.X`, where it is always the build's.
            let bare = matches!(e, Expr::Prop { obj, .. } | Expr::Index { obj, .. } if is_ident(obj, qualifier));
            if bare && self.scopes.iter().any(|s| s.contains_key(qualifier)) {
                return None;
            }
        } else if let Expr::Prop { obj, .. } = e {
            // `script.TOKEN` is a variable of the build, never a local one,
            // and `context.key` may be the key of a Map.
            let local = matches!(
                self.scopes.iter().rev().find_map(|s| s.get(&found.0)),
                Some(Binding::Holds(_, false) | Binding::Map(_))
            );
            if local || !last_name(obj).is_some_and(|n| self.pipelines.contains(n)) {
                return None;
            }
        }
        Some(found)
    }

    /// What a variable set to `e` holds: a Map keeps what each key holds.
    fn binding(&self, e: &Expr) -> Binding {
        match self.map(e) {
            Some(keys) => Binding::Map(keys),
            None => Binding::Holds(self.held(e), false),
        }
    }

    /// What a variable set to `e` holds, each value once.
    fn held(&self, e: &Expr) -> Vec<Use> {
        let mut held = Vec::new();
        join(&mut held, self.uses(e, true));
        held
    }

    /// What each key of a Map holds: a literal with literal keys, a variable
    /// that holds one, or `defaults + config` and `config ?: [:]` of them.
    fn map(&self, e: &Expr) -> Option<BTreeMap<String, Vec<Use>>> {
        match e {
            Expr::Map { entries, .. } => {
                let mut keys: BTreeMap<String, Vec<Use>> = BTreeMap::new();
                for (k, v) in entries {
                    let Expr::Str { value, interp: false, .. } = k else { return None };
                    // A Map in a Map: `db.password`.
                    match v {
                        Expr::Map { .. } => match self.map(v) {
                            Some(inner) => keys.extend(inner.into_iter().map(|(k, held)| (format!("{value}.{k}"), held))),
                            None => keys.entry(value.clone()).or_default().extend(self.uses(v, true)),
                        },
                        v => keys.entry(value.clone()).or_default().extend(self.uses(v, true)),
                    }
                }
                Some(keys)
            }
            Expr::Ident { name, pos } => {
                let Some(Binding::Map(keys)) = self.scopes.iter().rev().find_map(|s| s.get(name)) else {
                    return None;
                };
                let mut keys = keys.clone();
                for u in keys.values_mut().flatten() {
                    u.origin = u.origin.or(Some(u.span));
                    u.span = ident_span(*pos, name);
                    u.via = Some(name.clone());
                }
                Some(keys)
            }
            Expr::Binary { op, lhs, rhs, .. } if op == "+" || op == "?:" => {
                let (left, right) = (self.map(lhs), self.map(rhs));
                // A side that is not known to be a Map must hold nothing.
                let other = match (&left, &right) {
                    (Some(_), None) => Some(rhs),
                    (None, Some(_)) => Some(lhs),
                    (None, None) => return None,
                    (Some(_), Some(_)) => None,
                };
                if other.is_some_and(|e| !self.uses(e, true).is_empty()) {
                    return None;
                }
                let (mut keys, right) = (left.unwrap_or_default(), right.unwrap_or_default());
                for (key, mut held) in right {
                    if op == "+" {
                        keys.insert(key, held);
                    } else {
                        keys.entry(key).or_default().append(&mut held);
                    }
                }
                Some(keys)
            }
            _ => None,
        }
    }

    fn is_map(&self, name: &str) -> bool {
        matches!(self.scopes.iter().rev().find_map(|s| s.get(name)), Some(Binding::Map(_)))
    }

    fn lookup_held(&self, name: &str) -> Vec<Use> {
        match self.scopes.iter().rev().find_map(|s| s.get(name)) {
            Some(Binding::Holds(held, _)) => held.clone(),
            Some(Binding::Map(keys)) => keys.values().flatten().cloned().collect(),
            _ => Vec::new(),
        }
    }

    /// The labeled values that the value of `e` carries. With `deep`, also
    /// those in strings passed to calls inside its placeholders, as in
    /// `"${f("$PASS")}"`; without, the call reports them as its own step.
    fn uses(&self, e: &Expr, deep: bool) -> Vec<Use> {
        let mut out = Vec::new();
        self.collect(e, None, How::Whole, deep, &mut out);
        out
    }

    /// `at` is the placeholder that `e` is in, where its values enter the
    /// string; outside one, they are where their names are.
    fn collect(&self, e: &Expr, at: Option<Span>, how: How, deep: bool, out: &mut Vec<Use>) {
        if let Some((map, key, span, default)) = key_of(e) {
            if let Some(Binding::Map(keys)) = self.scopes.iter().rev().find_map(|s| s.get(map)) {
                let any = String::new();
                let any = keys.get(&any).filter(|_| !key.is_empty());
                // `cfg.db` holds what `cfg.db.password` holds, and the reverse.
                let near = keys.iter().filter(|(k, _)| **k == key || under(k, &key) || under(&key, k));
                let held = near.map(|(_, held)| held).chain(any).flatten();
                out.extend(held.map(|u| Use {
                    span: at.unwrap_or(span),
                    how,
                    via: Some(map.to_string()),
                    via_env: false,
                    origin: u.origin.or(Some(u.span)),
                    ..u.clone()
                }));
                if let Some(d) = default {
                    self.collect(d, at, how, deep, out);
                }
                return;
            }
        }
        if let Some((name, span)) = self.name_of(e) {
            if self.lookup(&name, at.unwrap_or(span), how, out) {
                return;
            }
        }
        match e {
            Expr::Str { parts, .. } => {
                for p in parts {
                    if let StrPart::Placeholder(ph) = p {
                        if let Some(x) = &ph.expr {
                            self.collect(x, Some(at.unwrap_or(ph.span)), How::Interpolated, deep, out);
                        }
                    }
                }
            }
            Expr::Binary { op, lhs, rhs, .. } => {
                match op.as_str() {
                    "+" => {
                        let how = if at.is_none() { How::Joined } else { how };
                        self.collect(lhs, at, how, deep, out);
                        self.collect(rhs, at, how, deep, out);
                    }
                    "?:" => {
                        self.collect(lhs, at, how, deep, out);
                        self.collect(rhs, at, how, deep, out);
                    }
                    // `BRANCH - 'origin/'` removes text.
                    "-" => self.collect(lhs, at, how, deep, out),
                    // `X as Integer`
                    "as" => {
                        let start = out.len();
                        self.collect(lhs, at, how, deep, out);
                        if matches!(rhs.as_ref(), Expr::Ident { name, .. } if NUMBER_TYPES.contains(&name.as_str())) {
                            out[start..].iter_mut().for_each(|u| u.escaped = true);
                        }
                    }
                    // Comparisons, logic and arithmetic: a boolean or a number.
                    _ => {}
                }
            }
            Expr::Ternary { then, other, .. } => {
                self.collect(then, at, how, deep, out);
                self.collect(other, at, how, deep, out);
            }
            Expr::Call { callee, args, pos, .. } => {
                if let Expr::Prop { name, .. } = callee.as_ref() {
                    if TELLS_ABOUT.contains(&name.as_str()) {
                        return;
                    }
                }
                if let Some(held) = self.results.get(&self.place(*pos)).filter(|held| !held.is_empty()) {
                    let name = callee.method_name().unwrap_or_default();
                    let call = if args.is_empty() { "()" } else { "(...)" };
                    out.extend(held.iter().map(|u| Use {
                        span: at.unwrap_or_else(|| ident_span(*pos, name)),
                        how,
                        via: Some(format!("{name}{call}")),
                        via_env: false,
                        origin: u.origin.or(Some(u.span)),
                        ..u.clone()
                    }));
                    return;
                }
                if self.checked_out {
                    if let Some((src_name, input)) = workspace_source(callee, args) {
                        let step = callee.step_name().unwrap_or_default();
                        out.push(Use {
                            name: src_name,
                            label: Label::Input(input),
                            span: at.unwrap_or_else(|| ident_span(*pos, step)),
                            how,
                            via: None,
                            via_env: false,
                            escaped: false,
                            origin: None,
                            entry: None,
                        });
                        return;
                    }
                }
                let start = out.len();
                match callee.as_ref() {
                    // `X.trim()`: the string, changed.
                    Expr::Prop { obj, .. } => self.collect(obj, at, how, deep, out),
                    callee if at.is_some() => self.collect(callee, at, how, deep, out),
                    _ => {}
                }
                // What a step or function returns, `sh(...)` or
                // `api.get(USER, PASS)`, is not its arguments; in a
                // placeholder, `"${f(X)}"`, it often shows them.
                if at.is_some() {
                    for a in args {
                        let arg = arg_value(a);
                        if deep || !matches!(arg, Expr::Str { .. }) {
                            self.collect(arg, at, how, deep, out);
                        }
                    }
                } else if matches!(callee.as_ref(), Expr::Prop { obj, name, .. } if AS_TEXT.contains(&name.as_str())
                    || name == "encode" && is_named(obj, "URLEncoder") || name == "toJson" && is_named(obj, "JsonOutput"))
                {
                    for a in args {
                        self.collect(arg_value(a), at, How::Formatted, deep, out);
                    }
                }
                if escapes(callee, args) {
                    out[start..].iter_mut().for_each(|u| u.escaped = true);
                }
            }
            Expr::Prop { obj, name, .. } => {
                if !TELLS_ABOUT.contains(&name.as_str()) {
                    self.collect(obj, at, how, deep, out);
                }
            }
            Expr::Index { obj, .. } => self.collect(obj, at, how, deep, out),
            Expr::TypedArg { expr, .. } => self.collect(expr, at, how, deep, out),
            Expr::Unary { op, expr, .. } => {
                if *op != "!" {
                    self.collect(expr, at, how, deep, out);
                }
            }
            Expr::List { items, .. } => items.iter().for_each(|i| self.collect(i, at, how, deep, out)),
            Expr::Map { entries, .. } => entries.iter().for_each(|(_, v)| self.collect(v, at, how, deep, out)),
            Expr::New { args, .. } => {
                for a in args {
                    self.collect(arg_value(a), at, how, deep, out);
                }
            }
            Expr::Assign { value, .. } => self.collect(value, at, how, deep, out),
            Expr::Ident { .. } | Expr::Num { .. } | Expr::Closure { .. } => {}
        }
    }

    /// The values a name refers to, if it is a name the walk knows. `env.X`
    /// is looked up as X.
    fn lookup(&self, name: &str, span: Span, how: How, out: &mut Vec<Use>) -> bool {
        let var = name.strip_prefix("env.").unwrap_or(name);
        let source = |label| Use {
            name: var.to_string(),
            label,
            span,
            how,
            via: None,
            via_env: false,
            escaped: false,
            origin: None,
            entry: None,
        };
        match self.scopes.iter().rev().find_map(|s| s.get(var)) {
            Some(Binding::Source(label, held, _)) => {
                out.push(source(*label));
                out.extend(held.iter().map(|u| Use {
                    span,
                    how,
                    via: Some(var.to_string()),
                    origin: u.origin.or(Some(u.span)),
                    ..u.clone()
                }));
            }
            Some(Binding::Map(keys)) => out.extend(keys.values().flatten().map(|u| Use {
                span,
                how,
                via: Some(var.to_string()),
                via_env: false,
                origin: u.origin.or(Some(u.span)),
                ..u.clone()
            })),
            Some(Binding::Holds(held, env)) => {
                // `env.X` is still the build's X when only Groovy's X is set.
                if !env && name.starts_with("env.") {
                    let input = self.prefixes.iter().find(|(p, _)| var.starts_with(p.as_str()));
                    out.extend(input.map(|&(_, i)| source(Label::Input(i))));
                }
                out.extend(held.iter().map(|u| Use {
                    span,
                    how,
                    via: Some(var.to_string()),
                    via_env: *env,
                    // Where it was first read: through `a = X; b = a`, at X.
                    origin: u.origin.or(Some(u.span)),
                    ..u.clone()
                }));
            }
            None => {
                let input = match var.strip_prefix("params.") {
                    Some(_) => Some(script_injection::undeclared_parameter()),
                    None => self.prefixes.iter().find(|(p, _)| var.starts_with(p.as_str())).map(|(_, i)| *i),
                };
                match input {
                    Some(input) => out.push(source(Label::Input(input))),
                    None => return false,
                }
            }
        }
        true
    }
}

/// The placeholders of an `sh` script that are in the shell's single quotes,
/// unless another shell reads the text again, as in `bash -c '...'`.
fn single_quoted(parts: &[StrPart]) -> Vec<Span> {
    let mut text = Vec::new();
    let mut spans = Vec::new();
    for p in parts {
        match p {
            StrPart::Text(t) => text.extend(t.chars()),
            StrPart::Placeholder(ph) => {
                spans.push((text.len(), ph.span));
                text.push(shell::PLACEHOLDER);
            }
        }
    }
    let quoted = shell::single_quoted(&text);
    let inside = |at: usize| quoted.iter().any(|q| q.from <= at && at < q.to && !shell::runs_scripts(&q.command));
    spans.into_iter().filter(|(at, _)| inside(*at)).map(|(_, span)| span).collect()
}

/// Environment variables that Jenkins sets in every build, which Groovy
/// reads by name too.
pub const JENKINS_VARIABLES: &[&str] = &[
    "BUILD_DISPLAY_NAME",
    "BUILD_ID",
    "BUILD_NUMBER",
    "BUILD_TAG",
    "BUILD_URL",
    "EXECUTOR_NUMBER",
    "JENKINS_HOME",
    "JENKINS_URL",
    "JOB_BASE_NAME",
    "JOB_NAME",
    "JOB_URL",
    "NODE_LABELS",
    "NODE_NAME",
    "WORKSPACE",
    "WORKSPACE_TMP",
];

/// Methods that call a closure with each item.
const EACH: &[&str] = &[
    "each",
    "eachWithIndex",
    "collect",
    "collectEntries",
    "find",
    "findAll",
    "any",
    "every",
];

/// Methods that return their arguments as text.
const AS_TEXT: &[&str] = &["format", "concat"];

/// Methods and properties whose result tells something about a string
/// without holding its text: a length, a boolean.
const TELLS_ABOUT: &[&str] = &[
    "size",
    "length",
    "isEmpty",
    "isBlank",
    "asBoolean",
    "toBoolean",
    "isNumber",
    "isInteger",
    "isLong",
    "isDouble",
    "isFloat",
    "isBigInteger",
    "isBigDecimal",
    "startsWith",
    "endsWith",
    "contains",
    "containsKey",
    "equals",
    "equalsIgnoreCase",
    "matches",
    "isCase",
    "hashCode",
    "count",
    "indexOf",
    "lastIndexOf",
    "compareTo",
    "compareToIgnoreCase",
    "any",
    "every",
];

/// Conversions whose result has no shell syntax in it, though it can still
/// hold a secret.
const ESCAPING_METHODS: &[&str] = &[
    "toInteger",
    "toLong",
    "toBigInteger",
    "toBigDecimal",
    "toDouble",
    "toFloat",
    "encodeBase64",
    "encodeBase64Url",
    "encodeHex",
];

const NUMBER_TYPES: &[&str] = &[
    "int",
    "long",
    "short",
    "byte",
    "double",
    "float",
    "boolean",
    "Integer",
    "Long",
    "Short",
    "Byte",
    "Double",
    "Float",
    "Boolean",
    "BigInteger",
    "BigDecimal",
];

/// Whether a call makes its result safe in a shell: a conversion,
/// `URLEncoder.encode(x, ...)`, `x.replaceAll(/[^A-Za-z0-9._-]/, '')`, or
/// the usual quoting for single quotes, `x.replace("'", "'\\''")`.
fn escapes(callee: &Expr, args: &[Arg]) -> bool {
    let Expr::Prop { obj, name, .. } = callee else { return false };
    let text = |i: usize| match args.get(i).map(arg_value) {
        Some(Expr::Str { value, interp: false, .. }) => Some(value.as_str()),
        _ => None,
    };
    match name.as_str() {
        n if ESCAPING_METHODS.contains(&n) => true,
        "encode" => is_named(obj, "URLEncoder"),
        "replaceAll" | "replace" => match (text(0), text(1)) {
            (Some(pattern), Some(with)) if name == "replaceAll" && script_injection::is_safe_filter(pattern) => {
                with.chars().all(script_injection::is_inert)
            }
            (Some("'"), Some(with)) => with == "'\\''" || with == "'\"'\"'",
            _ => false,
        },
        _ => false,
    }
}

/// Keep how the caller passes these values to a library step.
fn enter_library(b: &mut Binding) {
    let uses: Vec<&mut Use> = match b {
        Binding::Holds(held, _) | Binding::Source(_, held, _) => held.iter_mut().collect(),
        Binding::Map(keys) => keys.values_mut().flatten().collect(),
    };
    for u in uses {
        u.entry = Some(Box::new(Entry {
            span: u.span,
            via: u.via.clone(),
            origin: u.origin,
        }));
    }
}

/// Parameters of a method or closure: variables that hold nothing known.
fn locals(names: &[String]) -> HashMap<String, Binding> {
    names.iter().map(|n| (n.clone(), Binding::Holds(Vec::new(), false))).collect()
}

/// The same for a closure, where a missing list of parameters means `it`.
fn closure_locals(params: &[String]) -> HashMap<String, Binding> {
    let mut names = locals(params);
    if params.is_empty() {
        names.insert("it".into(), Binding::Holds(Vec::new(), false));
    }
    names
}

/// The names in `ast::PIPELINE` that a file calls steps on or reads the
/// build's variables from: `script` in `script.sh(...)` and `script.env`.
fn pipelines(stmts: &[Stmt]) -> HashSet<&str> {
    let mut out = HashSet::new();
    let mut classes = Vec::new();
    visit(stmts, &mut |node| match node {
        Node::Stmt(Stmt::Class { body, .. }) => classes.push(body),
        Node::Expr(Expr::Prop { obj, name, .. }) if obj.is_pipeline() && PIPELINE_MEMBERS.contains(&name.as_str()) => {
            out.extend(last_name(obj));
        }
        _ => {}
    });
    classes.into_iter().for_each(|c| out.extend(pipelines(c)));
    out
}

const PIPELINE_MEMBERS: &[&str] = &[
    "env",
    "params",
    "currentBuild",
    "sh",
    "bat",
    "powershell",
    "pwsh",
    "echo",
    "error",
    "node",
    "stage",
    "withCredentials",
    "withEnv",
];

fn last_name(e: &Expr) -> Option<&str> {
    match e {
        Expr::Ident { name, .. } | Expr::Prop { name, .. } => Some(name),
        _ => None,
    }
}

/// `cfg.key`, `cfg['key']` or `cfg.get('key', default)`: the map, the key,
/// where it is read and the default.
fn key_of(e: &Expr) -> Option<(&str, String, Span, Option<&Expr>)> {
    fn ident(obj: &Expr) -> Option<&str> {
        match obj {
            Expr::Ident { name, .. } => Some(name),
            _ => None,
        }
    }
    let whole = |obj: &Expr| ident_span(obj.pos(), ident(obj).unwrap_or_default());
    let literal = |e: &Expr| match e {
        Expr::Str { value, interp: false, .. } => Some(value.clone()),
        _ => None,
    };
    match e {
        Expr::Prop { obj, name, pos, .. } => {
            let (map, keys) = path(obj)?;
            // `cfg.items.size` tells about `cfg.items`.
            if !keys.is_empty() && TELLS_ABOUT.contains(&name.as_str()) {
                return None;
            }
            Some((
                ident(map)?,
                format!("{keys}{name}"),
                Span {
                    start: map.pos(),
                    end: ident_span(Pos { col: pos.col + 1, ..*pos }, name).end,
                },
                None,
            ))
        }
        Expr::Index { obj, index, .. } => {
            let [key] = index.as_slice() else { return None };
            Some((ident(obj)?, literal(key)?, whole(obj), None))
        }
        Expr::Call { callee, args, .. } => {
            let Expr::Prop { obj, name, .. } = callee.as_ref() else {
                return None;
            };
            if name != "get" && name != "getOrDefault" {
                return None;
            }
            let key = literal(arg_value(args.first()?))?;
            Some((ident(obj)?, key, whole(obj), args.get(1).map(arg_value)))
        }
        _ => None,
    }
}

/// `cfg` and `db.` in `cfg.db`: a Map variable and the keys after it.
fn path(obj: &Expr) -> Option<(&Expr, String)> {
    match obj {
        Expr::Ident { .. } => Some((obj, String::new())),
        Expr::Prop { obj, name, .. } => path(obj).map(|(map, keys)| (map, format!("{keys}{name}."))),
        _ => None,
    }
}

/// Whether `key` is a key of the Map under `parent`: `db.password` and `db`.
fn under(key: &str, parent: &str) -> bool {
    key.strip_prefix(parent).is_some_and(|rest| rest.starts_with('.'))
}

/// Whether a helper's body gives its caller a value: `return x`, or an
/// expression at its end that is not a step.
fn returns_value(body: &[Stmt]) -> bool {
    let call = |e: &Expr| matches!(e, Expr::Call { callee, .. } if matches!(callee.as_ref(), Expr::Ident { .. }));
    let mut found = matches!(body.last(), Some(Stmt::Expr(e)) if !call(e) && !matches!(e, Expr::Assign { .. }));
    visit(body, &mut |node| {
        found |= matches!(
            node,
            Node::Stmt(Stmt::Other {
                kind: "return",
                value: Some(_),
                ..
            })
        );
    });
    found
}

fn arg_value(a: &Arg) -> &Expr {
    match a {
        Arg::Pos(e) | Arg::Named { value: e, .. } => e,
    }
}

/// `docker`, or `script.docker` in library code.
pub(super) fn is_docker(e: &Expr) -> bool {
    is_ident(e, "docker") || matches!(e, Expr::Prop { obj, name, .. } if name == "docker" && obj.is_pipeline())
}

/// A class by its name or its full name: `java.net.URLEncoder`.
fn is_named(e: &Expr, class: &str) -> bool {
    is_ident(e, class) || matches!(e, Expr::Prop { name, .. } if name == class)
}

fn is_ident(e: &Expr, name: &str) -> bool {
    matches!(e, Expr::Ident { name: n, .. } if n == name)
}

/// A variable read as `NAME`, `env.NAME`, `env['NAME']`, `params.NAME` or
/// `params['NAME']`, and where it is. Environment variables come back as
/// `env.NAME` and build parameters as `params.NAME`.
fn name_of(e: &Expr) -> Option<(String, Span)> {
    let qualifier = |obj: &Expr| match obj {
        Expr::Ident { name, .. } if name == "env" || name == "params" => Some((name.clone(), obj.pos())),
        // `script.env` in library code
        Expr::Prop { obj, name, .. } if (name == "env" || name == "params") && (obj.is_pipeline() || is_ident(obj, "this")) => {
            Some((name.clone(), start(obj)))
        }
        _ => None,
    };
    match e {
        Expr::Ident { name, pos } => Some((name.clone(), ident_span(*pos, name))),
        Expr::Prop { obj, name, pos, .. } => {
            // `script.TOKEN` reads TOKEN.
            let (name, start) = match qualifier(obj) {
                Some((q, start)) => (format!("{q}.{name}"), start),
                None if obj.is_pipeline() => (name.clone(), start(obj)),
                None => return None,
            };
            let end = ident_span(Pos { col: pos.col + 1, ..*pos }, name.rsplit('.').next().unwrap_or(&name)).end;
            Some((name, Span { start, end }))
        }
        Expr::Index { obj, index, pos } => {
            let (q, start) = qualifier(obj)?;
            let [Expr::Str { value, interp: false, .. }] = index.as_slice() else {
                return None;
            };
            Some((format!("{q}.{value}"), Span { start, end: *pos }))
        }
        _ => None,
    }
}

/// Where `a.b` starts: at a.
fn start(e: &Expr) -> Pos {
    match e {
        Expr::Prop { obj, .. } => start(obj),
        e => e.pos(),
    }
}

fn ident_span(start: Pos, name: &str) -> Span {
    Span {
        start,
        end: Pos {
            col: start.col + name.chars().count(),
            ..start
        },
    }
}

/// `NAME` in a `withEnv` entry `"NAME=value"`.
fn env_entry_name(e: &Expr) -> Option<String> {
    let text = match e {
        Expr::Str { value, .. } => value,
        Expr::Binary { op, lhs, .. } if op == "+" => match lhs.as_ref() {
            Expr::Str { value, .. } => value,
            _ => return None,
        },
        _ => return None,
    };
    let name = &text[..text.find('=')?];
    let valid = name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    valid.then(|| name.to_string())
}

/// `docker.image(...)` or `docker.build(...)`.
fn is_image_call(e: &Expr) -> bool {
    let Expr::Call { callee, .. } = e else { return false };
    matches!(callee.as_ref(), Expr::Prop { obj, name, .. } if is_docker(obj) && (name == "image" || name == "build"))
}

/// Variables that are only ever set to new objects of one class.
fn objects(stmts: &[Stmt]) -> HashMap<&str, &str> {
    fn set<'a>(out: &mut HashMap<&'a str, Option<&'a str>>, name: &'a str, value: &'a Expr) {
        let ty = match value {
            Expr::New { ty, .. } => Some(ty.as_str()),
            _ => None,
        };
        out.entry(name)
            .and_modify(|known| *known = known.filter(|k| Some(*k) == ty))
            .or_insert(ty);
    }
    let mut out = HashMap::new();
    visit(stmts, &mut |node| match node {
        Node::Stmt(Stmt::Decl { names, value: Some(v), .. }) => names.iter().for_each(|n| set(&mut out, n, v)),
        Node::Expr(Expr::Assign { target, value, .. }) => {
            if let Expr::Ident { name, .. } = target.as_ref() {
                set(&mut out, name, value);
            }
        }
        _ => {}
    });
    out.into_iter().filter_map(|(name, ty)| Some((name, ty?))).collect()
}

/// `org.example.Helper` for that chain of names.
fn dotted(e: &Expr) -> Option<String> {
    match e {
        Expr::Ident { name, .. } => Some(name.clone()),
        Expr::Prop { obj, name, .. } => Some(format!("{}.{name}", dotted(obj)?)),
        _ => None,
    }
}

/// Variables that are ever given a Docker image.
fn docker_images(stmts: &[Stmt]) -> HashSet<String> {
    let mut images = HashSet::new();
    visit(stmts, &mut |node| match node {
        Node::Stmt(Stmt::Decl { names, value: Some(v), .. }) if is_image_call(v) => images.extend(names.iter().cloned()),
        Node::Expr(Expr::Assign { target, value, .. }) if is_image_call(value) => {
            if let Expr::Ident { name, .. } = target.as_ref() {
                images.insert(name.clone());
            }
        }
        _ => {}
    });
    images
}

/// Whether the file has a declarative `pipeline { ... }` block that does not
/// disable Jenkins's implicit default checkout with `skipDefaultCheckout()`.
fn has_default_declarative_checkout(stmts: &[Stmt]) -> bool {
    let mut has_pipeline = false;
    let mut skips_default = false;
    visit(stmts, &mut |node| {
        let Node::Expr(Expr::Call { callee, args, .. }) = node else {
            return;
        };
        match callee.method_name() {
            Some("pipeline") if args.iter().any(|a| matches!(arg_value(a), Expr::Closure { .. })) => {
                has_pipeline = true;
            }
            Some("skipDefaultCheckout") => {
                // `skipDefaultCheckout()` and `skipDefaultCheckout(true)` disable default checkout;
                // `skipDefaultCheckout(false)` keeps it enabled.
                let explicit_false = matches!(
                    args.first().map(arg_value),
                    Some(Expr::Ident { name, .. }) if name == "false"
                );
                if !explicit_false {
                    skips_default = true;
                }
            }
            _ => {}
        }
    });
    has_pipeline && !skips_default
}

/// Git subcommands whose stdout can carry attacker-controlled commit metadata,
/// file contents, branch names or tag names from a checked-out pull request.
const UNTRUSTED_GIT_SUBCOMMANDS: &[&str] = &[
    "log",
    "show",
    "diff",
    "branch",
    "tag",
    "shortlog",
    "for-each-ref",
    "describe",
    "name-rev",
    "cat-file",
    "rev-list",
];

/// The git subcommand of a shell script that reads commit or repository
/// metadata from the checked-out workspace, if it runs one.
fn invokes_untrusted_git(script: &str) -> Option<&'static str> {
    let tokens: Vec<&str> = script.split_whitespace().collect();
    for (i, tok) in tokens.iter().enumerate() {
        let cmd = tok.trim_start_matches(['(', ';', '&', '|', '`']);
        if cmd != "git" {
            continue;
        }
        // Skip global git flags (such as `-C <dir>`, `--no-pager`, `-c k=v`)
        // to find the subcommand.
        let mut j = i + 1;
        while j < tokens.len() {
            let t = tokens[j];
            if matches!(t, "-C" | "-c" | "--git-dir" | "--work-tree") {
                j += 2;
            } else if t.starts_with('-') {
                j += 1;
            } else {
                if let Some(sub) = UNTRUSTED_GIT_SUBCOMMANDS.iter().find(|s| **s == t) {
                    let rest: Vec<&str> = tokens[j + 1..]
                        .iter()
                        .take_while(|t| !matches!(**t, "|" | "||" | "&&" | ";") && !t.starts_with('|'))
                        .copied()
                        .collect();
                    if !prints_only_ids(sub, &rest) {
                        return Some(sub);
                    }
                }
                break;
            }
        }
    }
    None
}

/// Whether `git <sub> <rest>` prints only hashes, dates or counts: `rev-list`
/// without a format, or `log`/`show` with a format of such placeholders.
fn prints_only_ids(sub: &str, rest: &[&str]) -> bool {
    // Without `-s`, `git show` prints the diff too.
    if sub == "show" && !rest.iter().any(|t| matches!(*t, "-s" | "--no-patch")) {
        return false;
    }
    let format = rest.iter().enumerate().find_map(|(i, t)| {
        let t = t.trim_matches(['\'', '"']);
        for flag in ["--format", "--pretty"] {
            if let Some(v) = t.strip_prefix(flag) {
                return match v.strip_prefix('=') {
                    Some(v) => Some(v.to_string()),
                    None if v.is_empty() => rest.get(i + 1).map(|v| v.to_string()),
                    None => None,
                };
            }
        }
        None
    });
    match (sub, format) {
        ("rev-list", None) => true,
        ("log" | "show" | "rev-list", Some(f)) => {
            let f = f.trim_matches(['\'', '"']);
            let f = f.strip_prefix("format:").or_else(|| f.strip_prefix("tformat:")).unwrap_or(f);
            f.contains('%') && only_id_placeholders(f)
        }
        _ => false,
    }
}

/// Whether every `%` placeholder of a git pretty format is a hash or a date.
fn only_id_placeholders(format: &str) -> bool {
    const IDS: &[&str] = &[
        "H", "h", "T", "t", "P", "p", "n", "%", "ad", "aD", "ar", "at", "ai", "aI", "as", "ah", "cd", "cD", "cr", "ct", "ci", "cI", "cs",
        "ch",
    ];
    let mut rest = format;
    while let Some(i) = rest.find('%') {
        rest = &rest[i + 1..];
        match IDS.iter().filter(|id| rest.starts_with(**id)).max_by_key(|id| id.len()) {
            Some(id) => rest = &rest[id.len()..],
            None => return false,
        }
    }
    true
}

/// Whether `callee(args)` reads a value from the checked-out workspace:
/// `readFile(...)` or a shell step with `returnStdout: true` running a git
/// metadata command.
fn workspace_source(callee: &Expr, args: &[Arg]) -> Option<(String, &'static Input)> {
    match callee.step_name()? {
        "readFile" => Some(("readFile(...)".into(), script_injection::workspace_file())),
        step if SHELL_STEPS.contains(&step) => {
            let returns_stdout = args.iter().any(|a| {
                matches!(
                    a,
                    Arg::Named {
                        key,
                        value: Expr::Ident { name, .. },
                        ..
                    } if key == "returnStdout" && name == "true"
                )
            });
            if !returns_stdout {
                return None;
            }
            let script = args.iter().find_map(|a| match a {
                Arg::Named { key, value, .. } if key == "script" => Some(value),
                Arg::Pos(e) => Some(e),
                _ => None,
            })?;
            let Expr::Str { value, .. } = script else { return None };
            invokes_untrusted_git(value).map(|sub| (format!("git {sub} output"), script_injection::workspace_git()))
        }
        _ => None,
    }
}
