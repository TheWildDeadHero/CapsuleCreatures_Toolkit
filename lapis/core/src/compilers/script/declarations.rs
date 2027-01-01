//! What the sources of a game declare, by kind.

use std::collections::HashMap;
use std::rc::Rc;

use indexmap::IndexMap;

use super::diagnostics::Place;
use super::tree::{NativeDeclaration, Operand, Statement, Trigger};

/// Something declared, and where.
#[derive(Clone, Debug)]
pub struct Declared<T> {
   /// Where it stands.
   pub place: Place,
   /// What it is.
   pub value: T,
}

/// The declarations of a kind by name, in their order.
pub type Table<T> = IndexMap<String, Rc<Declared<T>>>;

/// A variable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variable {
   /// "u8", "u16" or "u32".
   pub type_name: String,
   /// Its lifetime.
   pub lifetime: String,
   /// Its bytes.
   pub width: i64,
   /// Its lowest value.
   pub lowest: i64,
   /// Its highest value.
   pub highest: i64,
}

/// Every declaration of a game's scripts.
#[derive(Clone, Debug, Default)]
pub struct Declarations {
   /// Flags, with their lifetimes.
   pub flags: Table<String>,
   /// Variables.
   pub variables: Table<Variable>,
   /// Constants.
   pub constants: Table<i64>,
   /// Functions of the game.
   pub natives: Table<NativeDeclaration>,
   /// Scripts.
   pub scripts: Table<Vec<Statement>>,
   /// Scripts of the maps; a map's name may also name something else.
   pub maps: Table<Vec<Trigger>>,
   /// Named move routes: the words of their steps.
   pub movements: Table<Vec<Vec<String>>>,
   /// Lists of goods.
   pub marts: Table<Vec<Operand>>,
   /// Route steps of the game; a step's number is its place.
   pub steps: Table<()>,
   /// Where each name but the maps' is declared.
   pub places: HashMap<String, Place>,
}

/// The number of a name: its place among the declarations of its kind.
pub fn number_of<T>(table: &Table<T>, name: &str) -> Option<i64> {
   table.get_index_of(name).map(|at| at as i64)
}
