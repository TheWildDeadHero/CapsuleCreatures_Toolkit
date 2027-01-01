//! The Studio's window as data: its pages, forms, canvases, menus and questions. ProjectLapis and ProjectCarnelian
//! show it with their own controls and pass on what the user does.

pub mod assets;
pub mod audio;
pub mod battle;
mod bestiary;
pub mod build;
pub mod canvas;
pub mod data_view;
pub mod form;
mod game;
mod json_text;
pub mod launch;
mod map_contents;
pub mod maps;
pub mod native;
mod notebook;
pub mod page;
mod pages;
pub mod plugins;
pub mod project;
pub mod recorder;
pub mod scripts;
mod settings;
pub mod start;
mod window;
pub mod worlds;

pub use canvas::{Button, Canvas, Draw, DrawKind, Paint, Pointer, Rect, Scroll};
pub use form::{
   CellForm, Choice, Element, Input, KEY_MARK, Kind, Mark, MarkStyle, MenuItem, Picture, Reveal, Row, Side,
   Symbol, Tone,
};
pub use game::{GAME_FILES, Game, GameRef};
pub use native::{Dock, Layout, Pane, Part, Place, Role, View};
pub use notebook::{Notebook, accepted};
pub use page::{Answer, Ask, AskKind, Completion, Page, Sound, SoundChange};
pub use settings::Settings;
pub use window::{PageLabel, StudioWindow};
