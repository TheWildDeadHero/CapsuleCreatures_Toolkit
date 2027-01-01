//! The folder renders are written to: the game's build folder, or one in the user's cache.

use std::path::{Path, PathBuf};

use crate::compilers::manifest_paths::resolved;

/// The environment variable that names another folder.
const FOLDER_VARIABLE: &str = "CAPSULE_STUDIO_AUDIO_CACHE";

/// Environment variables with the user's cache folder.
const USER_CACHES: [&str; 2] = ["XDG_CACHE_HOME", "LOCALAPPDATA"];

/// The folder in the user's cache.
const OWN_FOLDER: &str = "capsule-studio";

/// Folders above a manifest that can be its game's.
const GAME_DEPTH: usize = 6;

/// Digits of the hash a manifest's folder in the user's cache is named with.
const HASH_DIGITS: usize = 12;

/// The folder of the game a manifest is part of: the nearest above it with a project.
fn game_folder(manifest: &Path) -> Option<PathBuf> {
   let folders = manifest.ancestors().skip(1).take(GAME_DEPTH);
   let mut games = folders.filter(|folder| folder.join("reference").join("project.json").is_file());
   games.next().map(Path::to_path_buf)
}

/// Where the renders of a manifest go.
pub fn cache_folder(manifest: &Path) -> PathBuf {
   let given = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
   let home = || given("HOME").or_else(|| given("USERPROFILE")).map(PathBuf::from);

   if let Some(folder) = given(FOLDER_VARIABLE) {
      let folder = PathBuf::from(folder);
      return match (folder.strip_prefix("~"), home()) {
         (Ok(rest), Some(home)) => home.join(rest),
         _ => folder,
      };
   }

   let manifest = resolved(manifest);

   if let Some(game) = game_folder(&manifest) {
      return game.join("build").join("audio-studio");
   }

   let caches = USER_CACHES.iter().find_map(|name| given(name)).map(PathBuf::from);
   let cache = caches
      .or_else(|| Some(home()?.join(".cache")))
      .unwrap_or_else(std::env::temp_dir);
   let hash = sha1_text(manifest.to_string_lossy().as_bytes());
   cache
      .join(OWN_FOLDER)
      .join(format!("audio-{}", &hash[..HASH_DIGITS]))
}

/// The SHA-1 hash of bytes as hex digits. It only names folders, as the desktop editor names them.
fn sha1_text(bytes: &[u8]) -> String {
   const START: [u32; 5] = [0x6745_2301, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476, 0xC3D2_E1F0];
   const ROUND_CONSTANTS: [u32; 4] = [0x5A82_7999, 0x6ED9_EBA1, 0x8F1B_BCDC, 0xCA62_C1D6];
   const BLOCK: usize = 64;
   const ROUNDS: usize = 80;
   const LENGTH_BYTES: usize = size_of::<u64>();
   let mut message = bytes.to_vec();
   message.push(0x80);
   let padded = (message.len() + LENGTH_BYTES).next_multiple_of(BLOCK) - LENGTH_BYTES;
   message.resize(padded, 0);
   message.extend((bytes.len() as u64 * u64::from(u8::BITS)).to_be_bytes());
   let mut state = START;

   for block in message.as_chunks::<BLOCK>().0 {
      let words = block
         .as_chunks::<4>()
         .0
         .iter()
         .map(|word| u32::from_be_bytes(*word));
      let mut words: Vec<u32> = words.collect();

      for at in words.len()..ROUNDS {
         let mixed = words[at - 3] ^ words[at - 8] ^ words[at - 14] ^ words[at - 16];
         words.push(mixed.rotate_left(1));
      }

      let [mut a, mut b, mut c, mut d, mut e] = state;

      for (round, word) in words.into_iter().enumerate() {
         let quarter = round / (ROUNDS / ROUND_CONSTANTS.len());
         let chosen = match quarter {
            0 => (b & c) | (!b & d),
            2 => (b & c) | (b & d) | (c & d),
            _ => b ^ c ^ d,
         };
         let next = a
            .rotate_left(5)
            .wrapping_add(chosen)
            .wrapping_add(e)
            .wrapping_add(ROUND_CONSTANTS[quarter])
            .wrapping_add(word);
         (e, d, c, b, a) = (d, c, b.rotate_left(30), a, next);
      }

      for (sum, value) in state.iter_mut().zip([a, b, c, d, e]) {
         *sum = sum.wrapping_add(value);
      }
   }

   state.iter().map(|word| format!("{word:08x}")).collect()
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn hashes_as_others_do() {
      assert_eq!(sha1_text(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
      let long = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
      assert_eq!(sha1_text(long), "84983e441c3bd26ebaae4aa1f95129e5e54670f1");
   }
}
