//! The effect compiler: the logic of moves, passives, items and conditions, from its sources to the engine's
//! bytecode.
//!
//! `parser` reads a source into a tree (`tree` says how it looks), `formatter` writes one in its canonical form, and
//! [`Compiler`] checks a tree against the names of a battle ([`Catalog`]) and makes a [`Bank`].

mod arithmetic;
mod assembler;
mod bank;
mod budget;
mod catalog;
mod compiler;
mod formatter;
mod handler_ranges;
pub mod hooks;
mod messages;
mod opcodes;
mod parser;
mod primitive_code;
pub mod primitives;
mod pure;
mod ranges;
pub mod references;
mod statements;
mod tokens;
mod tree;
mod tree_path;
mod unit;
mod values;

pub use arithmetic::COMPARISONS;
pub use assembler::{SUBJECT_MASK, SUBJECT_SIDE};
pub use bank::{Bank, BankOwner, BankPoint, BankProgram};
pub use catalog::Catalog;
pub use compiler::{
   Compiler, HANDLER_PER_FOE, HANDLER_POINT, Handler, OWNER_ANNOUNCES, Owner, PROGRAM_ASKS, PROGRAM_DRAWS,
   PROGRAM_YIELDS, PointProgram, Program,
};
pub use formatter::{Formatter, INDENT, format, format_expression, format_id};
pub use handler_ranges::{range_in_handler, statement_blocks};
pub use messages::{Diagnostic, Severity, SourceError};
pub use parser::{Parser, parse, parse_with_positions};
pub use pure::{PureHandler, PureRead, PureReader, PureStatement, PureValue};
pub use tokens::{Token, TokenKind, tokenize};
pub use tree::{SCHEMA_TREE, from_json, from_json_text, owner_tree, to_json, without_positions};
pub use tree_path::{Step, TreePath};
pub use unit::{Unit, compile};

pub(crate) use tree::{POSITION, SOURCE_FILE, owner_key};
