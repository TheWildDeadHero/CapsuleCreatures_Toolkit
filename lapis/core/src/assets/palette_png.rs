//! Palette PNG files read and written with their palette kept as it is.

use std::io::Write;
use std::path::Path;

use flate2::Compression;
use flate2::write::ZlibEncoder;

use crate::compilers::font_compiler::system_message;
use crate::compilers::{IndexedImage, png_file};
use crate::error::{Outcome, StudioError};
use crate::refuse;

/// First bytes of every PNG file.
const SIGNATURE: [u8; 8] = *b"\x89PNG\r\n\x1a\n";
/// Bytes of a number in a PNG file.
const WORD: usize = 4;
/// Bytes of a chunk besides its body: length, type and checksum.
const CHUNK_OVERHEAD: usize = 3 * WORD;
/// Bytes of a palette entry.
const ENTRY_BYTES: usize = 3;

/// The palette parts of a file, byte for byte.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PaletteChunks {
   /// The colors.
   pub colors: Vec<u8>,
   /// The entries' opacity, if the file has it.
   pub opacity: Option<Vec<u8>>,
}

/// Python's text of a file that could not be used.
pub fn file_problem(error: &std::io::Error, path: &Path) -> StudioError {
   StudioError::new(system_message(error, path))
}

/// Reads a palette PNG's palette.
pub fn read_palette(path: &Path) -> Outcome<PaletteChunks> {
   let name = path.file_name().unwrap_or_default().to_string_lossy();
   let bytes = std::fs::read(path).map_err(|e| file_problem(&e, path))?;
   let Some(mut rest) = bytes.strip_prefix(&SIGNATURE) else {
      refuse!("{name}: not a PNG file");
   };
   let mut colors = None;
   let mut opacity = None;

   while let Some((length, after)) = rest.split_first_chunk::<WORD>() {
      let Some((kind, body)) = after.split_first_chunk::<WORD>() else {
         break;
      };
      let length = u32::from_be_bytes(*length) as usize;
      let body = &body[..length.min(body.len())];

      match kind {
         b"PLTE" => colors = Some(body.to_vec()),
         b"tRNS" => opacity = Some(body.to_vec()),
         b"IEND" => break,
         _ => {}
      }

      rest = rest.get(CHUNK_OVERHEAD + length..).unwrap_or_default();
   }

   match colors {
      Some(colors) => Ok(PaletteChunks { colors, opacity }),
      None => refuse!("{name}: not a palette PNG (no PLTE)"),
   }
}

fn write_chunk(file: &mut Vec<u8>, kind: &[u8; WORD], body: &[u8]) {
   let mut checksum = flate2::Crc::new();
   checksum.update(kind);
   checksum.update(body);
   file.extend((body.len() as u32).to_be_bytes());
   file.extend(kind);
   file.extend(body);
   file.extend(checksum.sum().to_be_bytes());
}

/// A picture of palette indices as a PNG file's bytes, 8 bits a pixel.
pub fn encode(image: &IndexedImage, palette: &PaletteChunks) -> Outcome<Vec<u8>> {
   const BYTE_DEPTH: u8 = 8;
   const PALETTE_COLOR: u8 = 3;
   const UNFILTERED: u8 = 0;
   let highest = image.indices.iter().max();

   if highest.is_some_and(|&index| usize::from(index) >= palette.colors.len() / ENTRY_BYTES) {
      refuse!("an index past the palette");
   }

   let mut header = (image.w as u32).to_be_bytes().to_vec();
   header.extend((image.h as u32).to_be_bytes());
   header.extend([BYTE_DEPTH, PALETTE_COLOR, 0, 0, 0]);
   let rows: Vec<u8> = image
      .indices
      .chunks_exact(image.w.max(1))
      .flat_map(|row| std::iter::once(&UNFILTERED).chain(row))
      .copied()
      .collect();
   let mut packed = ZlibEncoder::new(Vec::new(), Compression::default());
   let packed = packed.write_all(&rows).and_then(|()| packed.finish());
   let packed = packed.map_err(|e| StudioError::new(e.to_string()))?;

   let mut file = SIGNATURE.to_vec();
   write_chunk(&mut file, b"IHDR", &header);
   write_chunk(&mut file, b"PLTE", &palette.colors);

   if let Some(opacity) = &palette.opacity {
      write_chunk(&mut file, b"tRNS", opacity);
   }

   write_chunk(&mut file, b"IDAT", &packed);
   write_chunk(&mut file, b"IEND", &[]);
   Ok(file)
}

/// Writes bytes to a file, making its folder.
pub fn write_file(path: &Path, bytes: &[u8]) -> Outcome<()> {
   let folder = path.parent().unwrap_or(Path::new("."));
   std::fs::create_dir_all(folder)
      .and_then(|()| std::fs::write(path, bytes))
      .map_err(|e| file_problem(&e, path))
}

/// Reads a palette PNG as its indices.
pub fn read(path: &Path) -> Outcome<IndexedImage> {
   png_file::read_indices(path)
}
