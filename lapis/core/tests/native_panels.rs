//! Native panels of plugins (plugin API 4) as pages here: the Toolkit's opponents sample on the Battle page, and a
//! plugin made for these tests with every kind of control on the World page.

mod common;

use std::fs;
use std::path::Path;

use common::{Place, has_engine};
use studio_core::json::{self, Json};
use studio_core::studio::{Element, Input, Kind, StudioWindow, Tone};

/// Between a page's or a tab's name and an element's.
const TAB_MARK: char = '\u{1D}';

/// Between a control's name and that of a part the editor added.
const PART_MARK: char = '\u{1F}';

const GAME: &str = "apps/sandbox_map";
const PROJECT: &str = "apps/sandbox_map/reference/project.json";
const BATTLE: &str = "samples/starter/battle.json";
const SAMPLE: &str = "examples/plugins/opponents_sample";
const MOODS: &str = "sample.party_moods";
const PARTY: &str = "Novice Kit";
const OTHER: &str = "Scholar Wen";

/// A panel with every kind of control: it tells what it heard, and changes things when its buttons are pressed.
const PROBE: &str = r##"
from capsule_studio.plugins import native as n


class Probe(n.NativePanel):
   """!Every control."""

   def __init__(self, host):
      """!Nothing was heard yet."""
      super().__init__(host)
      self.heard = ""
      self.battle = None
      self.broken = False

   def form(self):
      """!The controls."""
      if self.broken:
         raise RuntimeError("no form today")
      if self.battle is None:
         self.battle = self.host.document(self.host.game_file("battle"), "capsule.battle/1")
      parties = self.battle.data["parties"]
      return n.column("page", [
         n.heading("heading", "Title"), n.text("heard", self.heard), n.text("warned", "Words", tone="warning"),
         n.text("wrong", "Bad", tone="problem"), n.text("first", parties[0]["name"]),
         n.row("row", [n.button("two", "Two files", tip="Now"), n.button("refuse", "Refuse"),
                       n.button("fail", "Fail"), n.button("break", "Break"), n.button("mood", "Mood"),
                       n.menu("menu", "More", ["a", ("b", "The b")])]),
         n.group("group", "Fields", [
            n.check("check", "On", True), n.choice("choice", "One of", "b", ["a", ("b", "The b")]),
            n.number("number", "Count", 3, 0, 9, unit=" x"), n.slider("slider", "Volume", 2, 0, 5),
            n.line("line", "Name", "Ann", hint="nobody"), n.color("color", "Ink", "#102030"),
            n.progress("progress", "Done", 40)], enabled=self.heard != "button"),
         n.section("section", "More", [n.lines("lines", "Notes", "one\ntwo"),
                                       n.lines("code", "Code", "x = 1", code=True)]),
         n.tabs("tabs", [("First", n.scroll("scroll", [n.text("inner", "x")])),
                         ("Second", n.panes("panes", [
                            n.table("table", ["Name", "Level", "Alive", "Kind"], [
                               n.table_row("a", ["A", "1", "true", "x"]),
                               n.table_row("a/b", ["B", "2", "false", "y"], depth=1, tone="problem", tip="weak")],
                               cells=[n.cell(), n.cell("edit"), n.cell("check"),
                                      n.cell("choice", [("x", "The x"), "y"])]),
                            n.table("list", [""], [n.table_row("one", ["One"])])]))]),
      ])

   def handle(self, event):
      """!Notes it."""
      self.heard = f"{event.id} {event.do} {event.value!r} {event.row} {event.column}"
      name = self.battle.data["parties"][0]
      if event.id == "two":
         world = self.host.document(self.host.game_file("maps"), "capsule.world/1")

         def both():
            """!Changes two files."""
            name["note"] = "two"
            with world.edit("inner"):
               world.data["note"] = "two"

         self.host.edit("Two files", self.battle, both)
         self.host.say("changed two files")
      elif event.id == "refuse":
         def refused():
            """!Changes something, then refuses."""
            name["note"] = "refused"
            raise ValueError("not today")

         self.host.edit("Refused change", self.battle, refused)
      elif event.id == "fail":
         raise KeyError("lost")
      elif event.id == "break":
         self.broken = True
      elif event.id == "mood":
         parties = self.battle.data["parties"]
         self.host.set_data("sample.party_moods", [("party", p["name"], {"mood": "angry"}) for p in parties[:2]],
                            "All angry")


def register(ctx):
   """!Adds it."""
   ctx.add_native_panel("probe", "Probe", Probe, hosts=("studio",))
"##;

struct Desk {
   window: StudioWindow,
   place: Place,
}

