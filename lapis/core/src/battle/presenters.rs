//! What a party's introduction shows: its presenters entering, speaking and leaving.

use std::collections::HashMap;
use std::path::Path;

use super::game_files::existing_file;
use super::kinds::Kind;
use super::members::SHOWN_KEY;
use super::project::BattleProject;
use crate::assets::sprites::smallest_size;
use crate::compilers::battle::CompiledBattle;
use crate::compilers::battle::common::{number, part};
use crate::compilers::battle::presenters::{DEFAULT_MOTION_FRAMES, EDGES, MOTIONS};
use crate::compilers::text_encoder::{MARKUP_CLOSE, MARKUP_OPEN, default_page, expand_terms};
use crate::engine::header_constant;
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json, repr, repr_text};
use crate::refuse;
use crate::texts::code_pages::{page_for, unmapped, without_markup};

/// The side of the foe.
pub const FOE_SIDE: i64 = 1;

/// When a presenter moves: when it enters, when it leaves and when it comes back.
pub const TRACK_CUES: [&str; 3] = ["enter", "exit", "return"];

/// The engine's header with the screen's numbers.
const VIDEO_HEADER: &str = "capsule/hal/video.h";

/// The screen's width, when the header cannot be read.
const DEFAULT_SCREEN_WIDTH: i64 = 240;

/// The screen's height, when the header cannot be read.
const DEFAULT_SCREEN_HEIGHT: i64 = 160;

/// The strongest blend, when the header cannot be read.
const DEFAULT_BLEND_MAX: i64 = 16;

/// Starts a term in a text's markup.
const TERM_MARK: char = '@';

/// The placeholders a presenter's text takes.
const TEXT_ARGUMENTS: [&str; 1] = ["party"];

/// The project manifest's key of the assets.
const ASSETS_KEY: &str = "assets";

/// A sprite's place in one frame of a motion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackFrame {
   /// The frame.
   pub frame: i64,
   /// The left edge.
   pub x: i64,
   /// The top edge.
   pub y: i64,
   /// How much of it shows; 0 is hidden.
   pub alpha: i64,
}

/// The screen's width and height.
pub fn screen_size() -> (i64, i64) {
   (
      header_constant(VIDEO_HEADER, "kScreenWidth", DEFAULT_SCREEN_WIDTH),
      header_constant(VIDEO_HEADER, "kScreenHeight", DEFAULT_SCREEN_HEIGHT),
   )
}

/// The alpha of a sprite that shows fully.
pub fn blend_max() -> i64 {
   header_constant(VIDEO_HEADER, "kBlendMax", DEFAULT_BLEND_MAX)
}

/// A motion in words.
fn motion_text(motion: Option<&Json>, is_entering: bool) -> String {
   let word = |key: &str, missing: &str| {
      motion
         .and_then(|motion| motion.get(key))
         .map_or(missing.to_string(), json::plain)
   };
   let style = word("style", MOTIONS[0]);
   let frames = word("frames", &DEFAULT_MOTION_FRAMES.to_string());

   match style.as_str() {
      "none" => "at once".to_string(),
      "stay" => style,
      "sequence" => format!("sequence {}, {frames} frames", word("sequence", "None")),
      "slide" => {
         let direction = if is_entering { "from" } else { "to" };
         format!("slide {direction} {}, {frames} frames", word("from", EDGES[0]))
      }
      _ => format!("{style}, {frames} frames"),
   }
}

/// A place written as a pair of numbers.
fn point(value: Option<&Json>) -> Option<(i64, i64)> {
   match value?.as_array()?.as_slice() {
      [x, y, ..] => Some((x.as_integer()?, y.as_integer()?)),
      _ => None,
   }
}

/// The sizes of the sprites in the game's asset manifest, by asset key.
pub fn sprite_sizes(battle: &Path) -> HashMap<String, (i64, i64)> {
   let assets = existing_file(battle, ASSETS_KEY)
      .and_then(|path| json::load(&path).ok())
      .unwrap_or_default();
   let size = |asset: &Json| {
      let measure = |key: &str| usize::try_from(asset.integer(key)?).ok();
      let is_sprite = asset.text("kind") == Some("sprite");
      let key = asset.text("key").filter(|_| is_sprite)?;
      let (width, height) = smallest_size(measure("width")?, measure("height")?);
      Some((key.to_string(), (width as i64, height as i64)))
   };
   assets.entries("assets").iter().filter_map(size).collect()
}

