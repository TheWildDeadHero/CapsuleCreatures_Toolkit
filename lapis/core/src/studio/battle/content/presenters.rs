//! The panel of the presenters: their sprite, how they enter and leave, what they say, and how that looks.

use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use crate::battle::Kind as ListKind;
use crate::battle::presenters::{FOE_SIDE, blend_max, presenter_track, screen_size, sprite_sizes};
use crate::compilers::battle::CompiledBattle;
use crate::compilers::battle::common::{I8_MAX, I8_MIN, U8_MAX, number};
use crate::compilers::battle::presenters::{
   DEFAULT_MOTION_FRAMES, EDGES, EXIT_MOMENTS, MOTIONS, PRESENTER_TEXTS, STILL_MOTIONS,
};
use crate::compilers::manifest_paths::{relative_to_folder, resolved};
use crate::error::Outcome;
use crate::json::Json;
use crate::studio::battle::presenter_view::{Frame, PresenterView, Stage};
use crate::studio::battle::{
   BattleSession, Desk, EntryList, NONE_TEXT, Panel, choice_of, chosen, column, row,
};
use crate::studio::canvas::Canvas;
use crate::studio::form::{Element, Input, Kind};
use crate::studio::page::{Answer, Ask, AskKind};

/// What the preview plays: what the user reads and the engine's cues.
const PREVIEWS: [(&str, &[&str]); 4] = [
   ("Enter", &["enter"]),
   ("Exit", &["exit"]),
   ("Return", &["return"]),
   ("Enter, then exit", &["enter", "exit"]),
];

/// Frames the last one of a cue stays.
const HOLD_FRAMES: usize = 30;

/// The size of a sprite the game's assets do not have.
const UNKNOWN_SIZE: (i64, i64) = (32, 32);

/// The party in a text while no party shows the presenter.
const NO_PARTY: &str = "(party)";

/// The canvas of the preview.
const PREVIEW: &str = "preview";

const SEQUENCE_TIP: &str = "Sequences are JSON files (see the engine's sequence_compiler.py); the studio has no \
                            sequence editor yet";

/// A motion of a presenter: its key and the title of its elements.
const MOTION_PARTS: [(&str, &str); 2] = [("enter", "Entrance"), (EXIT, "Exit")];
const EXIT: &str = "exit";

/// The motion that keeps a presenter on the screen.
const STAY: &str = "stay";
const SLIDE: &str = "slide";
const SEQUENCE: &str = "sequence";

/// The panel.
pub struct PresentersPanel {
   desk: Desk,
   entries: EntryList,
   /// The sizes of the game's sprites, read when the panel comes to the front.
   sprites: HashMap<String, (i64, i64)>,
   format: String,
   side: i64,
   cue: &'static str,
   view: PresenterView,
   /// Why there is no preview.
   problem: Option<String>,
   /// The state of the battle data the preview was made from.
   previewed: Option<(Vec<u64>, Option<String>)>,
}

