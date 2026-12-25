//! Core library for PinyinTab.
//!
//! The shell integrations collect the current command-line word and ask this
//! crate for real filesystem candidates. Pinyin is only a query language: the
//! returned value is always the real filename or directory name.

#![forbid(unsafe_code)]

pub mod cli;
pub mod completion;
pub mod context;
mod diagnostics;
mod help;
mod mapper;
mod pronunciation;
mod rules;
mod update;

#[cfg(test)]
mod test_support;

pub use mapper::{Aliases, NameMapper};
