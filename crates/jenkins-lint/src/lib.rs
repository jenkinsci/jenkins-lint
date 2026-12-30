//! jenkins-lint checks Jenkinsfiles offline, without a Jenkins controller:
//! Groovy syntax, Declarative Pipeline structure and security rules, with
//! fixes. `--remote` also validates them with a Jenkins server.

pub mod ast;
pub mod baseline;
#[cfg(test)]
mod cases;
pub mod check;
pub mod cli;
pub mod config;
pub mod diag;
pub mod discover;
pub mod lexer;
pub mod library;
pub mod noncps;
pub mod output;
pub mod parser;
pub mod placeholders;
pub mod quoted_variables;
pub mod remote;
pub mod rules;
pub mod sarif;
pub mod scripted;
pub mod shell;
pub mod steps;
pub mod validate;