impl PresentersPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      let desk = Desk::new(session);
      Self {
         sprites: sprite_sizes(desk.project.battle().path()),
         desk,
         entries: EntryList::new(ListKind::Presenters),
         format: String::new(),
         side: FOE_SIDE,
         cue: PREVIEWS[0].0,
         view: PresenterView::default(),
         problem: None,
         previewed: None,
      }
   }

   fn entry(&self) -> Option<Json> {
      let name = self.entries.chosen()?;
      let entry = self.desk.project.entry(ListKind::Presenters, name).ok()?;
      Some(entry.clone())
   }

   fn set(&mut self, key: &str, value: Option<Json>, label: &str) {
      if let Some(name) = self.entries.chosen() {
         self.desk.set_field(ListKind::Presenters, name, key, value, label);
      }
   }

   // -- motions ------------------------------------------------------------------------------------------------------

   fn motion_form(&self, entry: &Json, part: &str, title: &str) -> Element {
      let motion = entry.get(part).cloned().unwrap_or_default();
      let is_exit = part == EXIT;
      let styles: Vec<&str> = MOTIONS
         .into_iter()
         .filter(|style| is_exit || *style != STAY)
         .collect();
      let style = motion.text("style").unwrap_or(styles[0]);
      let frames = motion.integer("frames").unwrap_or(DEFAULT_MOTION_FRAMES);
      let from = motion.text("from").unwrap_or(EDGES[0]);
      let is_moving = !STILL_MOTIONS.contains(&style);
      let id = |key: &str| format!("{part}.{key}");
      let mut elements = vec![
         choice_of(&id("style"), "Style", style, styles),
         Element::number(id("frames"), "Frames", frames, 1, U8_MAX).when(is_moving && style != SEQUENCE),
         choice_of(
            &id("from"),
            if is_exit { "Slide to" } else { "Slide from" },
            from,
            EDGES,
         )
         .when(style == SLIDE),
      ];

      if is_exit {
         let when = motion.text("when").unwrap_or(EXIT_MOMENTS[0]);
         elements.push(choice_of(&id("when"), "Leaves", when, EXIT_MOMENTS).when(style != STAY));
      }

      let sequence = motion.text(SEQUENCE).unwrap_or_default();
      let file = vec![
         Element::line(id(SEQUENCE), "Sequence", sequence)
            .with_tip(SEQUENCE_TIP)
            .when(style == SEQUENCE)
            .growing(),
         Element::button(
            id("choose"),
            "Choose...",
            "Pick a sequence file (capsule.sequence/1); it is stored relative to the battle data",
         )
         .when(style == SEQUENCE),
      ];
      Element::section(
         part,
         title,
         true,
         vec![row(&id("motion"), elements), row(&id("file"), file)],
      )
   }

   fn set_motion(&mut self, entry: &Json, part: &str, key: &str, value: Option<Json>) {
      let given = entry.get(part).filter(|motion| motion.as_object().is_some());
      let mut motion = given.cloned().unwrap_or(Json::object([]));

      match value {
         Some(value) => motion.set(key, value),
         None => {
            motion.remove(key);
         }
      }

      let style = motion.text("style").unwrap_or_default().to_string();
      let is_still = STILL_MOTIONS.contains(&style.as_str());
      let unused = [
         ("frames", is_still),
         ("from", style != SLIDE),
         (SEQUENCE, style != SEQUENCE),
         ("when", style == STAY),
      ];

      for (key, is_unused) in unused {
         if is_unused {
            motion.remove(key);
         }
      }

      let motion = Some(motion).filter(Json::is_true);
      let label = if part == EXIT { "Set exit" } else { "Set entrance" };
      self.set(part, motion, label);
   }

   fn motion_input(&mut self, entry: &Json, part: &str, key: &str, input: &Input) {
      let text = input.text().unwrap_or_default().trim();

      match key {
         "choose" => {
            let id = format!("{part}.choose");
            let ask = Ask::path(&id, AskKind::OpenFile, "Presenter sequence", &["*.json", "*"]);
            self.desk.ask(ask);
         }
         "frames" => {
            if let Some(frames) = input.number() {
               self.set_motion(entry, part, key, Some(frames.into()));
            }
         }
         _ => {
            let value = (!text.is_empty()).then(|| text.into());
            self.set_motion(entry, part, key, value);
         }
      }
   }

   // -- texts --------------------------------------------------------------------------------------------------------

   fn text_form(&self, entry: &Json, key: &str) -> Vec<Element> {
      let project = &self.desk.project;
      let text = entry.text(key).unwrap_or_default();
      let mut title = key.to_string();
      title[..1].make_ascii_uppercase();
      let line = Element::line(key, title, text).with_hint("(none)");
      let note_id = format!("{key}.note");

      if text.is_empty() {
         return vec![line, Element::note(note_id, "")];
      }

      let problems = project.presenter_text_problems(text);

      if !problems.is_empty() {
         return vec![line, Element::problem(note_id, problems.join("\n"))];
      }

      let parties = project.parties_with(self.entries.chosen().unwrap_or_default());
      let party = parties.first().map_or(NO_PARTY, String::as_str);
      let shown = project.presenter_text(text, party);
      let shown = shown.unwrap_or_else(|problem| problem.to_string());
      vec![line, Element::note(note_id, format!("Reads: {shown}"))]
   }

   fn users_text(&self, name: &str) -> String {
      let parties = self.desk.project.parties_with(name);
      let word = self.desk.words("party");

      if parties.is_empty() {
         let lower = word.to_lowercase();
         format!("No {lower} show it yet (attach it on the {word} tab).")
      } else {
         format!("Shown by: {}", parties.join(", "))
      }
   }

   // -- preview ------------------------------------------------------------------------------------------------------

   /// The formats to preview in, and the sides of the chosen one.
   fn formats(&self) -> (Vec<String>, i64) {
      let formats = self.desk.project.names(ListKind::Formats);
      let entry = self.desk.project.entry(ListKind::Formats, &self.format);
      let sides = entry.map_or(0, |format| format.entries("sides").len());
      (formats, sides as i64)
   }

   /// Makes the preview anew when what it shows changed.
   fn follow_preview(&mut self) {
      let state = (
         self.desk.project.revisions(),
         self.entries.chosen().map(str::to_string),
      );

      if self.previewed.as_ref() != Some(&state) {
         self.previewed = Some(state);
         self.update_preview();
      }
   }

   fn update_preview(&mut self) {
      let (screen, most_weight) = (screen_size(), blend_max());
      let bare = Stage {
         screen,
         most_weight,
         ..Stage::default()
      };
      let made = self
         .desk
         .project
         .compile(None)
         .and_then(|compiled| self.preview(&compiled, bare.clone()));

      match made {
         Ok((stage, frames)) => {
            self.problem = None;
            self.view.show(stage, frames);
         }
         Err(problem) => {
            self.problem = Some(format!("(no preview: {problem})"));
            self.view.show(bare, Vec::new());
         }
      }
   }

   fn preview(&self, compiled: &CompiledBattle, bare: Stage) -> Outcome<(Stage, Vec<Frame>)> {
      let names = compiled.names.entries("formats");
      let format = names.iter().position(|name| name.as_text() == Some(&self.format));
      let format = format.and_then(|at| compiled.formats.get(at));
      let (Some(format), Some(presenter)) = (format, self.entries.chosen()) else {
         return Ok((bare, Vec::new()));
      };
      let points = |x: &str, y: &str, count: &str| {
         let xs = format.entries(x).iter().filter_map(Json::as_integer);
         let ys = format.entries(y).iter().filter_map(Json::as_integer);
         let count = usize::try_from(number(format, count)).unwrap_or_default();
         xs.zip(ys).take(count).collect::<Vec<_>>()
      };
      let stage = Stage {
         battlers: points("x", "y", "positions"),
         stands: points("stand_x", "stand_y", "sides"),
         ..bare
      };
      let entry = self.entry().unwrap_or_default();
      let sprite = entry.text("sprite").filter(|sprite| !sprite.is_empty());
      let known = sprite.and_then(|sprite| self.sprites.get(sprite)).copied();
      let size = known.unwrap_or(UNKNOWN_SIZE);
      let note = sprite
         .filter(|_| known.is_none())
         .map(|sprite| format!("  ({sprite} is not in the game's assets: size guessed)"));
      let note = note.unwrap_or_default();
      let cues = PREVIEWS.iter().find(|(title, _)| *title == self.cue);
      let mut frames = Vec::new();

      for cue in cues.into_iter().flat_map(|(_, cues)| cues.iter()) {
         let track = presenter_track(compiled, presenter, Some(&self.format), self.side, cue, size)?;
         let last = track.last().map_or(0, |frame| frame.frame);
         frames.extend(track.iter().map(|place| Frame {
            at: (place.x, place.y, size.0, size.1),
            weight: place.alpha,
            caption: format!("{cue} {}/{last}{note}", place.frame),
         }));
         let held = frames.last().cloned();
         frames.extend(held.into_iter().flat_map(|frame| vec![frame; HOLD_FRAMES]));
      }

      Ok((stage, frames))
   }

   fn preview_form(&self) -> Element {
      let (formats, sides) = self.formats();
      let choices = vec![
         choice_of("preview.format", &self.desk.word("format"), &self.format, formats),
         Element::number("preview.side", "side", self.side, 0, (sides - 1).max(0)),
      ];
      let plays = vec![
         choice_of("preview.cue", "", self.cue, PREVIEWS.map(|(title, _)| title)),
         Element::button("preview.play", "Play", ""),
         Element::button("preview.stop", "Stop", "").when(self.view.is_playing()),
      ];
      column(
         "preview.side_pane",
         vec![
            Element::text(
               "preview.title",
               "Preview (as the engine's presenter_view plays it)",
            ),
            row("preview.choices", choices),
            row("preview.plays", plays),
            Element::new(Kind::Canvas, PREVIEW, ""),
            Element::problem("preview.problem", self.problem.as_deref().unwrap_or_default()),
         ],
      )
   }

   fn preview_input(&mut self, part: &str, input: &Input) {
      let text = input.text().unwrap_or_default();

      match part {
         "format" => self.format = text.to_string(),
         "side" => self.side = input.number().unwrap_or(self.side),
         "cue" => {
            let known = PREVIEWS.iter().find(|(title, _)| *title == text);
            self.cue = known.map_or(self.cue, |(title, _)| title);
         }
         "play" => {
            self.view.play();
            return;
         }
         _ => {
            self.view.stop();
            return;
         }
      }

      self.previewed = None;
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   fn details(&self) -> Vec<Element> {
      let (Some(name), Some(entry)) = (self.entries.chosen(), self.entry()) else {
         return vec![self.desk.errors()];
      };
      let mut sprites: Vec<String> = self.sprites.keys().cloned().collect();
      sprites.sort();
      sprites.insert(0, NONE_TEXT.to_string());
      let sprite = entry.text("sprite").filter(|sprite| !sprite.is_empty());
      let returns = entry.get("returns").and_then(Json::as_bool) == Some(true);
      let (x, y) = offset(&entry);
      let mut elements = vec![
         choice_of("sprite", "Sprite", sprite.unwrap_or(NONE_TEXT), sprites),
         row(
            "offset",
            vec![
               Element::text("offset.title", "Offset from the stand"),
               Element::number("offset.x", "x", x, I8_MIN, I8_MAX),
               Element::number("offset.y", "y", y, I8_MIN, I8_MAX),
            ],
         ),
         Element::check(
            "returns",
            "comes back when its party is defeated or wins",
            returns,
         ),
      ];
      elements.extend(MOTION_PARTS.map(|(part, title)| self.motion_form(&entry, part, title)));
      elements.push(Element::text(
         "texts.title",
         format!(
            "Texts ({{party}}: the {}'s name; {{@concept}}: a term)",
            self.desk.word("party")
         ),
      ));
      elements.extend(PRESENTER_TEXTS.iter().flat_map(|key| self.text_form(&entry, key)));
      elements.push(Element::text("users", self.users_text(name)));
      elements.push(self.desk.errors());
      elements
   }
}

