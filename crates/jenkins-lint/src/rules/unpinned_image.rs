//! `unpinned-image`: a container image without a fixed version.
//!
//! `agent { docker { image 'maven' } }` pulls `maven:latest`, which is
//! whatever the image's publisher pushed last. A tag such as `maven:3.9.9`
//! is better, but its publisher can still move it. Only a digest,
//! `maven:3.9.9@sha256:...`, names one image.

use std::collections::HashMap;

use super::taint::is_docker;
use super::{Confidence, Finding, Persona, Rule, Severity};
use crate::ast::{visit, Arg, Expr, Node, Stmt};
use crate::diag::{Pos, Span};

pub static RULE: Rule = Rule {
    id: "unpinned-image",
    summary: "A container image is used without a tag, with latest, or without a digest",
    severity: Severity::Medium,
};

/// How fixed an image reference is.
#[derive(Debug, PartialEq)]
enum Version<'a> {
    /// No tag: Docker pulls `latest`.
    Untagged,
    Latest,
    /// A tag other than `latest`, without a digest.
    Tag(&'a str),
    /// A digest, `@sha256:...`, with or without a tag.
    Digest,
}

fn version(image: &str) -> Version<'_> {
    if image.contains('@') {
        return Version::Digest;
    }
    // The tag follows the last `:` of the last path component, so that a
    // registry's port, `localhost:5000/maven`, is not taken for one.
    let name = image.rsplit('/').next().unwrap_or(image);
    match name.split_once(':') {
        Some((_, "latest")) => Version::Latest,
        Some((_, tag)) if !tag.is_empty() => Version::Tag(tag),
        _ => Version::Untagged,
    }
}

pub fn check(stmts: &[Stmt]) -> Vec<Finding> {
    let mut built = Built::default();
    find_built(stmts, &mut built);
    check_with(stmts, &built)
}

fn check_with(stmts: &[Stmt], built: &Built) -> Vec<Finding> {
    let mut findings = Vec::new();
    // `docker.image('app').push()` pulls nothing, and `.pull()` always does.
    let (mut pushed, mut pulled) = (Vec::new(), Vec::new());
    visit(stmts, &mut |node| {
        let e = match node {
            Node::Expr(e) => e,
            Node::Stmt(Stmt::Class { body, .. }) => {
                findings.extend(check_with(body, built));
                return;
            }
            _ => return,
        };
        if let Expr::Prop { obj, name, .. } = e {
            match name.as_str() {
                "push" | "tag" => pushed.push(obj.pos()),
                "pull" => pulled.push(obj.pos()),
                _ => {}
            }
        }
        // `docker.image('maven').inside { }`
        if let Expr::Call { callee, args, pos, .. } = e {
            if matches!(callee.as_ref(), Expr::Prop { obj, name, .. }
                if name == "image" && is_docker(obj))
            {
                if let Some(Arg::Pos(image)) = args.first().filter(|_| !pushed.contains(pos)) {
                    if pulled.contains(pos) || !built.has(image) {
                        report(image, pos.line, "docker.image(...)", &mut findings);
                    }
                }
                return;
            }
        }
        let Some(section) = e.step_section() else { return };
        match section.name {
            // Declarative: `agent { docker 'maven' }` and
            // `agent { docker { image 'maven' } }`.
            "agent" => {
                for s in section.body.unwrap_or_default() {
                    let Some(docker) = s.section().filter(|s| s.name == "docker") else {
                        continue;
                    };
                    if let Some(Arg::Pos(image)) = docker.args.first().filter(|a| !built.has_arg(a)) {
                        report(image, docker.pos.line, "a docker agent", &mut findings);
                    }
                    let settings = docker.body.unwrap_or_default();
                    let always = settings.iter().any(always_pull);
                    for s in settings {
                        if let Some(Arg::Pos(image)) = s
                            .section()
                            .filter(|s| s.name == "image")
                            .and_then(|s| s.args.first().copied())
                            .filter(|a| always || !built.has_arg(a))
                        {
                            report(image, s.pos().line, "a docker agent", &mut findings);
                        }
                    }
                }
            }
            "withDockerContainer" => {
                let image = section.args.iter().find_map(|arg| match arg {
                    Arg::Pos(value) => Some(value),
                    Arg::Named { key, value, .. } => (key == "image").then_some(value),
                });
                if let Some(image) = image.filter(|image| !built.has(image)) {
                    report(image, section.pos.line, "withDockerContainer", &mut findings);
                }
            }
            // Kubernetes plugin: `containerTemplate(name: 'maven', image: 'maven')`.
            "containerTemplate" => {
                for a in &section.args {
                    if let Arg::Named { key, value, .. } = a {
                        if key == "image" {
                            report(value, section.pos.line, "a containerTemplate", &mut findings);
                        }
                    }
                }
            }
            _ => {}
        }
    });
    findings
}

/// The images that the file builds itself.
#[derive(Default)]
struct Built {
    /// Name, tag, and where. The tag is None when a variable holds it.
    images: Vec<(String, Option<String>, Pos)>,
    /// The label of the node that each string is on. None when not known.
    nodes: HashMap<Pos, Option<String>>,
    /// The class method that each string is in. Methods can run in any order.
    methods: HashMap<Pos, Pos>,
}

