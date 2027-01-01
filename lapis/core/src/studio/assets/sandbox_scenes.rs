//! The Anim scenes tab: the scenes of the engine's animation sandbox, as the engine itself draws them.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::desk::{Desk, LIST_WIDTH, Panel, buttons, picture};
use super::playback::FrameBar;
use super::session::AssetSession;
use crate::animation::sandbox_scenes::{Scene, VIEWER_NAME, Viewer, find_viewer, scenes};
use crate::studio::form::{Element, Input, Kind, Row};
use crate::studio::page::{Answer, Ask, AskKind};

/// Screen pixels per pixel of the picture.
const PICTURE_ZOOM: usize = 2;

/// The bar's name.
const BAR: &str = "frames";

/// The setting of the viewer used last.
const VIEWER_SETTING: &str = "anim/viewer";

const BROWSE: &str = "viewer.browse";
const VIEWER_PATTERNS: [&str; 1] = ["capsule_anim_view*"];

/// The Anim scenes tab.
pub struct SandboxScenesPanel {
   desk: Desk,
   scenes: Vec<Scene>,
   viewer: Option<Viewer>,
   /// Whether the engine's build folders were searched for the viewer.
   is_searched: bool,
   verdict: Option<Result<String, String>>,
   bar: FrameBar,
}

impl SandboxScenesPanel {
   /// The tab for a session.
   pub fn new(session: &Rc<AssetSession>) -> Self {
      let scenes = scenes();
      let last = scenes.last().map_or(1, |scene| scene.first + scene.frames - 1);
      let mut bar = FrameBar::default();
      bar.set_range(1, last);
      Self {
         desk: Desk::new(session),
         scenes,
         viewer: None,
         is_searched: false,
         verdict: None,
         bar,
      }
   }

   fn scene(&self) -> Option<&Scene> {
      let frame = self.bar.frame();
      let is_shown = |scene: &&Scene| (scene.first..scene.first + scene.frames).contains(&frame);
      self.scenes.iter().find(is_shown)
   }

   /// Uses a viewer program and remembers it.
   fn choose_viewer(&mut self, path: &Path) {
      self.set_viewer(path);

      if let Some(viewer) = &self.viewer {
         let program = viewer.program().to_string_lossy();
         self
            .desk
            .session
            .game
            .settings()
            .set_text(VIEWER_SETTING, &program);
      }
   }

   fn set_viewer(&mut self, path: &Path) {
      match Viewer::new(path) {
         Ok(viewer) => self.viewer = Some(viewer),
         Err(problem) => {
            self.viewer = None;
            self.desk.say(format!("Viewer: {}", problem.message()));
         }
      }
   }

   fn check(&mut self) {
      let Some(viewer) = &self.viewer else {
         self.desk.say("Check: no viewer is chosen");
         return;
      };
      self.verdict = Some(match viewer.check() {
         Ok((true, text)) => Ok(format!("Passed: {text}")),
         Ok((false, text)) => Err(format!("Failed: {text}")),
         Err(problem) => Err(problem.message().to_string()),
      });
   }

   fn draw(&mut self) {
      let frame = self.bar.frame();
      let image = self.viewer.as_mut().map(|viewer| viewer.frame(frame));
      let image = image.transpose().unwrap_or_else(|problem| {
         self.bar.stop();
         self.desk.say(format!("Viewer: {}", problem.message()));
         None
      });
      self.desk.show("picture", image, PICTURE_ZOOM);
   }

   fn place(&self) -> Element {
      let frame = self.bar.frame();
      let text = match self.scene() {
         None => format!("Frame {frame}"),
         Some(scene) => format!(
            "Frame {frame}: scene {} {}, its frame {}",
            scene.index,
            scene.name,
            frame - scene.first
         ),
      };
      Element::text("where", text)
   }