fn copy(from: &Path, to: &Path) {
   fs::create_dir_all(to).expect("the folder is made");

   for entry in fs::read_dir(from).expect("the folder is there") {
      let entry = entry.expect("an entry");
      let target = to.join(entry.file_name());

      if !entry.path().is_dir() {
         fs::copy(entry.path(), target).expect("the file is copied");
      } else if entry.file_name() != "__pycache__" {
         copy(&entry.path(), &target);
      }
   }
}

impl Desk {
   /// The map sandbox with the opponents sample, the test's own plugin and one with a connector; nothing without an
   /// engine or Python.
   fn open() -> Option<Self> {
      if !has_engine() || studio_core::plugins::python::check().is_err() {
         return None;
      }

      let place = Place::new();
      let engine = studio_core::engine::root().expect("an engine");
      let toolkit = studio_core::engine::toolkit().expect("the toolkit");

      for part in [GAME, "samples/starter", "tests/data"] {
         copy(&engine.join(part), &place.file(part));
      }

      let plugins = place.file(GAME).join("plugins");
      copy(&toolkit.join(SAMPLE), &plugins.join("opponents_sample"));
      copy(
         &engine.join("samples/plugins/party_moods"),
         &plugins.join("party_moods"),
      );
      let probe = plugins.join("probe");
      fs::create_dir_all(probe.join("probe")).expect("the folder is made");
      let files = [
         ("plugin.json", MANIFEST),
         ("probe/__init__.py", ""),
         ("probe/studio.py", PROBE),
      ];
      files
         .iter()
         .for_each(|(name, text)| fs::write(probe.join(name), text).expect("the file is written"));
      let project = place.file(PROJECT);
      let mut data = json::load(&project).expect("the project");
      data.set(
         "plugins",
         Json::array(["plugins/opponents_sample", "plugins/party_moods", "plugins/probe"]),
      );
      json::save(&project, &data).expect("the project is written");
      let mut window = StudioWindow::new();
      window.open(&project);
      assert!(window.take_ask().is_none(), "every plugin loads");
      Some(Self { window, place })
   }

   fn open_page(&mut self, id: &str) {
      let at = self.window.pages().iter().position(|page| page.id() == id);
      self.window.show_page(at.expect("the page"));
   }

   /// Brings the Opponents panel to the front.
   fn open_opponents(&mut self) {
      self.open_page("battle");
      self.send("battle.nav", Input::Value("opponents".to_string()));
   }

   /// Brings the test's panel to the front.
   fn open_probe(&mut self) {
      self.open_page("world");
      self.send("tabs", Input::Value(format!("tab{TAB_MARK}probe")));
   }

   fn send(&mut self, id: &str, input: Input) {
      self.window.page_mut().expect("a page").input(id, input);
   }

   fn opponents(&mut self, id: &str, input: Input) {
      self.send(&format!("opponents{TAB_MARK}{id}"), input);
   }

   fn probe(&mut self, id: &str, input: Input) {
      self.send(&format!("probe{TAB_MARK}{id}"), input);
   }

   fn element(&self, panel: &str, id: &str) -> Element {
      let id = format!("{panel}{TAB_MARK}{id}");
      let form = self.window.page().expect("a page").form();
      form
         .find(&id)
         .unwrap_or_else(|| panic!("no element {id}"))
         .clone()
   }

   /// What the test's panel heard last.
   fn heard(&self) -> String {
      self.element("probe", "heard").label
   }

   /// A value of a party as it is now, unsaved.
   fn party(&self, name: &str, key: &str) -> Option<Json> {
      let game = self.window.game().expect("a game");
      let document = game.workspace().find(&self.place.file(BATTLE));
      let document = document.expect("the battle");
      let data = document.data();
      let parties = data.entries("parties").iter();
      let party = parties.clone().find(|own| own.text("name") == Some(name));
      party?.get(key).cloned()
   }

   fn undo(&mut self) {
      self.window.page_mut().expect("a page").undo();
   }

   fn redo(&mut self) {
      self.window.page_mut().expect("a page").redo();
   }

   fn undo_label(&self) -> Option<String> {
      self.window.page().expect("a page").undo_label()
   }
}

/// The manifest of the test's plugin.
const MANIFEST: &str = r#"{"schema": "capsule.plugin/1", "id": "acme.probe", "version": "2027.01.01.1140", "api": 4,
   "title": "Probe", "extension": {"module": "probe.studio"}}"#;

fn value(text: impl Into<String>) -> Input {
   Input::Value(text.into())
}

/// A cell of a row of the opponents.
fn cell(table: &Element, key: &str, column: usize) -> String {
   let row = table.rows.iter().find(|row| row.key == key);
   row.expect("the row").cells[column].clone()
}

