//! The map editor's page and its canvases.

mod border_view;
pub mod extensions;
mod map_list;
mod map_page;
mod map_view;
mod palette_view;
mod view_colors;

use std::cell::RefCell;
use std::rc::Rc;

pub use extensions::{
   CellMark, CellMarks, HoverText, MapContext, MapExtensions, OverlayExtension, StrokeKind, ToolExtension,
};
pub use map_page::MapPage;

use super::canvas::Rect;
use crate::drawing::{COLUMNS, METATILE};
use crate::editing::MapSession;

/// The session the page and its canvases share.
type SessionRef = Rc<RefCell<MapSession>>;

/// The place of a metatile's picture on the session's sheet.
fn picture_of(session: &MapSession, name: Option<&str>) -> Rect {
   let slot = name.map_or(0, |name| session.atlas().slot_of(name));
   let side = METATILE as f64;
   Rect::new(
      (slot % COLUMNS) as f64 * side,
      (slot / COLUMNS) as f64 * side,
      side,
      side,
   )
}