impl BattleProject {
   /// Where the presenters of a side stand in a format (without one, the first).
   pub fn stand(&self, format: Option<&str>, side: i64) -> Outcome<(i64, i64)> {
      let formats = self.list(Kind::Formats.key());

      if formats.is_empty() {
         refuse!("there is no format");
      }

      let found = match format {
         Some(name) => self.entry(Kind::Formats, name)?.clone(),
         None => formats[0].clone(),
      };
      let shown = found.get("name").map_or("None".to_string(), json::plain);
      let sides = found.entries("sides");
      let Some(index) = usize::try_from(side).ok().filter(|side| *side < sides.len()) else {
         refuse!("format {shown} has no side {side}");
      };
      let own = found.entries("stands").get(index);
      let first_position = sides[index]
         .as_array()
         .and_then(|side| side.first()?.as_integer());
      let of_layout = || {
         let position = usize::try_from(first_position?).ok()?;
         found.entries("layout").get(position)
      };
      point(own.or_else(of_layout))
         .ok_or_else(|| StudioError::new(format!("format {shown} has no place for side {side}")))
   }

   /// A text as a presenter says it: the game's words and the party's name filled in.
   pub fn presenter_text(&self, text: &str, party: &str) -> Outcome<String> {
      let text = expand_terms(text, "text", Some(&self.terms_table()))?;
      Ok(text.replace("{party}", party))
   }

   /// What is wrong with a presenter's text: terms, placeholders and characters the game's code page lacks.
   pub fn presenter_text_problems(&self, text: &str) -> Vec<String> {
      const PLACE: &str = "text: ";
      let mut problems = Vec::new();
      let expanded = expand_terms(text, "text", Some(&self.terms_table()));

      if let Err(problem) = &expanded {
         let problem = problem.message();
         problems.push(problem.strip_prefix(PLACE).unwrap_or(problem).to_string());
      }

      let mut rest = text;

      while let Some(end) = rest.find(MARKUP_CLOSE) {
         let after = end + MARKUP_CLOSE.len_utf8();

         if let Some(start) = rest[..end].rfind(MARKUP_OPEN) {
            let item = &rest[start..after];
            let inner = &item[MARKUP_OPEN.len_utf8()..item.len() - MARKUP_CLOSE.len_utf8()];

            if !inner.starts_with(TERM_MARK) && !TEXT_ARGUMENTS.contains(&inner) {
               problems.push(format!(
                  "{item}: presenter texts take {{party}} and {{@concept}} only"
               ));
            }
         }

         rest = &rest[after..];
      }

      let page = match page_for(self.battle().path()).or_else(|_| default_page()) {
         Ok(page) => page,
         Err(problem) => {
            problems.push(problem.message().to_string());
            return problems;
         }
      };
      let written = expanded.unwrap_or_else(|_| text.to_string());
      let lacking = unmapped(&page, &without_markup(&written));

      if !lacking.is_empty() {
         let lacking: Vec<String> = lacking.iter().map(|text| repr_text(text)).collect();
         problems.push(format!(
            "not in the code page {}: {}",
            repr_text(&page.id),
            lacking.join(" ")
         ));
      }

      problems
   }

   /// The parties a presenter shows for.
   pub fn parties_with(&self, presenter: &str) -> Vec<String> {
      let parties = self.list(Kind::Parties.key());
      let shows = |party: &&Json| {
         let mut shown = party.entries(SHOWN_KEY).iter();
         shown.any(|own| own.as_text() == Some(presenter))
      };
      let names = parties
         .iter()
         .filter(shows)
         .filter_map(|party| party.text("name"));
      names.map(str::to_string).collect()
   }

   /// What a party's introduction shows, line by line.
   pub fn intro(&self, party: &str, format: Option<&str>, side: i64) -> Outcome<Vec<String>> {
      let record = self.entry(Kind::Parties, party)?.clone();
      let (x, y) = self.stand(format, side)?;
      let shown = record.entries(SHOWN_KEY).iter();
      let presenters: Vec<Json> = shown
         .map(|name| Ok(self.entry(Kind::Presenters, &json::plain(name))?.clone()))
         .collect::<Outcome<_>>()?;
      let name_of = |presenter: &Json| presenter.text("name").unwrap_or_default().to_string();
      let mut lines = vec![format!("{party} (side {side}, presenters stand at {x}, {y})")];

      for presenter in &presenters {
         let (dx, dy) = point(presenter.get("at")).unwrap_or((0, 0));
         let sprite = presenter.get("sprite").filter(|sprite| sprite.is_true());
         lines.push(format!(
            "  {} enters ({}) at {}, {} [{}]",
            name_of(presenter),
            motion_text(presenter.get("enter"), true),
            x + dx,
            y + dy,
            sprite.map_or("no sprite: text only".to_string(), json::plain)
         ));
      }

      let intros = presenters.iter().filter_map(|presenter| {
         let text = presenter.text("intro").filter(|text| !text.is_empty())?;
         Some((name_of(presenter), text))
      });
      let mut has_spoken = false;

      for (name, text) in intros {
         lines.push(format!("  {name}: {}", self.presenter_text(text, party)?));
         has_spoken = true;
      }

      let challenge = self
         .value("messages")
         .and_then(|messages| messages.text("party_challenge").map(str::to_string))
         .filter(|challenge| !has_spoken && !challenge.is_empty());

      if let Some(challenge) = challenge {
         lines.push(format!("  {}", self.presenter_text(&challenge, party)?));
      }

      let mut later = Vec::new();

      for presenter in &presenters {
         let name = name_of(presenter);
         let exit = presenter.get("exit").filter(|exit| exit.as_object().is_some());
         let how = motion_text(exit, false);
         let word = |key: &str| exit.and_then(|exit| exit.text(key));

         if word("style") == Some("stay") {
            later.push(format!("  {name} stays"));
         } else if word("when") == Some("after_intro") {
            lines.push(format!("  {name} leaves after the intro ({how})"));
         } else {
            later.push(format!("  {name} leaves before the first send-out ({how})"));
         }
      }

      lines.extend(later);
      Ok(lines)
   }
}