impl Built {
    /// Whether the file built `image` earlier, and not on a node with
    /// another label.
    fn has(&self, image: &Expr) -> bool {
        let Expr::Str {
            value, interp: false, pos, ..
        } = image
        else {
            return false;
        };
        let Some((name, tag)) = name_and_tag(value) else { return false };
        self.images.iter().any(|(n, t, at)| {
            *n == name
                && (*t == tag || (t.is_none() && tag.as_deref() != Some("latest")))
                && (self.other_method(at, pos) || (at.line, at.col) < (pos.line, pos.col))
                && self.same_node(at, pos)
        })
    }

    /// Whether `used` is in a class, and `built` is not in the same method.
    fn other_method(&self, built: &Pos, used: &Pos) -> bool {
        self.methods.get(used).is_some_and(|m| self.methods.get(built) != Some(m))
    }

    fn has_arg(&self, arg: &Arg) -> bool {
        matches!(arg, Arg::Pos(image) if self.has(image))
    }

    fn same_node(&self, a: &Pos, b: &Pos) -> bool {
        match (self.nodes.get(a), self.nodes.get(b)) {
            (Some(Some(a)), Some(Some(b))) => a == b,
            _ => true,
        }
    }

    /// Outer nodes come first, so an inner one replaces their label.
    fn add_node(&mut self, label: Option<String>, body: &[Stmt]) {
        self.nodes.extend(strings(body).into_iter().map(|pos| (pos, label.clone())));
    }

    fn add(&mut self, image: &str, pos: Pos) {
        if let Some((name, tag)) = name_and_tag(image) {
            self.images.push((name, tag, pos));
        }
    }
}

/// `('org/app', '1')` for `org/app:1`. No tag means `latest`, and a tag with
/// a variable is None. None when a variable is in the name.
fn name_and_tag(image: &str) -> Option<(String, Option<String>)> {
    let fixed = &image[..image.find(['$', '%']).unwrap_or(image.len())];
    let last = fixed.rfind('/').map_or(0, |i| i + 1);
    let (name, tag) = match fixed[last..].find(':') {
        Some(i) => (&fixed[..last + i], Some(&fixed[last + i + 1..])),
        None => (fixed, Some("latest")),
    };
    let variable = fixed.len() < image.len();
    if name.len() == last || (variable && name.len() == fixed.len()) {
        return None;
    }
    Some((name.to_string(), tag.filter(|_| !variable).map(String::from)))
}

/// `app` in `docker.build('app:1')` and in `sh 'docker build -t app .'`.
fn find_built(stmts: &[Stmt], out: &mut Built) {
    visit(stmts, &mut |node| {
        if let Node::Stmt(Stmt::Class { body, .. }) = node {
            for s in body {
                out.methods
                    .extend(strings(std::slice::from_ref(s)).into_iter().map(|pos| (pos, s.pos())));
            }
            find_built(body, out);
        }
        let Node::Expr(e @ Expr::Call { callee, args, .. }) = node else {
            return;
        };
        if let (Expr::Prop { obj, name, .. }, Some(Arg::Pos(Expr::Str { value, pos, .. }))) = (callee.as_ref(), args.first()) {
            if name == "build" && is_docker(obj) {
                out.add(value, *pos);
            }
        }
        let Some(section) = e.step_section() else { return };
        match (section.name, section.body) {
            ("sh" | "bat" | "powershell" | "pwsh", None) => {
                let script = section.args.iter().find_map(|a| match a {
                    Arg::Pos(v) => Some(v),
                    Arg::Named { key, value, .. } => (key == "script").then_some(value),
                });
                if let Some(Expr::Str { value, pos, .. }) = script {
                    for line in value.replace("\\\n", " ").lines() {
                        line.split(['&', '|', ';']).flat_map(build_tags).for_each(|t| out.add(t, *pos));
                    }
                }
            }
            ("node", Some(body)) => {
                let label = match section.args.first() {
                    Some(Arg::Pos(Expr::Str { value, .. })) => Some(value.clone()),
                    _ => None,
                };
                out.add_node(label, body);
            }
            ("pipeline" | "stage", Some(body)) => {
                if let Some(agent) = body.iter().find(|s| s.section().is_some_and(|s| s.name == "agent")) {
                    out.add_node(label(agent), body);
                }
            }
            _ => {}
        }
    });
}

/// `x` in `agent { label 'x' }` and `agent { docker { label 'x' } }`.
fn label(agent: &Stmt) -> Option<String> {
    let mut out = None;
    visit(std::slice::from_ref(agent), &mut |node| {
        let Node::Expr(e) = node else { return };
        if let Some(section) = e.section().filter(|s| s.name == "label") {
            if let Some(Arg::Pos(Expr::Str { value, .. })) = section.args.first() {
                out = Some(value.clone());
            }
        }
    });
    out
}

/// `alwaysPull true` in a docker agent, which pulls a built image too.
fn always_pull(setting: &Stmt) -> bool {
    setting
        .section()
        .is_some_and(|s| s.name == "alwaysPull" && matches!(s.args.first(), Some(Arg::Pos(Expr::Ident { name, .. })) if name == "true"))
}

