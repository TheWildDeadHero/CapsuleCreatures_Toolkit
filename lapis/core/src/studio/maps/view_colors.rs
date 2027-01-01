//! The colors the map views draw with, the Python editor's.

use crate::studio::canvas::Paint;

/// Behind the canvases.
pub const BACKGROUND: Paint = Paint(0xFF1E_1E24);

/// Over cells that show the border.
pub const BORDER_SHADE: Paint = Paint(0x7800_0000);

/// Over the cells of the drag in progress.
pub const STROKE_SHADE: Paint = Paint(0x46FF_FFFF);

/// Lines between cells.
pub const GRID: Paint = Paint(0x3C00_0000);

/// Lines between chunks.
pub const CHUNK_LINE: Paint = Paint(0x8CFF_DC00);

/// Around the cells being picked.
pub const PICK_AREA: Paint = Paint(0xFF50_C8FF);

/// Around what a click would touch, and around picked metatiles.
pub const HOVER: Paint = Paint(0xFFFF_FFFF);

/// Texts on cells.
pub const TEXT: Paint = Paint(0xFFFF_FFFF);

/// Behind the texts on cells.
pub const TEXT_SHADE: Paint = Paint(0xC800_0000);

/// Over blocked cells.
pub const BLOCKED: Paint = Paint(0x6EFF_2828);

/// Over cells with wild encounters.
pub const ENCOUNTER: Paint = Paint(0x6E28_DC50);

/// Over picked metatiles.
pub const PICKED: Paint = Paint(0x3CFF_FFFF);

/// Behind the palette's pictures.
pub const PICTURE_BACK: Paint = Paint(0xFF00_0000);

/// Tints of behaviors by the map's behavior index; they repeat past the list.
pub const BEHAVIORS: [Paint; 8] = [
   Paint(0x6EE6_E632),
   Paint(0x6E32_E66E),
   Paint(0x6E32_AAE6),
   Paint(0x6EE6_6E32),
   Paint(0x6E50_32E6),
   Paint(0x6E6E_E632),
   Paint(0x6E32_E6C8),
   Paint(0x6E32_50E6),
];
