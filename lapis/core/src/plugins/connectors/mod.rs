//! Connectors: the data plugins add to a game's manifests. A connector declares blocks of fields at attach points;
//! the blocks are read, checked and changed here.

pub mod attach;
pub mod checks;
mod declared;
pub mod game;
pub mod loading;
pub mod schema;
pub mod targets;

pub use checks::{Checked, Connector, Problem, Record};
pub use game::{Game, MapCache};
pub use loading::GameConnectors;
pub use schema::{Field, FieldKind};
pub use targets::Target;
