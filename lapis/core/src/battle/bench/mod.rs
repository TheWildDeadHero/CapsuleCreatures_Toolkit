//! The battle test bench: scenarios of a game's `bench` folder, run through the engine's own battle code.
//!
//! A bench is a program of the engine built with one game's battle data, so it does exactly what the game does. It is
//! configured once in the game's build folder and only what changed is built again. A build and a run happen in child
//! processes on a thread of their own ([`runner`]); everything they need is copied first ([`runner::BenchPlan`]), so
//! the documents stay with the window.

pub mod form_text;
pub mod generators;
pub mod results;
pub mod runner;
pub mod scenario_checks;
pub mod scenario_edits;
pub mod scenarios;
pub mod toolchain;

/// Schema of a scenario.
pub const SCENARIO_SCHEMA: &str = "capsule.bench/1";

/// The generator of the engine, which a run uses unless told otherwise.
pub const DEFAULT_GENERATOR: &str = "default";

/// A run that ends with the battle.
pub const STOP_END: &str = "end";