/// How far from its stand a presenter is.
fn offset(entry: &Json) -> (i64, i64) {
   match entry.entries("at") {
      [x, y] => (
         x.as_integer().unwrap_or_default(),
         y.as_integer().unwrap_or_default(),
      ),
      _ => (0, 0),
   }
}

impl Panel for PresentersPanel {
   fn id(&self) -> &'static str {
      "presenters"
   }

   fn title(&self) -> String {
      self.desk.project.kind_label(ListKind::Presenters, true)
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      self.entries.refresh(&self.desk.project);
      let formats = self.desk.project.names(ListKind::Formats);

      if !formats.contains(&self.format) {
         self.format = formats.into_iter().next().unwrap_or_default();
         self.previewed = None;
      }

      let (_, sides) = self.formats();
      self.side = self.side.clamp(0, (sides - 1).max(0));
      self.follow_preview();
   }

   fn form(&self) -> Element {
      let details = Element::group(Kind::Scroll, "details", vec![column("fields", self.details())]);
      Element::group(
         Kind::Split,
         "presenters",
         vec![
            self.entries.form(&self.desk),
            details.growing(),
            self.preview_form(),
         ],
      )
      .growing()
   }

   fn canvas(&mut self, id: &str) -> Option<&mut dyn Canvas> {
      if id == PREVIEW { Some(&mut self.view) } else { None }
   }

   fn is_moving(&self) -> bool {
      self.view.is_playing()
   }

   fn tick(&mut self, now: u64) {
      self.view.tick(now);

      if !self.view.is_playing() {
         self.desk.touch();
      }
   }

   fn hidden(&mut self) {
      self.view.stop();
   }

   fn input(&mut self, id: &str, input: Input) {
      if self.entries.input(&mut self.desk, id, &input) {
         return;
      }

      let Some(entry) = self.entry() else {
         return;
      };
      let text = input.text().unwrap_or_default().to_string();

      match id.split_once('.') {
         Some((PREVIEW, part)) => self.preview_input(part, &input),
         Some(("offset", axis)) => {
            let (mut x, mut y) = offset(&entry);
            let moved = if axis == "x" { &mut x } else { &mut y };
            *moved = input.number().unwrap_or(*moved);
            let value = ((x, y) != (0, 0)).then(|| Json::array([x, y]));
            self.set("at", value, "Set offset");
         }
         Some((part, key)) => {
            let known = MOTION_PARTS.iter().find(|(known, _)| *known == part);
            known
               .iter()
               .for_each(|(part, _)| self.motion_input(&entry, part, key, &input));
         }
         None => match id {
            "sprite" => self.set(id, chosen(&text).map(Json::from), "Set sprite"),
            "returns" => self.set(id, input.flag().then_some(Json::Bool(true)), "Set returns"),
            _ => {
               let is_text = PRESENTER_TEXTS.contains(&id) && input.text().is_some();

               if is_text {
                  let value = (!text.is_empty()).then(|| text.into());
                  self.set(id, value, &format!("Set {id} text"));
               }
            }
         },
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let (Some(part), Some(path)) = (
         id.strip_suffix(".choose"),
         answer.value("path").filter(|path| !path.is_empty()),
      ) else {
         self.entries.answer(&mut self.desk, id, answer);
         return;
      };

      if let Some(entry) = self.entry() {
         let folder = self.desk.project.battle().folder().to_path_buf();
         let relative = relative_to_folder(&resolved(Path::new(path)), &folder);
         self.set_motion(&entry, part, SEQUENCE, Some(relative.into()));
      }
   }

   fn choose(&mut self, what: &str) -> bool {
      self.entries.choose(&self.desk.project, what)
   }
}