#[test]
fn the_sample_changes_the_battle_data() {
   const REWARD: usize = 3;
   const ESCAPE: usize = 4;
   let Some(mut desk) = Desk::open() else {
      return;
   };
   desk.open_opponents();
   let table = desk.element("opponents", "parties");
   assert_eq!(table.kind, Kind::Rows);
   assert_eq!(table.columns[REWARD], "Reward");
   assert_eq!(table.value, "");
   let before = cell(&table, PARTY, REWARD);

   // What is chosen shows its creatures in the group beside it.
   desk.opponents("parties", value(PARTY));
   assert_eq!(desk.element("opponents", "parties").value, PARTY);
   let title = desk.element("opponents", &format!("details{PART_MARK}title"));
   assert_eq!((title.kind, title.label.as_str()), (Kind::Heading, PARTY));

   // A cell is one step of the battle data, which the page's own panels see and undo.
   let edit = |column, text: &str| Input::EditCell(PARTY.to_string(), column, text.to_string());
   desk.opponents("parties", edit(REWARD, "1234"));
   assert_eq!(desk.party(PARTY, "reward"), Some(1234.into()));
   assert_eq!(cell(&desk.element("opponents", "parties"), PARTY, REWARD), "1234");
   assert_eq!(desk.undo_label(), Some(format!("Reward of {PARTY}")));
   let can_run = |desk: &Desk| cell(&desk.element("opponents", "parties"), PARTY, ESCAPE);
   assert_eq!(can_run(&desk), "false");
   desk.opponents("parties", edit(ESCAPE, "true"));
   assert_eq!(
      (desk.party(PARTY, "escape"), can_run(&desk).as_str()),
      (None, "true")
   );
   desk.undo();
   assert_eq!(
      (desk.party(PARTY, "escape"), can_run(&desk).as_str()),
      (Some(false.into()), "false")
   );
   desk.redo();
   assert_eq!(can_run(&desk), "true");

   // A refusal changes nothing and is told.
   desk.opponents("parties", edit(REWARD, "much"));
   let ask = desk.window.take_ask().expect("why it was refused");
   assert!(
      ask.elements[0]
         .label
         .contains("a reward is a whole number from 0 to 65535")
   );
   assert_eq!(desk.party(PARTY, "reward"), Some(1234.into()));

   desk.opponents("percent", value("50"));
   desk.opponents("raise", Input::Press);
   assert_eq!(desk.party(PARTY, "reward"), Some(1851.into()));
   assert_eq!(desk.undo_label().as_deref(), Some("Raise rewards by 50 %"));
   assert!(desk.window.save());
   let saved = json::load(&desk.place.file(BATTLE)).expect("the battle");
   let party = saved
      .entries("parties")
      .iter()
      .find(|own| own.text("name") == Some(PARTY));
   assert_eq!(party.expect("the party").integer("reward"), Some(1851));

   for _ in 0..3 {
      desk.undo();
   }

   assert_eq!(cell(&desk.element("opponents", "parties"), PARTY, REWARD), before);
}

#[test]
fn every_control_shows_and_tells() {
   let Some(mut desk) = Desk::open() else {
      return;
   };
   desk.open_probe();
   let kinds = [
      ("heading", Kind::Heading),
      ("warned", Kind::Text),
      ("wrong", Kind::Problem),
      ("row", Kind::Row),
      ("two", Kind::Button),
      ("menu", Kind::Menu),
      ("group", Kind::Column),
      ("check", Kind::Check),
      ("choice", Kind::Choice),
      ("number", Kind::Number),
      ("slider", Kind::Slider),
      ("line", Kind::Line),
      ("color", Kind::Color),
      ("progress", Kind::Progress),
      ("section", Kind::Section),
      ("lines", Kind::Lines),
      ("code", Kind::Code),
      ("tabs", Kind::Tabs),
      ("scroll", Kind::Scroll),
      ("panes", Kind::Split),
      ("table", Kind::Rows),
   ];

   for (id, kind) in kinds {
      assert_eq!(desk.element("probe", id).kind, kind, "{id}");
   }

   assert_eq!(desk.element("probe", "warned").tone, Tone::Warning);
   assert_eq!(desk.element("probe", "two").tip, "Now");
   let number = desk.element("probe", "number");
   assert_eq!(
      (number.value.as_str(), number.highest, number.unit.as_str()),
      ("3", 9, " x")
   );
   assert!(
      desk.element("probe", "list").columns.is_empty(),
      "no titles, no header"
   );

   let heard = [
      ("menu", value("b"), "menu value 'b'  0"),
      ("check", value("false"), "check value False  0"),
      ("choice", value("a"), "choice value 'a'  0"),
      ("number", value("4"), "number value 4  0"),
      ("slider", value("5"), "slider value 5  0"),
      ("line", value("Bo"), "line value 'Bo'  0"),
      ("lines", value("one"), "lines value 'one'  0"),
      ("color", value("#ffffff"), "color value '#ffffff'  0"),
      ("table", value("a/b"), "table value 'a/b'  0"),
      (
         "table",
         Input::ActivateRow("a".to_string()),
         "table activate 'a'  0",
      ),
      (
         "table",
         Input::EditCell("a".to_string(), 1, "7".to_string()),
         "table edit '7' a 1",
      ),
   ];

   for (id, input, expected) in heard {
      desk.probe(id, input);
      assert_eq!(desk.heard(), expected);
   }

   // A field that was left as it was says nothing.
   desk.probe("line", value("Ann"));
   assert_eq!(desk.heard(), "table edit '7' a 1");

   // The editor remembers what the panel does not say.
   assert_eq!(desk.element("probe", "table").value, "a/b");
   assert_eq!(desk.element("probe", "section").value, "false");
   desk.probe("section", value("true"));
   assert_eq!(desk.element("probe", "section").value, "true");
   assert!(desk.element("probe", "table").rows[0].open);
   desk.probe("table", Input::OpenRow("a".to_string(), false));
   assert!(!desk.element("probe", "table").rows[0].open);
   let tabs = desk.element("probe", "tabs");
   assert_eq!(tabs.children[1].label, "Second");
   assert_eq!(tabs.value, tabs.children[0].id);
   desk.probe("tabs", value(tabs.children[1].id.clone()));
   assert_eq!(desk.element("probe", "tabs").value, tabs.children[1].id);
   assert_eq!(desk.heard(), "table edit '7' a 1");
}

