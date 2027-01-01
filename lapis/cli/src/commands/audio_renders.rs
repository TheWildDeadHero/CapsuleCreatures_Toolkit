//! `capsule-studio audio`: songs, sounds and clips rendered, the driver's state over time, and two sounds at once.

use std::path::Path;
use std::sync::atomic::AtomicBool;

use studio_core::audio::AudioManifest;
use studio_core::audio::previews::Target;
use studio_core::audio::priority::{DEFAULT_FRAMES, Priority};
use studio_core::audio::renders::{
   ClipOptions, DEFAULT_SECONDS, DEFAULT_TAIL, Render, RenderJob, RenderOptions,
};
use studio_core::audio::song_view::silent_tracks;
use studio_core::audio::wave_file;
use studio_core::error::system_message;
use studio_core::json::repr_text;
use studio_core::{Outcome, StudioError, refuse};

use super::audio::{DONE, open};
use crate::parser::{Arguments, Parser, whole_number};

/// Frames of a state that are printed, unless another number is given.
const STATE_FRAMES: usize = 20;

/// What the tables a build can be asked for are called.
const TARGETS: [(&str, Target); 3] = [
   ("hq", Target::FinePreview),
   ("preview", Target::Preview),
   ("table", Target::SavedTable),
];

/// Tracks a song can have are numbered below this.
const MOST_TRACKS: i64 = 256;

fn render_options(command: &mut Parser) {
   command
      .argument("--seconds")
      .whole()
      .default(DEFAULT_SECONDS)
      .help("render at most this long");
   command
      .argument("--tail")
      .whole()
      .default(DEFAULT_TAIL)
      .help("frames after the end");
   command.argument("--mono").flag();
   command
      .argument("--hq")
      .flag()
      .help("the high-quality desktop mix (previews only)");
   command
      .argument("--no-state")
      .dest("state_file")
      .flag_off()
      .help("no state.jsonl");
}

fn clip_options(command: &mut Parser) {
   let clip = ClipOptions::default();
   let options = [
      ("--clip-volume", clip.volume),
      ("--clip-pan", clip.pan),
      ("--clip-pitch", clip.pitch),
      ("--clip-hold", clip.hold),
      ("--clip-release", clip.release),
      ("--clip-chorus", clip.chorus),
      ("--clip-priority", clip.priority),
      ("--clip-offset", clip.offset),
   ];

   for (name, usual) in options {
      command.argument(name).whole().default(usual);
   }
}

/// Adds the commands of renders.
pub fn register(group: &mut Parser) {
   let render = group.command(
      "render",
      "render a song, a sound number or a clip through the engine's audio_render",
   );
   let what = render.group(true);
   render
      .argument("--song")
      .within(what)
      .help("a song key (the editor's current data, on --player or its table player)");
   render
      .argument("--sound")
      .within(what)
      .help("a sound number, name key or song key, on its player");
   render
      .argument("--clip")
      .whole()
      .within(what)
      .help("a clip number (the saved table)");
   render.argument("--player").help("--song: the player's name");
   render
      .argument("--mute")
      .default("")
      .help("--song: tracks to silence, e.g. 0,2-3");
   render
      .argument("--solo")
      .default("")
      .help("--song: tracks to keep (the others are silenced)");
   render
      .argument("--saved")
      .flag()
      .help("--sound: the whole saved table (TABLE target)");
   render_options(render);
   clip_options(render);
   render.argument("--out").help(
      "copy the render's files (out.wav, state.jsonl, tones.txt, segments.bin, summary.json) to this folder",
   );
   render
      .argument("--state")
      .flag()
      .help("also print which track holds each channel over time");
   render.run(render_one);
   let play = group.command("play", "a sound number on its player (render --sound N --saved)");
   play.argument("sound");
   render_options(play);
   play
      .argument("--out")
      .help("copy the render's files to this folder");
   play.run(|given| {
      let audio = open(given)?;
      let number = audio.find_sound(given.text("sound"))? as i64;
      let render = finished(audio.sound_job(number, true, &options(given), &tell)?)?;
      tell_render(&render);
      copy_files(&render, given)
   });
   let state = group.command("state", "a render folder's player state over time (state.jsonl)");
   state.argument("folder");
   state
      .argument("--frame")
      .whole()
      .help("this frame's players, tracks and channels");
   state
      .argument("--frames")
      .whole()
      .default(STATE_FRAMES)
      .help("frames of the channel overview");
   state
      .argument("--every")
      .whole()
      .default(1)
      .help("every Nth frame in the overview");
   state.run(show_state);
   let build = group.command(
      "build",
      "build the audio_render program (the first build compiles the engine's audio core)",
   );
   build
      .argument("--target")
      .choices(TARGETS.map(|(name, _)| name))
      .default("preview");
   build.run(|given| {
      let chosen = given.text("target");
      let target = TARGETS.iter().find(|(name, _)| *name == chosen);
      let target = target.map_or(Target::Preview, |(_, target)| *target);
      open(given)?.try_table(target, &tell)?;
      println!("the renderer is part of this program: nothing else to build");
      Ok(DONE)
   });
   let table = group.command(
      "table",
      "the saved table as the engine compiled it (audio_render --list)",
   );
   table.run(|given| {
      let lines = open(given)?.table_lines(&tell)?;
      println!("{}", lines.join("\n"));
      Ok(DONE)
   });
   register_priority(group);
}