fn strings(body: &[Stmt]) -> Vec<Pos> {
    let mut out = Vec::new();
    visit(body, &mut |node| {
        if let Node::Expr(Expr::Str { pos, .. }) = node {
            out.push(*pos);
        }
    });
    out
}

/// The tags that one shell command gives to the image it builds.
fn build_tags(command: &str) -> Vec<&str> {
    let mut words = command
        .split_whitespace()
        .skip_while(|w| matches!(*w, "sudo" | "time" | "if" | "then" | "!") || w.contains('='));
    let build = words.next() == Some("docker")
        && words.find(|w| !w.starts_with('-') && !matches!(*w, "buildx" | "image" | "builder")) == Some("build");
    let mut tags = Vec::new();
    while let Some(word) = words.next().filter(|_| build) {
        match word.strip_prefix("--tag=") {
            Some(tag) => tags.push(tag),
            None if word == "-t" || word == "--tag" => tags.extend(words.next()),
            None => {}
        }
    }
    tags.iter().map(|t| t.trim_matches(['"', '\''])).collect()
}

fn report(image: &Expr, stmt_line: usize, used_by: &str, findings: &mut Vec<Finding>) {
    // An image that Groovy computes is not known here.
    let Expr::Str {
        value, interp: false, pos, ..
    } = image
    else {
        return;
    };
    // `image '$IMAGE'`: a variable that something expands later.
    if value.contains('$') {
        return;
    }
    let base = value.split('@').next().unwrap_or(value);
    let name = match base.rsplit_once('/') {
        Some((repo, last)) => format!("{repo}/{}", last.split(':').next().unwrap_or(last)),
        None => base.split(':').next().unwrap_or(base).to_string(),
    };
    let fix = format!("'{name}:<version>@sha256:<digest>'");
    let (severity, confidence, persona, message) = match version(value) {
        Version::Digest => return,
        Version::Untagged => (
            Severity::Medium,
            Confidence::High,
            Persona::Regular,
            format!(
                "{value} has no tag, so {used_by} pulls {name}:latest, which changes whenever its publisher \
                 pushes: builds can break or run code nobody reviewed. Pin a version tag and a digest, as in {fix}."
            ),
        ),
        Version::Latest => (
            Severity::Medium,
            Confidence::High,
            Persona::Regular,
            format!(
                "{value} is the latest tag, which changes whenever its publisher pushes: builds can break or \
                 run code nobody reviewed. Pin a version tag and a digest, as in {fix}."
            ),
        ),
        Version::Tag(tag) => (
            Severity::Low,
            Confidence::High,
            Persona::Pedantic,
            format!(
                "{value} has the tag {tag} but no digest, and its publisher can move a tag to another image. \
                 Add the digest, as in '{value}@sha256:<digest>'."
            ),
        ),
    };
    findings.push(Finding {
        rule: RULE.id,
        severity,
        confidence,
        persona,
        message,
        span: Span {
            start: *pos,
            // The quotes and the text between them, for an image on one line.
            end: Pos {
                col: pos.col + value.chars().count() + 2,
                ..*pos
            },
        },
        stmt_line,
        fix: None,
        related: Vec::new(),
        help: None,
    });
}

#[cfg(test)]
mod tests {
    use super::{build_tags, name_and_tag, version, Version};

    #[test]
    fn versions() {
        assert_eq!(version("maven"), Version::Untagged);
        assert_eq!(version("maven:"), Version::Untagged);
        assert_eq!(version("localhost:5000/maven"), Version::Untagged);
        assert_eq!(version("maven:latest"), Version::Latest);
        assert_eq!(version("ghcr.io/org/tool:latest"), Version::Latest);
        assert_eq!(version("maven:3.9.9"), Version::Tag("3.9.9"));
        assert_eq!(version("localhost:5000/maven:3"), Version::Tag("3"));
        assert_eq!(version("maven@sha256:0123abcd"), Version::Digest);
        assert_eq!(version("maven:3.9.9@sha256:0123abcd"), Version::Digest);
    }

    #[test]
    fn built_images() {
        assert_eq!(build_tags("docker build --pull -t app:1 --tag=web ."), ["app:1", "web"]);
        assert_eq!(build_tags("DOCKER_BUILDKIT=1 sudo docker buildx build -t 'app' ."), ["app"]);
        assert!(build_tags("docker run -t maven mvn build -t node").is_empty());
        assert!(build_tags("# docker build -t maven .").is_empty());
        assert!(build_tags("echo docker build -t maven .").is_empty());
        let tag = |t: &str| Some(t.to_string());
        assert_eq!(name_and_tag("registry:5000/app"), Some(("registry:5000/app".into(), tag("latest"))));
        assert_eq!(name_and_tag("app:ci"), Some(("app".into(), tag("ci"))));
        assert_eq!(name_and_tag("app:${env.BUILD_ID}"), Some(("app".into(), None)));
        assert_eq!(name_and_tag("$REGISTRY/app:1"), None);
    }
}