/// How a presenter's sprite of some size moves for a cue of [`TRACK_CUES`], as the engine moves it. The places are
/// those of its top left corner.
pub fn presenter_track(
   compiled: &CompiledBattle,
   presenter: &str,
   format: Option<&str>,
   side: i64,
   cue: &str,
   size: (i64, i64),
) -> Outcome<Vec<TrackFrame>> {
   if !TRACK_CUES.contains(&cue) {
      refuse!("cue: one of {}", TRACK_CUES.join(", "));
   }

   let position = |list: &str, name: &str| {
      let mut names = compiled.names.entries(list).iter();
      names.position(|own| own.as_text() == Some(name))
   };
   let Some(index) = position("presenters", presenter) else {
      refuse!("no presenter {}", repr_text(presenter));
   };
   let record = &compiled.presenters[index];
   let index = match format {
      None => 0,
      Some(name) => match position("formats", name) {
         Some(index) => index,
         None => refuse!("no format {}", repr_text(name)),
      },
   };
   let formats = &compiled.formats[index];
   let sides = number(formats, "sides");

   if !(0..sides).contains(&side) {
      refuse!("the format has sides 0 to {}", sides - 1);
   }

   let stand = |key: &str| {
      let places = formats.entries(key);
      places.get(side as usize).and_then(Json::as_integer).unwrap_or(0)
   };
   let has_sprite = number(record, "sprite") != 0;
   let (width, height) = if has_sprite { size } else { (0, 0) };
   let x = stand("stand_x") + number(record, "dx") - width / 2;
   let y = stand("stand_y") + number(record, "dy") - height / 2;
   let is_leaving = cue == TRACK_CUES[1];
   let motion = part(record, if is_leaving { "exit" } else { "enter" });
   let style = usize::try_from(number(motion, "style"))
      .ok()
      .and_then(|style| MOTIONS.get(style));
   let Some(style) = style else {
      refuse!("no motion {}", repr(part(motion, "style")));
   };
   let frames = number(motion, "frames");
   let shown = blend_max();
   let place = |frame, x, y, alpha| TrackFrame { frame, x, y, alpha };
   let last_alpha = if is_leaving || !has_sprite { 0 } else { shown };

   if !has_sprite || matches!(*style, "none" | "stay") || frames == 0 {
      let is_shown = has_sprite && (!is_leaving || *style == "stay");
      return Ok(vec![place(0, x, y, if is_shown { shown } else { 0 })]);
   }

   if *style == "sequence" {
      return Ok(vec![place(0, x, y, 0), place(1, x, y, last_alpha)]);
   }

   let mut track = Vec::new();

   if *style == "slide" {
      let (screen_width, screen_height) = screen_size();
      let is_left_half = x + width / 2 < screen_width / 2;
      let edge = usize::try_from(number(motion, "from"))
         .ok()
         .and_then(|edge| EDGES.get(edge));
      let outside = match (edge.copied(), is_left_half) {
         (Some("left"), _) | (Some("side"), true) => (-width, y),
         (Some("right"), _) | (Some("side"), false) => (screen_width, y),
         (Some("top"), _) => (x, -height),
         _ => (x, screen_height),
      };
      let (from, to) = if is_leaving {
         ((x, y), outside)
      } else {
         (outside, (x, y))
      };
      track.extend((0..frames).map(|frame| {
         let between = |from: i64, to: i64| from + (to - from) * frame / frames;
         place(frame, between(from.0, to.0), between(from.1, to.1), shown)
      }));
   } else {
      track.extend((0..frames).map(|frame| {
         let weight = shown * frame / frames;
         place(frame, x, y, if is_leaving { shown - weight } else { weight })
      }));
   }

   track.push(place(frames, x, y, last_alpha));
   Ok(track)
}
