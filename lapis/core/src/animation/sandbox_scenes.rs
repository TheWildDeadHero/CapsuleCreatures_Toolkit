//! The engine's animation sandbox, shown with its own viewer program: which scenes it has, and their frames.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::compilers::PixelImage;
use crate::compilers::colors::Color5;
use crate::engine;
use crate::error::{Outcome, StudioError};
use crate::refuse;

/// The environment variable that names the viewer.
pub const VIEWER_VARIABLE: &str = "CAPSULE_ANIM_VIEW";
/// The viewer's name without a suffix.
pub const VIEWER_NAME: &str = "capsule_anim_view";
const SCENES_HEADER: &str = "apps/sandbox_anim/src/scenes.h";
/// Frames the viewer writes in one run.
const VIEWER_MAX_FRAMES: usize = 256;
/// Frames read together with the wanted one.
const READ_AHEAD: i64 = 60;
const VIEWER_TIMEOUT: Duration = Duration::from_secs(60);
/// The width of a frame.
pub const FRAME_WIDTH: usize = 240;
/// The height of a frame.
pub const FRAME_HEIGHT: usize = 160;
const PIXEL_BYTES: usize = 2;

/// A scene of the sandbox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scene {
   /// Its number.
   pub index: usize,
   /// Its name.
   pub name: String,
   /// Its first frame.
   pub first: i64,
   /// Its frames.
   pub frames: i64,
}

/// "12 waves (": a scene's number and name in the header's comments.
fn scene_names(text: &str) -> BTreeMap<usize, String> {
   let mut names = BTreeMap::new();

   for (at, _) in text.match_indices(" (") {
      let before = &text[..at];
      let name_at = before
         .rfind(|c: char| !c.is_ascii_lowercase())
         .map_or(0, |last| last + 1);
      let name = &before[name_at..];
      let Some(before) = before[..name_at].strip_suffix(' ') else {
         continue;
      };
      let digits_at = before.rfind(|c: char| !c.is_ascii_digit()).map_or(0, |last| {
         last + before[last..].chars().next().map_or(1, char::len_utf8)
      });
      let is_word = before[..digits_at].ends_with(|c: char| c.is_alphanumeric() || c == '_');

      if let Ok(number) = before[digits_at..].parse()
         && !name.is_empty()
         && !is_word
      {
         names.insert(number, name.to_string());
      }
   }

   names
}

fn constant(text: &str, name: &str) -> Option<i64> {
   let (_, after) = text.split_once(&format!("{name} = "))?;
   after.split_once(';')?.0.trim().parse().ok()
}

/// The sandbox's scenes.
pub fn scenes() -> Vec<Scene> {
   const SCENES: i64 = 4;
   const SCENE_FRAMES: i64 = 180;
   let read = || std::fs::read_to_string(engine::root().ok()?.join(SCENES_HEADER)).ok();
   let text = read().unwrap_or_default();
   let frames = constant(&text, "kSceneFrames").unwrap_or(SCENE_FRAMES);
   let names = scene_names(&text);
   (0..constant(&text, "kScenes").unwrap_or(SCENES))
      .map(|at| Scene {
         index: at as usize,
         name: names
            .get(&(at as usize))
            .cloned()
            .unwrap_or_else(|| format!("scene {at}")),
         first: at * frames + 1,
         frames,
      })
      .collect()
}

/// The viewer programs that may exist: the one the environment names, then the ones in the engine's build folders.
fn viewer_candidates() -> Vec<PathBuf> {
   const BUILD_DEPTH: usize = 3;
   let mut found: Vec<PathBuf> = std::env::var_os(VIEWER_VARIABLE)
      .filter(|value| !value.is_empty())
      .map(PathBuf::from)
      .into_iter()
      .collect();
   let Ok(root) = engine::root() else {
      return found;
   };
   let children = |folder: &Path| {
      let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
      let mut paths: Vec<PathBuf> = entries.map(|entry| entry.path()).collect();
      paths.sort();
      paths
   };
   let builds = children(&root).into_iter().filter(|path| {
      path.is_dir()
         && path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with("build"))
   });

   for build in builds {
      let mut level = vec![build];

      for _ in 0..BUILD_DEPTH {
         let below: Vec<PathBuf> = level.iter().flat_map(|folder| children(folder)).collect();
         found.extend(
            below
               .iter()
               .filter(|path| path.file_stem().is_some_and(|stem| stem == VIEWER_NAME))
               .cloned(),
         );
         level = below.into_iter().filter(|path| path.is_dir()).collect();
      }
   }

   found
}

#[cfg(unix)]
fn is_program(path: &Path) -> bool {
   use std::os::unix::fs::PermissionsExt;
   const ANY_EXECUTE: u32 = 0o111;
   path
      .metadata()
      .is_ok_and(|found| found.is_file() && found.permissions().mode() & ANY_EXECUTE != 0)
}

#[cfg(not(unix))]
fn is_program(path: &Path) -> bool {
   path.is_file()
}

/// The viewer program, if one was built.
pub fn find_viewer() -> Option<PathBuf> {
   viewer_candidates().into_iter().find(|path| is_program(path))
}