#[test]
fn a_change_of_several_files_is_one_step() {
   let Some(mut desk) = Desk::open() else {
      return;
   };
   desk.open_probe();
   let world = desk.window.game().expect("a game").world().expect("a world");
   let noted = || world.file().data().text("note").map(str::to_string);
   desk.probe("two", Input::Press);
   assert_eq!(desk.party(PARTY, "note"), Some("two".into()));
   assert_eq!(noted().as_deref(), Some("two"));
   assert_eq!(
      desk.window.page_mut().expect("a page").take_status().as_deref(),
      Some("changed two files")
   );
   desk.undo();
   assert_eq!((desk.party(PARTY, "note"), noted()), (None, None));
   desk.redo();
   assert_eq!(noted().as_deref(), Some("two"));
   desk.undo();

   // So are blocks of a connector.
   desk.probe("mood", Input::Press);
   let mood = |desk: &Desk, party| Some(desk.party(party, "ext")?.get(MOODS)?.text("mood")?.to_string());
   assert_eq!(mood(&desk, PARTY).as_deref(), Some("angry"));
   assert_eq!(mood(&desk, OTHER).as_deref(), Some("angry"));
   assert_eq!(desk.undo_label().as_deref(), Some("All angry"));
   desk.undo();
   assert_eq!((mood(&desk, PARTY), mood(&desk, OTHER)), (None, None));
}

#[test]
fn failures_are_told_and_the_page_follows_the_files() {
   let Some(mut desk) = Desk::open() else {
      return;
   };
   desk.open_probe();
   desk.probe("refuse", Input::Press);
   let ask = desk.window.take_ask().expect("why it was refused");
   assert_eq!(
      (ask.title.as_str(), ask.elements[0].label.as_str()),
      ("Refused change", "not today")
   );
   assert_eq!(desk.party(PARTY, "note"), None);
   desk.probe("fail", Input::Press);
   let status = desk.window.page_mut().expect("a page").take_status();
   assert_eq!(status.as_deref(), Some("Probe: fail: KeyError: 'lost'"));

   // Another page's change, unsaved, shows; so does a file that was loaded again.
   assert_eq!(desk.element("probe", "first").label, PARTY);
   let game = desk.window.game().expect("a game").clone();
   let battle = game
      .workspace()
      .find(&desk.place.file(BATTLE))
      .expect("the battle");
   let rename = |data: &mut Json, name: &str| {
      let parties = data.list_mut("parties").expect("the parties");
      parties[0].set("name", name);
   };
   battle
      .edit("Rename", |data| {
         rename(data, "Elsewhere");
         Ok(())
      })
      .expect("the edit");
   assert_eq!(desk.element("probe", "first").label, "Elsewhere");
   let mut data = battle.data().clone();
   rename(&mut data, "On disk, and longer");
   json::save(battle.path(), &data).expect("the file is written");
   battle.load_again().expect("it is loaded");
   assert_eq!(desk.element("probe", "first").label, "On disk, and longer");

   // A Python program that ended starts again, with a new panel.
   studio_core::plugins::python::stop();
   assert_eq!(desk.heard(), "");

   desk.probe("break", Input::Press);
   let failure = desk.element("probe", "failure");
   assert_eq!(failure.kind, Kind::Problem);
   assert_eq!(
      failure.label,
      "Probe cannot be shown: form(): RuntimeError: no form today"
   );
}
