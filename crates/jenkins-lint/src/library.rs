//! The steps of a shared library: the vars/*.groovy files that a pipeline
//! in the same project calls by name.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::ast::Stmt;
use crate::discover::is_library_dir;
use crate::{lexer, parser};

/// A vars/ directory. Its files are read when a pipeline calls them.
#[derive(Debug)]
pub struct Library {
    steps: HashMap<String, Step>,
}

#[derive(Debug)]
struct Step {
    path: PathBuf,
    /// None when it cannot be read or parsed.
    code: OnceCell<Option<Vec<Stmt>>>,
}

impl Library {
    fn open(vars: &Path) -> Library {
        let paths = std::fs::read_dir(vars).into_iter().flatten().flatten().map(|e| e.path());
        let steps = paths
            .filter(|p| p.extension().is_some_and(|e| e == "groovy"))
            .filter_map(|path| {
                let name = path.file_stem()?.to_str()?.to_string();
                let code = OnceCell::new();
                Some((name, Step { path, code }))
            })
            .collect();
        Library { steps }
    }

    /// The code of vars/<name>.groovy.
    pub fn step(&self, name: &str) -> Option<&[Stmt]> {
        let step = self.steps.get(name)?;
        let parse = || {
            let src = std::fs::read_to_string(&step.path).ok()?;
            let (tokens, _) = lexer::tokenize_with_comments(&src).ok()?;
            parser::parse(tokens).ok()
        };
        step.code.get_or_init(parse).as_deref()
    }
}

/// The libraries of the files in a run, each read once.
#[derive(Default)]
pub struct Libraries {
    /// By vars/ directory.
    opened: HashMap<PathBuf, Rc<Library>>,
    /// By the directory of a file.
    nearest: HashMap<PathBuf, Option<Rc<Library>>>,
}

impl Libraries {
    /// The library of a file: the nearest vars/ at or above its directory,
    /// up to the Git root.
    pub fn of(&mut self, path: &Path) -> Option<Rc<Library>> {
        let full = dunce::canonicalize(path).ok()?;
        let dir = full.parent()?;
        if let Some(known) = self.nearest.get(dir) {
            return known.clone();
        }
        let vars = vars_of(dir);
        let library = vars.map(|v| self.opened.entry(v.clone()).or_insert_with(|| Rc::new(Library::open(&v))).clone());
        self.nearest.insert(dir.to_path_buf(), library.clone());
        library
    }
}

fn vars_of(dir: &Path) -> Option<PathBuf> {
    for d in dir.ancestors() {
        let vars = d.join("vars");
        if vars.is_dir() && is_library_dir(&vars) {
            return Some(vars);
        }
        if d.join(".git").exists() {
            break;
        }
    }
    None
}