/// Reads frames from the viewer and keeps them.
pub struct Viewer {
   program: PathBuf,
   frames: BTreeMap<i64, Vec<u8>>,
}

impl Viewer {
   /// A viewer program.
   pub fn new(program: &Path) -> Outcome<Self> {
      if !program.is_file() {
         refuse!("{}: no such program", file_name(program));
      }

      Ok(Self {
         program: program.to_path_buf(),
         frames: BTreeMap::new(),
      })
   }

   /// The program.
   pub fn program(&self) -> &Path {
      &self.program
   }

   /// A frame's picture; the next ones are read with it.
   pub fn frame(&mut self, number: i64) -> Outcome<PixelImage> {
      if !self.frames.contains_key(&number) {
         self.read(number..number + READ_AHEAD)?;
      }

      let mut picture = PixelImage::new(FRAME_WIDTH, FRAME_HEIGHT);
      let pixels = self.frames.get(&number).map_or(&[][..], Vec::as_slice);

      for (at, pair) in pixels.as_chunks::<PIXEL_BYTES>().0.iter().enumerate() {
         let color = Color5::from_bgr555(u16::from_le_bytes(*pair));
         picture.set(at % FRAME_WIDTH, at / FRAME_WIDTH, color.expanded());
      }

      Ok(picture)
   }

   fn read(&mut self, numbers: std::ops::Range<i64>) -> Outcome<()> {
      const FRAME_BYTES: usize = FRAME_WIDTH * FRAME_HEIGHT * PIXEL_BYTES;
      let wanted: Vec<i64> = numbers
         .filter(|number| *number >= 1 && !self.frames.contains_key(number))
         .collect();

      for chunk in wanted.chunks(VIEWER_MAX_FRAMES) {
         let raw = self.write_frames(chunk)?;

         if raw.len() != FRAME_BYTES * chunk.len() {
            refuse!(
               "the viewer wrote {} bytes for {} frames ({FRAME_BYTES} each)",
               raw.len(),
               chunk.len()
            );
         }

         let pictures = raw
            .as_chunks::<FRAME_BYTES>()
            .0
            .iter()
            .map(|picture| picture.to_vec());
         self.frames.extend(chunk.iter().copied().zip(pictures));
      }

      Ok(())
   }

   fn write_frames(&self, numbers: &[i64]) -> Outcome<Vec<u8>> {
      let folder = std::env::temp_dir().join(format!("capsule_anim_view_{}", std::process::id()));
      let failed = |e: std::io::Error| StudioError::new(format!("{}: {e}", file_name(&self.program)));
      std::fs::create_dir_all(&folder).map_err(failed)?;
      let file = folder.join("frames.raw");
      let list: Vec<String> = numbers.iter().map(i64::to_string).collect();
      let mut command = Command::new(&self.program);
      command.args(["--frames", &list.join(","), "--out"]).arg(&file);
      let result = self.run(command).and_then(|(status, text)| {
         if status != Some(0) || !file.is_file() {
            refuse!(
               "{} failed ({}): {}",
               file_name(&self.program),
               status.unwrap_or(-1),
               text.trim()
            );
         }

         std::fs::read(&file).map_err(failed)
      });
      let _ = std::fs::remove_dir_all(&folder);
      result
   }

   /// Runs the viewer's own check: whether it passed, and what it said.
   pub fn check(&self) -> Outcome<(bool, String)> {
      let mut command = Command::new(&self.program);
      command.arg("--check");
      let (status, text) = self.run(command)?;
      Ok((status == Some(0), text.trim().to_string()))
   }

   /// Runs the program to its end, or stops it after a minute. Gives its status and everything it wrote.
   fn run(&self, mut command: Command) -> Outcome<(Option<i32>, String)> {
      const POLL: Duration = Duration::from_millis(5);
      let name = file_name(&self.program);
      let failed = |e: std::io::Error| StudioError::new(format!("{name}: {e}"));
      let mut child = command
         .stdin(Stdio::null())
         .stdout(Stdio::piped())
         .stderr(Stdio::piped())
         .spawn()
         .map_err(failed)?;
      let readers = [
         child
            .stdout
            .take()
            .map(|pipe| Box::new(pipe) as Box<dyn Read + Send>),
         child
            .stderr
            .take()
            .map(|pipe| Box::new(pipe) as Box<dyn Read + Send>),
      ]
      .map(|pipe| {
         std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.map(|mut pipe| pipe.read_to_end(&mut bytes));
            String::from_utf8_lossy(&bytes).into_owned()
         })
      });
      let start = Instant::now();
      let status = loop {
         match child.try_wait().map_err(failed)? {
            Some(status) => break status,
            None if start.elapsed() > VIEWER_TIMEOUT => {
               let _ = child.kill();
               let _ = child.wait();
               refuse!(
                  "{name}: it did not end after {} seconds",
                  VIEWER_TIMEOUT.as_secs()
               );
            }
            None => std::thread::sleep(POLL),
         }
      };
      let texts = readers.map(|reader| reader.join().unwrap_or_default());
      Ok((status.code(), texts.concat()))
   }
}

fn file_name(path: &Path) -> String {
   path
      .file_name()
      .unwrap_or_default()
      .to_string_lossy()
      .into_owned()
}