fn register_priority(group: &mut Parser) {
   let priority = group.command(
      "priority",
      "two sounds started a few frames apart: who gets each channel (the C++ core through audio_render --then; the \
       reference model without a toolchain or with --model)",
   );
   priority.argument("first");
   priority.argument("second");
   priority
      .argument("--delay")
      .whole()
      .default(1)
      .help("frames between the starts");
   priority.argument("--frames").whole().default(DEFAULT_FRAMES);
   priority
      .argument("--every")
      .whole()
      .default(0)
      .help("print the channel owners every N frames (0: no)");
   priority
      .argument("--wav")
      .help("write the mix to this WAV (the core's output; the model: the sampled channels)");
   priority
      .argument("--model")
      .flag()
      .help("run the engine's reference model, not the C++ core");
   priority.run(play_two);
}

/// Tells the steps of a render.
fn tell(phase: &str, text: &str) {
   println!("[{phase}] {text}");
}

fn finished(job: RenderJob) -> Outcome<Render> {
   let render = job.run(&AtomicBool::new(false))?;
   tell("done", "done");
   Ok(render)
}

fn options(given: &Arguments) -> RenderOptions {
   RenderOptions {
      seconds: given.whole("seconds"),
      tail: given.whole("tail"),
      is_mono: given.flag("mono"),
      is_fine: given.flag("hq"),
      with_state: given.flag("state_file"),
   }
}

/// The tracks of a list such as "0,2-3".
fn tracks(text: &str) -> Outcome<Vec<usize>> {
   let number = |word: &str| match whole_number(word) {
      Some(number) => Ok(number),
      None => Err(StudioError::new(format!(
         "invalid literal for int() with base 10: {}",
         repr_text(word)
      ))),
   };
   let mut tracks = Vec::new();

   for part in text.split(',').map(str::trim).filter(|part| !part.is_empty()) {
      let (first, last) = match part.split_once('-') {
         Some((first, last)) => (number(first)?, number(last)?),
         None => (number(part)?, number(part)?),
      };
      let numbers = first.max(0)..=last.min(MOST_TRACKS);
      tracks.extend(numbers.filter_map(|track| usize::try_from(track).ok()));
   }

   Ok(tracks)
}

fn render_job(audio: &AudioManifest, given: &Arguments) -> Outcome<RenderJob> {
   let options = options(given);

   if let Some(song) = given.maybe("song") {
      let count = audio.song_code(song)?.tracks.len();
      let muted = silent_tracks(count, &tracks(given.text("solo"))?, &tracks(given.text("mute"))?);
      return audio.song_job(song, given.maybe("player"), muted, &options, &tell);
   }

   if let Some(sound) = given.maybe("sound") {
      let number = audio.find_sound(sound)? as i64;
      return audio.sound_job(number, given.flag("saved"), &options, &tell);
   }

   let clip = ClipOptions {
      volume: given.whole("clip_volume"),
      pan: given.whole("clip_pan"),
      pitch: given.whole("clip_pitch"),
      hold: given.whole("clip_hold"),
      release: given.whole("clip_release"),
      chorus: given.whole("clip_chorus"),
      priority: given.whole("clip_priority"),
      offset: given.whole("clip_offset"),
   };
   audio.clip_job(given.whole("clip"), &clip, &options, &tell)
}

