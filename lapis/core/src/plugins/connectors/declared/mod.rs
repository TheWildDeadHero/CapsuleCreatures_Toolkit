//! A connector's declarations read without Python: what register(c) attaches, when it is written with plain values,
//! loops and functions. What this cannot read needs the Python editor.

mod fields;
mod lines;
mod run;
mod syntax;
mod values;

pub use run::{Declared, read};
