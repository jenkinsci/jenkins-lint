//! The code of a shared library that a pipeline in the same project can
//! call: the steps in vars/*.groovy, by name, and the classes under src/.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::ast::Stmt;
use crate::discover::is_library_dir;
use crate::{lexer, parser};

/// A library: vars/ and the src/ beside it. Its files are read when a
/// pipeline calls them.
#[derive(Debug)]
pub struct Library {
    steps: HashMap<String, File>,
    src: PathBuf,
    /// The files under src/, by class name.
    classes: OnceCell<HashMap<String, Vec<File>>>,
}

/// A file of the library.
#[derive(Debug)]
pub struct File {
    path: PathBuf,
    /// As a message names it: `vars/deploy.groovy`.
    pub name: String,
    /// Under src/, where the class named like the file holds the methods.
    class: bool,
    /// None when it cannot be read or parsed.
    code: OnceCell<Option<Vec<Stmt>>>,
}

/// How many files and directories under src/ are looked at.
const MAX_ENTRIES: usize = 20_000;

impl File {
    fn new(path: PathBuf, name: String, class: bool) -> File {
        File {
            path,
            name,
            class,
            code: OnceCell::new(),
        }
    }

    /// Its statements: of the class named like the file, or of the script.
    pub fn code(&self) -> Option<&[Stmt]> {
        let parse = || {
            let src = std::fs::read_to_string(&self.path).ok()?;
            let (tokens, _) = lexer::tokenize_with_comments(&src).ok()?;
            parser::parse(tokens).ok()
        };
        let stmts = self.code.get_or_init(parse).as_deref()?;
        let stem = self.path.file_stem()?.to_str()?;
        let class = stmts.iter().find_map(|s| match s {
            Stmt::Class { name, body, .. } if self.class && name == stem => Some(body.as_slice()),
            _ => None,
        });
        Some(class.unwrap_or(stmts))
    }
}

impl Library {
    /// The library with this vars/ or src/ directory.
    fn open(dir: &Path) -> Library {
        let root = dir.parent().unwrap_or(dir);
        let paths = std::fs::read_dir(root.join("vars"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path());
        let steps = paths
            .filter(|p| p.extension().is_some_and(|e| e == "groovy"))
            .filter_map(|path| {
                let name = path.file_stem()?.to_str()?.to_string();
                let file = File::new(path, format!("vars/{name}.groovy"), false);
                Some((name, file))
            })
            .collect();
        Library {
            steps,
            src: root.join("src"),
            classes: OnceCell::new(),
        }
    }

    /// vars/<name>.groovy.
    pub fn step(&self, name: &str) -> Option<&File> {
        self.steps.get(name).filter(|f| f.code().is_some())
    }

    /// The file of a class: `org.example.Helper`, or `Helper` when src/ has
    /// one file of that name.
    pub fn class(&self, ty: &str) -> Option<&File> {
        let name = ty.rsplit('.').next()?;
        let files = self.classes.get_or_init(|| classes(&self.src)).get(name)?;
        let file = if ty.contains('.') {
            let path = format!("src/{}.groovy", ty.replace('.', "/"));
            files.iter().find(|f| f.name == path)?
        } else {
            match files.as_slice() {
                [file] => file,
                _ => return None,
            }
        };
        file.code().map(|_| file)
    }
}

/// The .groovy files under src/, by their name without `.groovy`.
fn classes(src: &Path) -> HashMap<String, Vec<File>> {
    let mut out: HashMap<String, Vec<File>> = HashMap::new();
    let mut dirs = vec![(src.to_path_buf(), String::from("src"))];
    let mut seen = 0;
    while let Some((dir, name)) = dirs.pop() {
        if !is_library_dir(&dir) {
            continue;
        }
        let mut entries: Vec<PathBuf> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
        entries.sort();
        for path in entries {
            let Some(file) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            seen += 1;
            if seen > MAX_ENTRIES {
                return out;
            }
            let name = format!("{name}/{file}");
            // A link is not followed: it can lead out of the project.
            let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
            if meta.is_dir() {
                dirs.push((path, name));
            } else if meta.is_file() && path.extension().is_some_and(|e| e == "groovy") {
                let stem = file.trim_end_matches(".groovy").to_string();
                out.entry(stem).or_default().push(File::new(path, name, true));
            }
        }
    }
    out
}

/// The libraries of the files in a run, each read once.
#[derive(Default)]
pub struct Libraries {
    /// By vars/ or src/ directory.
    opened: HashMap<PathBuf, Rc<Library>>,
    /// By the directory of a file.
    nearest: HashMap<PathBuf, Option<Rc<Library>>>,
}

impl Libraries {
    /// The library of a file: the nearest vars/ at or above its directory,
    /// up to the Git root, or the nearest src/ when there is no vars/.
    pub fn of(&mut self, path: &Path) -> Option<Rc<Library>> {
        let full = dunce::canonicalize(path).ok()?;
        let dir = full.parent()?;
        if let Some(known) = self.nearest.get(dir) {
            return known.clone();
        }
        let found = nearest(dir, "vars").or_else(|| nearest(dir, "src"));
        let library = found.map(|v| self.opened.entry(v.clone()).or_insert_with(|| Rc::new(Library::open(&v))).clone());
        self.nearest.insert(dir.to_path_buf(), library.clone());
        library
    }
}

fn nearest(dir: &Path, name: &str) -> Option<PathBuf> {
    for d in dir.ancestors() {
        let found = d.join(name);
        if found.is_dir() && is_library_dir(&found) {
            return Some(found);
        }
        if d.join(".git").exists() {
            break;
        }
    }
    None
}