   fn list_pane(&self) -> Element {
      let program = self
         .viewer
         .as_ref()
         .map(|viewer| viewer.program().to_string_lossy());
      let rows = self.scenes.iter().map(|scene| {
         let last = scene.first + scene.frames - 1;
         Row::new(
            scene.index.to_string(),
            [format!(
               "{} {}: frames {} to {last}",
               scene.index, scene.name, scene.first
            )],
         )
      });
      let chosen = self.scene().map(|scene| scene.index.to_string());
      let mut elements = vec![
         Element::text("viewer_note", format!("The engine's viewer ({VIEWER_NAME}):")),
         Element::line("viewer", "", program.unwrap_or_default()).with_hint("not found: Find or Browse..."),
         buttons(
            "viewer_buttons",
            [
               (
                  "find",
                  "Find",
                  "Looks in the engine's build folders and CAPSULE_ANIM_VIEW",
               ),
               ("browse", "Browse...", ""),
               (
                  "check",
                  "Check",
                  "Two rounds of every scene; the sandbox's report",
               ),
            ],
         ),
      ];
      elements.extend(self.verdict.as_ref().map(|verdict| match verdict {
         Ok(text) => Element::text("verdict", text),
         Err(text) => Element::problem("verdict", text),
      }));
      elements.push(Element::rows("scenes", chosen.unwrap_or_default(), rows.collect()).growing());
      Element::group(Kind::Column, "list_pane", elements)
   }
}

impl Panel for SandboxScenesPanel {
   fn id(&self) -> &'static str {
      "anim_scene"
   }

   fn title(&self) -> &'static str {
      "Anim scenes"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      if !std::mem::replace(&mut self.is_searched, true) {
         let saved = self.desk.session.game.settings().text(VIEWER_SETTING);
         let saved = saved.map(PathBuf::from).filter(|path| path.is_file());

         if let Some(found) = saved.or_else(find_viewer) {
            self.set_viewer(&found);
         }
      }

      self.draw();
   }

   fn form(&self) -> Element {
      let mut shown = vec![picture("picture"), self.place(), self.bar.form(BAR)];

      if self.viewer.is_none() {
         let text = format!("No viewer yet: build the engine's tests ({VIEWER_NAME}), then Find.");
         shown.insert(0, Element::note("no_viewer", text));
      }

      Element::group(
         Kind::Split,
         "scenes_page",
         vec![
            self.list_pane().wide(LIST_WIDTH),
            Element::group(Kind::Column, "picture_pane", shown).growing(),
         ],
      )
   }

   fn input(&mut self, id: &str, input: Input) {
      if self.bar.input(BAR, id, &input) {
         return;
      }

      let text = input.text().unwrap_or_default().trim().to_string();

      match id {
         "viewer" if !text.is_empty() => self.choose_viewer(Path::new(&text)),
         "find" => match find_viewer() {
            Some(found) => self.choose_viewer(&found),
            None => self.desk.say(format!(
               "No {VIEWER_NAME} found: build the engine's tests, or Browse... for it"
            )),
         },
         "browse" => {
            let title = format!("The engine's {VIEWER_NAME}");
            self
               .desk
               .ask(Ask::path(BROWSE, AskKind::OpenFile, &title, &VIEWER_PATTERNS));
         }
         "check" => self.check(),
         "scenes" => {
            let scene = text
               .parse::<usize>()
               .ok()
               .and_then(|index| self.scenes.iter().find(|scene| scene.index == index));

            if let Some(first) = scene.map(|scene| scene.first) {
               self.bar.set_frame(first);
            }
         }
         _ => {}
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if let Some(path) = answer.value("path").filter(|_| id == BROWSE) {
         self.choose_viewer(Path::new(path));
      }
   }

   fn hover_elements(&self) -> Vec<Element> {
      let mut elements = self.bar.moving(BAR);
      elements.push(self.place());
      elements
   }

   fn is_moving(&self) -> bool {
      self.bar.is_playing()
   }

   fn tick(&mut self, now: u64) {
      if self.bar.tick(now) {
         self.draw();
      }
   }

   fn hidden(&mut self) {
      self.bar.stop();
   }
}
