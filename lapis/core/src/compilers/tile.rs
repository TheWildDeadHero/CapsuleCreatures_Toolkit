//! Tiles of 8 x 8 pixels.

/// Pixels per side.
pub const TILE_SIZE: usize = 8;

/// Pixels of a tile.
pub const TILE_PIXELS: usize = TILE_SIZE * TILE_SIZE;

/// Bytes of a 4bpp tile in ROM.
pub const TILE_BYTES: usize = TILE_PIXELS / 2;

/// Map entry bit: drawn flipped left to right.
pub const FLIP_H: u16 = 0x400;

/// Map entry bit: drawn flipped top to bottom.
pub const FLIP_V: u16 = 0x800;

/// A position in a row or column counted from the other end is position ^ FAR.
const FAR: usize = TILE_SIZE - 1;

/// One tile of palette indices, rows first. Tiles with the same pixels are equal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Tile(pub [u8; TILE_PIXELS]);

impl Tile {
   /// The empty tile.
   pub const BLANK: Self = Self([0; TILE_PIXELS]);

   /// The palette index a pixel shows when the tile is drawn with some flip bits.
   pub fn pixel(&self, x: usize, y: usize, flips: u16) -> u8 {
      let column = if flips & FLIP_H != 0 { x ^ FAR } else { x };
      let row = if flips & FLIP_V != 0 { y ^ FAR } else { y };
      self.0[row * TILE_SIZE + column]
   }

   /// The tile's orientations: unflipped, flipped across, down, and both, with their entry bits.
   pub fn orientations(&self) -> [(u16, Self); 4] {
      [0, FLIP_H, FLIP_V, FLIP_H | FLIP_V].map(|flips| (flips, self.flipped(flips)))
   }

   fn flipped(&self, flips: u16) -> Self {
      Self(std::array::from_fn(|i| {
         self.pixel(i % TILE_SIZE, i / TILE_SIZE, flips)
      }))
   }
}