fn tell_render(render: &Render) {
   println!("{}", render.lines().join("\n"));
   println!("wav: {}", render.wav_path().display());
}

fn render_one(given: &Arguments) -> Outcome<u8> {
   let audio = open(given)?;
   let render = finished(render_job(&audio, given)?)?;
   tell_render(&render);

   if given.flag("state") && given.flag("state_file") {
      println!("{}", render.timeline()?.overview(STATE_FRAMES, 1).join("\n"));
   }

   copy_files(&render, given)
}

/// Copies the files of a render to the folder that was given, if one was.
fn copy_files(render: &Render, given: &Arguments) -> Outcome<u8> {
   let Some(out) = given.maybe("out").filter(|out| !out.is_empty()) else {
      return Ok(DONE);
   };
   let out = Path::new(out);
   let failed = |problem, path: &Path| StudioError::new(system_message(&problem, path));
   std::fs::create_dir_all(out).map_err(|problem| failed(problem, out))?;
   let files = std::fs::read_dir(&render.folder).map_err(|problem| failed(problem, &render.folder))?;

   for file in files.filter_map(Result::ok).filter(|file| file.path().is_file()) {
      let copy = out.join(file.file_name());
      std::fs::copy(file.path(), &copy).map_err(|problem| failed(problem, &copy))?;
   }

   println!("files in {}", out.display());
   Ok(DONE)
}

fn show_state(given: &Arguments) -> Outcome<u8> {
   let render = Render::open(Path::new(given.text("folder")))?;
   let timeline = render.timeline()?;

   if let Some(number) = given.maybe_whole("frame") {
      let place = usize::try_from(number)
         .ok()
         .and_then(|number| number.checked_sub(1));
      let Some(state) = place.and_then(|place| timeline.frames.get(place)) else {
         refuse!("frame {number}: the render has 1-{}", timeline.frames.len());
      };
      timeline
         .frame_lines(state)
         .iter()
         .for_each(|line| println!("{line}"));
      return Ok(DONE);
   }

   let count = |name: &str| usize::try_from(given.whole(name)).unwrap_or_default();
   println!("{}", render.lines().join("\n"));
   println!(
      "{}",
      timeline.overview(count("frames"), count("every")).join("\n")
   );
   Ok(DONE)
}

fn play_two(given: &Arguments) -> Outcome<u8> {
   let audio = open(given)?;
   let is_model = given.flag("model");
   let first = audio.find_sound(given.text("first"))? as i64;
   let second = audio.find_sound(given.text("second"))? as i64;
   let job = audio.priority_job(
      first,
      second,
      given.whole("delay"),
      given.whole("frames"),
      &|_, _| {},
   )?;
   let priority = job.run(&AtomicBool::new(false))?;
   let source = if is_model {
      "the reference model"
   } else {
      "the C++ core"
   };
   println!("(run in {source})");
   println!("{}", priority.lines().join("\n"));

   if given.whole("every") != 0 {
      print_owners(&priority, given.whole("every"));
   }

   if let Some(path) = given.maybe("wav").filter(|path| !path.is_empty()) {
      let what = if is_model {
         wave_file::write(Path::new(path), priority.rate, &priority.sample_mix()?)?;
         "the sampled channels' mix"
      } else {
         wave_file::write(Path::new(path), priority.rate, &priority.samples)?;
         "the core's output"
      };
      println!("wrote {path} ({what})");
   }

   Ok(DONE)
}

/// Prints who has each channel, every few frames.
fn print_owners(priority: &Priority, every: i64) {
   let heads: Vec<String> = priority
      .channels
      .iter()
      .map(|channel| format!("ch{channel:<3}"))
      .collect();
   println!("frame  {}", heads.join(" "));
   let step = usize::try_from(every).unwrap_or(usize::MAX);

   for (frame, owners) in priority.owners.iter().enumerate().step_by(step) {
      let cells: Vec<String> = owners
         .iter()
         .map(|owner| match owner {
            Some((0, track)) => format!("A{track:<4}"),
            Some((_, track)) => format!("B{track:<4}"),
            None => ".    ".to_string(),
         })
         .collect();
      println!("{frame:5}  {}", cells.join(" "));
   }
}
