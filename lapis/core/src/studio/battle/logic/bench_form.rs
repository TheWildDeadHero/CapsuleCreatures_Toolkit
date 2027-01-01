//! The form of a bench scenario: what its fields and tables say, and the scenario they make.

use crate::battle::BattleProject;
use crate::battle::bench::STOP_END;
use crate::battle::bench::form_text::{
   CellKind, Columns, MEMBER_COLUMNS, PARTY_COLUMNS, POKE_COLUMNS, answers_text, cells, choices_text,
   from_cells, parse_answers, parse_choices,
};
use crate::battle::bench::scenario_checks::{CONTROLLERS, OWNER_TEXTS_KEY, PARTY_FLAGS, STOP_KINDS, TRACES};
use crate::battle::bench::scenario_edits::shows_owner_texts;
use crate::battle::bench::scenarios::DEFAULT_SEED;
use crate::battle::effect_lists::NameLists;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, JsonObject, plain, repr_text};
use crate::studio::battle::{NONE_TEXT, choice_of, column, row};
use crate::studio::form::{CellForm, Element, Input, Kind, Row};

/// The choice that leaves a key to the bench.
const DEFAULT_TEXT: &str = "(default)";

/// A name of a list that stands for nothing.
const NO_NAME: &str = "-";

/// The largest seed the field takes.
const MOST_SEED: i64 = i32::MAX as i64;

/// The most turns a weather starts with.
const MOST_TURNS: i64 = 0xFF;

/// The most turns or steps a scenario stops after.
const MOST_COUNT: i64 = 0xFFFF;

/// The side of a party that is added.
const FOE_SIDE: i64 = 1;

const FIELD: &str = "form.";
const PARTIES: &str = "form.parties";
const MEMBERS: &str = "form.members";
const POKES: &str = "form.pokes";

/// Starts the name of a trace's check box.
const TRACE: &str = "form.trace.";

/// A table of the form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Table {
   Parties,
   Members,
   Pokes,
}

/// What the form says; texts that make no scenario stay here as they were typed.
#[derive(Clone, Debug, PartialEq)]
struct Values {
   name: String,
   description: String,
   format: Option<String>,
   seed: Json,
   no_escape: bool,
   owner_texts: bool,
   weather: Option<String>,
   weather_turns: i64,
   parties: Vec<Vec<String>>,
   members: Vec<Vec<String>>,
   pokes: Vec<Vec<String>>,
   choices: String,
   answers: String,
   stop: String,
   stop_count: i64,
   traces: Vec<&'static str>,
}

/// What a form's input asks the panel to do.
pub enum FormDeed {
   /// Nothing: only something else is shown.
   Done,
   /// To write a scenario, under a name.
   Write(&'static str, Json),
   /// To show a line in the status bar.
   Say(&'static str),
}

/// The form.
#[derive(Default)]
pub struct ScenarioForm {
   /// The scenario shown.
   data: Option<Json>,
   values: Option<Values>,
   /// Why what was typed makes no scenario, or what is wrong with the scenario.
   problems: Vec<String>,
   party: usize,
   member: Option<usize>,
   poke: Option<usize>,
   lists: NameLists,
   formats: Vec<String>,
   parties: Vec<String>,
   traits: Vec<String>,
}

impl Table {
   const ALL: [Self; 3] = [Self::Parties, Self::Members, Self::Pokes];

   fn id(self) -> &'static str {
      match self {
         Self::Parties => PARTIES,
         Self::Members => MEMBERS,
         Self::Pokes => POKES,
      }
   }

   fn columns(self) -> &'static Columns {
      match self {
         Self::Parties => &PARTY_COLUMNS,
         Self::Members => &MEMBER_COLUMNS,
         Self::Pokes => &POKE_COLUMNS,
      }
   }

   fn headings(self) -> &'static [&'static str] {
      match self {
         Self::Parties => &["Side", "Controller", "Flags", "Party of the data"],
         Self::Members => &[
            "Species",
            "Level",
            "Item",
            "Trait",
            "Moves",
            "HP",
            "Status",
            "Resources",
         ],
         Self::Pokes => &[
            "Party",
            "Member",
            "HP",
            "Status",
            "Status turns",
            "Status value",
            "Counters",
            "Item",
            "Volatiles",
            "Stages",
            "Resources",
         ],
      }
   }

   fn edit_label(self) -> &'static str {
      match self {
         Self::Parties => "Scenario parties",
         Self::Members => "Party members",
         Self::Pokes => "Battler pokes",
      }
   }

   fn add_label(self) -> &'static str {
      match self {
         Self::Parties => "Add party",
         Self::Members => "Add member",
         Self::Pokes => "Add poke",
      }
   }

   fn remove_label(self) -> &'static str {
      match self {
         Self::Parties => "Remove party",
         Self::Members => "Remove member",
         Self::Pokes => "Remove poke",
      }
   }
}

fn rows_of(entries: &[Json], columns: &Columns) -> Vec<Vec<String>> {
   entries.iter().map(|entry| cells(entry, columns)).collect()
}

/// Reads a table's rows; `former` are the entries they showed, whose other keys stay.
fn read_rows(rows: &[Vec<String>], columns: &Columns, former: &[Json]) -> Outcome<Vec<Json>> {
   let rows = rows.iter().enumerate().map(|(at, texts)| {
      let former = former.get(at).filter(|own| own.as_object().is_some());
      from_cells(texts, columns, former)
         .map_err(|problem| StudioError::new(format!("row {}: {}", at + 1, problem.message())))
   });
   rows.collect()
}

/// Sets a key, or takes it out without a value.
fn put(data: &mut Json, key: &str, value: Option<Json>) {
   match value {
      Some(value) => data.set(key, value),
      None => {
         data.remove(key);
      }
   }
}

fn text_or_none(text: &str) -> Option<Json> {
   Some(text.trim()).filter(|text| !text.is_empty()).map(Json::from)
}

fn list_or_none(entries: Vec<Json>) -> Option<Json> {
   (!entries.is_empty()).then_some(Json::Array(entries))
}

/// The members of a party: its own, or those of the party of the battle it names.
fn members_of(project: &BattleProject, party: &Json) -> Vec<Json> {
   match party.get("data") {
      None => party.entries("members").to_vec(),
      Some(name) => {
         let parties = project.list("parties");
         let found = parties.iter().find(|own| own.get("name") == Some(name));
         found.map_or(Vec::new(), |own| own.entries("members").to_vec())
      }
   }
}

impl Values {
   fn of(project: &BattleProject, data: &Json, party: usize) -> Self {
      let text = |key: &str| data.get(key).map_or(String::new(), plain);
      let field = data.get("field");
      let named = |from: Option<&Json>, key: &str| from?.get(key).map(plain).filter(|name| !name.is_empty());
      let trace = data.get("trace");
      let is_traced = |name: &&str| trace.and_then(|trace| trace.get(name)) == Some(&Json::Bool(true));
      let stop = data.get("stop").and_then(Json::as_object);
      let stop = stop.filter(|stop| stop.len() == 1).and_then(|stop| {
         let (kind, count) = stop.iter().next()?;
         Some((kind.clone(), count.as_integer().unwrap_or(1)))
      });
      let (stop, stop_count) = stop.unwrap_or((STOP_END.to_string(), 1));
      let shown = data.entries("parties").get(party);
      let members = shown.map_or(Vec::new(), |party| members_of(project, party));
      Self {
         name: text("name"),
         description: text("description"),
         format: named(Some(data), "format"),
         seed: data.get("seed").cloned().unwrap_or(DEFAULT_SEED.into()),
         no_escape: data.get("no_escape") == Some(&Json::Bool(true)),
         owner_texts: shows_owner_texts(data),
         weather: named(field, "weather"),
         weather_turns: field
            .and_then(|field| field.integer("weather_turns"))
            .unwrap_or_default(),
         parties: rows_of(data.entries("parties"), &PARTY_COLUMNS),
         members: rows_of(&members, &MEMBER_COLUMNS),
         pokes: rows_of(data.entries("pokes"), &POKE_COLUMNS),
         choices: choices_text(data.entries("choices")),
         answers: answers_text(data.entries("answers")),
         stop,
         stop_count,
         traces: TRACES.into_iter().filter(is_traced).collect(),
      }
   }

   fn table_mut(&mut self, table: Table) -> &mut Vec<Vec<String>> {
      match table {
         Table::Parties => &mut self.parties,
         Table::Members => &mut self.members,
         Table::Pokes => &mut self.pokes,
      }
   }

   fn table(&self, table: Table) -> &[Vec<String>] {
      match table {
         Table::Parties => &self.parties,
         Table::Members => &self.members,
         Table::Pokes => &self.pokes,
      }
   }

   /// The scenario it makes of a former one, whose other keys stay.
   fn read(&self, project: &BattleProject, old: &Json, shown_party: usize) -> Outcome<Json> {
      let mut data = old.clone();
      let yes = |is_set: bool| is_set.then_some(Json::Bool(true));
      put(&mut data, "name", text_or_none(&self.name));
      put(&mut data, "description", text_or_none(&self.description));
      put(&mut data, "format", self.format.as_deref().map(Json::from));
      put(&mut data, "seed", Some(self.seed.clone()));
      put(&mut data, "no_escape", yes(self.no_escape));
      put(&mut data, OWNER_TEXTS_KEY, yes(self.owner_texts));
      let mut field = old
         .get("field")
         .filter(|field| field.as_object().is_some())
         .cloned()
         .unwrap_or_else(|| Json::Object(JsonObject::new()));
      let turns = Some(self.weather_turns).filter(|turns| *turns != 0);
      put(&mut field, "weather", self.weather.as_deref().map(Json::from));
      put(&mut field, "weather_turns", turns.map(Json::from));
      let has_field = field.as_object().is_some_and(|field| !field.is_empty());
      put(&mut data, "field", has_field.then_some(field));

      let old_parties = old.entries("parties");
      let mut parties = read_rows(&self.parties, &PARTY_COLUMNS, old_parties)?;
      let had_members = old_parties
         .get(shown_party)
         .is_some_and(|party| !party.has("data"));

      for (at, party) in parties.iter_mut().enumerate() {
         if party.has("data") {
            party.remove("members");
         } else if at == shown_party && had_members {
            let former = party.entries("members").to_vec();
            let members = read_rows(&self.members, &MEMBER_COLUMNS, &former)?;
            party.set("members", members);
         } else if !party.has("members") {
            // It was a party of the battle: it gets those members as its own.
            let members = old_parties
               .get(at)
               .filter(|party| party.has("data"))
               .map_or(Vec::new(), |party| members_of(project, party));
            let own = members.iter().filter_map(Json::as_object).map(|member| {
               let known = member
                  .iter()
                  .filter(|(key, _)| MEMBER_COLUMNS.iter().any(|(own, _)| own == key));
               Json::Object(known.map(|(key, value)| (key.clone(), value.clone())).collect())
            });
            party.set("members", Json::Array(own.collect()));
         }
      }

      data.set("parties", parties);
      let pokes = read_rows(&self.pokes, &POKE_COLUMNS, old.entries("pokes"))?;
      put(&mut data, "pokes", list_or_none(pokes));
      put(&mut data, "choices", list_or_none(parse_choices(&self.choices)?));
      put(&mut data, "answers", list_or_none(parse_answers(&self.answers)?));
      let stop =
         (self.stop != STOP_END).then(|| Json::object([(self.stop.as_str(), Json::from(self.stop_count))]));
      put(&mut data, "stop", stop);
      let traces = self
         .traces
         .iter()
         .map(|name| (name.to_string(), Json::Bool(true)));
      put(
         &mut data,
         "trace",
         (!self.traces.is_empty()).then(|| Json::Object(traces.collect())),
      );
      Ok(data)
   }
}

impl ScenarioForm {
   /// Takes the names of the battle.
   pub fn set_names(&mut self, project: &BattleProject) {
      let names = |list: &str| {
         let entries = project.list(list);
         let names = entries.iter().filter_map(|entry| entry.text("name"));
         names.map(str::to_string).collect::<Vec<_>>()
      };
      self.lists = project.logic_name_lists();
      self.formats = names("formats");
      self.parties = names("parties");
      self.traits = names("traits");
   }

   /// Shows another scenario, or none.
   pub fn show(&mut self, project: &BattleProject, data: Option<&Json>) {
      self.party = 0;
      self.member = None;
      self.poke = None;
      self.data = None;
      self.follow(project, data);
   }

   /// Follows the scenario shown; what was typed wrong stays until the scenario changes.
   pub fn follow(&mut self, project: &BattleProject, data: Option<&Json>) {
      if self.values.is_some() && self.data.as_ref() == data {
         return;
      }

      self.data = data.cloned();
      self.show_data(project);
   }

   /// Shows what the scenario says.
   fn show_data(&mut self, project: &BattleProject) {
      let count = self.data.as_ref().map_or(0, |data| data.entries("parties").len());
      self.party = self.party.min(count.saturating_sub(1));
      self.values = self
         .data
         .as_ref()
         .map(|data| Values::of(project, data, self.party));
      self.check(project);
   }

   /// Looks again for what is wrong with the scenario.
   pub fn check(&mut self, project: &BattleProject) {
      self.problems = self
         .data
         .as_ref()
         .map_or(Vec::new(), |data| project.scenario_problems(data));
   }

   fn shown_party(&self) -> Option<&Json> {
      self.data.as_ref()?.entries("parties").get(self.party)
   }

   /// Whether the shown party has members of its own.
   fn has_own_members(&self) -> bool {
      self.shown_party().is_some_and(|party| !party.has("data"))
   }

   fn chosen(&self, table: Table) -> Option<usize> {
      let count = self.values.as_ref().map_or(0, |values| values.table(table).len());
      let chosen = match table {
         Table::Parties => Some(self.party),
         Table::Members => self.member,
         Table::Pokes => self.poke,
      };
      chosen.filter(|at| *at < count)
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   /// What the cells of a column can hold; names come with one more choice for nothing where that differs from an
   /// empty cell.
   fn cell_form(&self, table: Table, at: usize) -> CellForm {
      let (key, kind) = table.columns()[at];
      let of = |list: &str| self.lists.get(list).cloned().unwrap_or_default();
      let plain = |words: &[&str]| words.iter().map(|word| word.to_string()).collect::<Vec<_>>();
      let names = match (table, key) {
         (Table::Parties, "controller") => plain(&CONTROLLERS),
         (Table::Parties, "data") => self.parties.clone(),
         (Table::Parties, "flags") => {
            let mut flags = plain(&PARTY_FLAGS);
            flags.push(PARTY_FLAGS.join(", "));
            flags
         }
         (Table::Members, "species") => of("species"),
         (Table::Members | Table::Pokes, "item") => of("items"),
         (Table::Members, "trait") => self.traits.clone(),
         (Table::Members | Table::Pokes, "status") => of("statuses"),
         _ => return CellForm::Edit,
      };
      let can_be_none = kind == CellKind::Name && ["item", "trait", "status"].contains(&key);
      let mut options = vec![String::new()];
      options.extend(can_be_none.then(|| NO_NAME.to_string()));
      options.extend(names);
      CellForm::Suggest(options)
   }

   fn table(&self, table: Table, values: &Values) -> Element {
      let titles = table.headings().iter().enumerate();
      let columns = titles.map(|(at, title)| (*title, self.cell_form(table, at)));
      let rows = values.table(table).iter().enumerate();
      let rows = rows.map(|(at, cells)| Row::new(at.to_string(), cells.iter()));
      let chosen = self.chosen(table).map(|at| at.to_string()).unwrap_or_default();
      Element::table(table.id(), chosen, columns, rows.collect())
   }

   fn buttons(&self, table: Table, add_tip: &str) -> Element {
      let id = table.id();
      row(
         &format!("{id}.buttons"),
         vec![
            Element::button(format!("{id}.add"), table.add_label(), add_tip),
            Element::button(format!("{id}.remove"), table.remove_label(), "")
               .when(self.chosen(table).is_some()),
         ],
      )
   }

   fn member_title(&self) -> String {
      match self.shown_party().map(|party| party.get("data")) {
         None => "Members: pick a party".to_string(),
         Some(None) => format!("Members of party {} (their own records)", self.party),
         Some(Some(name)) => format!(
            "Members of party {}: the data's {} (read only; clear \"Party of the data\" to give it its own)",
            self.party,
            repr_text(&plain(name))
         ),
      }
   }

   fn head(&self, values: &Values) -> Vec<Element> {
      let optional = |nothing: &str, names: &[String]| {
         let mut options = vec![nothing.to_string()];
         options.extend(names.iter().cloned());
         options
      };
      let seed = values.seed.as_integer().unwrap_or_default();
      let format = values.format.as_deref().unwrap_or(DEFAULT_TEXT);
      let weather = values.weather.as_deref().unwrap_or(NONE_TEXT);
      let weathers = self.lists.get("weathers").map_or(&[][..], Vec::as_slice);
      let owner_texts = Element::check(
         "form.owner_texts",
         "Owner texts (the effect logic's texts, volatile and side events)",
         values.owner_texts,
      );
      vec![
         Element::line("form.name", "Name", &values.name).with_hint("scenario"),
         Element::line("form.description", "Description", &values.description),
         choice_of(
            "form.format",
            "Format",
            format,
            optional(DEFAULT_TEXT, &self.formats),
         ),
         row(
            "form.seed_row",
            vec![
               Element::number("form.seed", "Seed", seed, 0, MOST_SEED.max(seed)),
               Element::check("form.no_escape", "No escape", values.no_escape),
            ],
         ),
         owner_texts.with_tip(
            "The transcript shows the texts of the effect logic (text, volatile and side condition events); off: the \
             engine's default transcript",
         ),
         row(
            "form.weather_row",
            vec![
               choice_of(
                  "form.weather",
                  "Weather",
                  weather,
                  optional(NONE_TEXT, weathers),
               ),
               Element::number(
                  "form.weather_turns",
                  "turns",
                  values.weather_turns,
                  0,
                  MOST_TURNS,
               )
               .lowest_as(DEFAULT_TEXT),
            ],
         ),
      ]
   }

   fn script(&self, values: &Values) -> Vec<Element> {
      let lines = |id: &str, title: &str, text: &str, hint: &str| {
         Element::new(Kind::Lines, id, title)
            .with_value(text)
            .with_hint(hint)
      };
      let mut traces: Vec<Element> = TRACES
         .iter()
         .map(|name| Element::check(format!("{TRACE}{name}"), *name, values.traces.contains(name)))
         .collect();
      traces.insert(0, Element::text("form.traces_title", "Traces"));
      vec![
         lines(
            "form.choices",
            "Scripted choices (the last line repeats; none: the first usable move)",
            &values.choices,
            "one turn per line: first | run | move 2 | move Strike @1 | switch 1\n(several on a line, joined by |, \
             are one per field position)",
         ),
         lines(
            "form.answers",
            "Answers to effect requests",
            &values.answers,
            "in order: learn_move 0 | switch_target 1 | choice 2",
         ),
         row(
            "form.stop_row",
            vec![
               choice_of("form.stop", "Stop", &values.stop, STOP_KINDS),
               Element::number("form.stop_count", "", values.stop_count, 1, MOST_COUNT)
                  .when(values.stop != STOP_END),
            ],
         ),
         row("form.traces", traces),
      ]
   }

   /// Everything it shows.
   pub fn form(&self) -> Element {
      let Some(values) = &self.values else {
         return Element::group(
            Kind::Scroll,
            "form",
            vec![Element::note("form.none", "No scenario.")],
         );
      };
      let mut elements = self.head(values);
      elements.extend([
         Element::heading(
            "form.parties_title",
            "Parties (a party of the data, or its own members)",
         ),
         self.table(Table::Parties, values),
         self.buttons(Table::Parties, "Another party (the foe's side)"),
         Element::heading("form.members_title", self.member_title()),
         self.table(Table::Members, values).when(self.has_own_members()),
         self.buttons(Table::Members, "A member of the selected party"),
         Element::heading(
            "form.pokes_title",
            "State pokes (battler values right after the start; empty: as it is)",
         ),
         self.table(Table::Pokes, values),
         self.buttons(Table::Pokes, ""),
      ]);
      elements.extend(self.script(values));

      if !self.problems.is_empty() {
         elements.push(Element::problem("form.problem", self.problems.join("\n")));
      }

      Element::group(Kind::Scroll, "form", vec![column("form.all", elements)])
   }

   // -- input --------------------------------------------------------------------------------------------------------

   fn pick(&mut self, project: &BattleProject, table: Table, at: usize) {
      match table {
         Table::Members => self.member = Some(at),
         Table::Pokes => self.poke = Some(at),
         Table::Parties if at != self.party => {
            self.party = at;
            self.member = None;
            let party = self.shown_party();
            let members = party.map_or(Vec::new(), |party| members_of(project, party));

            if let Some(values) = &mut self.values {
               values.members = rows_of(&members, &MEMBER_COLUMNS);
            }
         }
         Table::Parties => {}
      }
   }

   fn add(&mut self, project: &BattleProject, table: Table) -> FormDeed {
      let Some(mut data) = self.data.clone() else {
         return FormDeed::Done;
      };
      let species = self.lists.get("species").and_then(|names| names.first());
      let joins = (table == Table::Members).then_some(self.party);
      let member = Json::object([
         ("species", Json::from(species.map_or("", String::as_str))),
         ("level", project.new_member_level(Some(&data), joins).into()),
      ]);

      if !data.has("parties") {
         data.set("parties", Json::Array(Vec::new()));
      }

      let next = |list: &mut Json, key: &str, entry: Json| {
         if list.list(key).is_none() {
            list.set(key, Json::Array(Vec::new()));
         }

         list.list_mut(key).map_or(0, |entries| {
            entries.push(entry);
            entries.len() - 1
         })
      };

      match table {
         Table::Parties => {
            let party = Json::object([
               ("side", FOE_SIDE.into()),
               ("controller", CONTROLLERS[0].into()),
               ("members", Json::Array(vec![member])),
            ]);
            self.party = next(&mut data, "parties", party);
            self.member = None;
         }
         Table::Members => {
            let parties = data.list_mut("parties");
            let party = parties.and_then(|parties| parties.get_mut(self.party));

            match party.filter(|party| party.as_object().is_some() && !party.has("data")) {
               Some(party) => self.member = Some(next(party, "members", member)),
               None => {
                  return FormDeed::Say("Pick a party with its own members (not a party of the data) first.");
               }
            }
         }
         Table::Pokes => {
            let poke = Json::object([("party", 0.into()), ("member", 0.into())]);
            self.poke = Some(next(&mut data, "pokes", poke));
         }
      }

      FormDeed::Write(table.add_label(), data)
   }

   fn remove(&mut self, table: Table) -> FormDeed {
      let (Some(mut data), Some(at)) = (self.data.clone(), self.chosen(table)) else {
         return FormDeed::Done;
      };
      let entries = match table {
         Table::Parties => data.list_mut("parties"),
         Table::Pokes => data.list_mut("pokes"),
         Table::Members => {
            let parties = data.list_mut("parties");
            let party = parties.and_then(|parties| parties.get_mut(self.party));
            party
               .filter(|party| !party.has("data"))
               .and_then(|party| party.list_mut("members"))
         }
      };

      match entries.filter(|entries| at < entries.len()) {
         Some(entries) => {
            entries.remove(at);
            FormDeed::Write(table.remove_label(), data)
         }
         None => FormDeed::Done,
      }
   }

   /// Changes what the form says, and makes the scenario of it when that is one.
   fn change(
      &mut self,
      project: &BattleProject,
      label: &'static str,
      change: impl FnOnce(&mut Values),
   ) -> FormDeed {
      let (Some(values), Some(data)) = (&mut self.values, &self.data) else {
         return FormDeed::Done;
      };
      change(values);

      match values.read(project, data, self.party) {
         Ok(next) if next != *data => FormDeed::Write(label, next),
         Ok(_) => {
            self.show_data(project);
            FormDeed::Done
         }
         Err(problem) => {
            self.problems = vec![problem.to_string()];
            FormDeed::Done
         }
      }
   }

   fn table_input(
      &mut self,
      project: &BattleProject,
      table: Table,
      part: &str,
      input: &Input,
   ) -> Option<FormDeed> {
      match (part, input) {
         ("", Input::Value(at)) => {
            if let Ok(at) = at.parse() {
               self.pick(project, table, at);
            }

            Some(FormDeed::Done)
         }
         ("", Input::EditCell(at, column, text)) => {
            let at: usize = at.parse().ok()?;

            if table == Table::Members && !self.has_own_members() {
               return Some(FormDeed::Done);
            }

            let change = |values: &mut Values| {
               let cell = values
                  .table_mut(table)
                  .get_mut(at)
                  .and_then(|cells| cells.get_mut(*column));

               if let Some(cell) = cell {
                  *cell = text.clone();
               }
            };
            Some(self.change(project, table.edit_label(), change))
         }
         (".add", _) => Some(self.add(project, table)),
         (".remove", _) => Some(self.remove(table)),
         _ => None,
      }
   }

   /// Takes what the user did with one of its elements; nothing when it is none of them.
   pub fn input(&mut self, project: &BattleProject, id: &str, input: &Input) -> Option<FormDeed> {
      let field = id.strip_prefix(FIELD)?;
      let table = Table::ALL
         .into_iter()
         .find_map(|table| Some((table, id.strip_prefix(table.id())?)));

      if let Some((table, part)) = table {
         return self.table_input(project, table, part, input);
      }

      let text = input.text()?.to_string();
      let number = input.number();
      let named = |nothing: &str| Some(text.clone()).filter(|text| !text.is_empty() && text != nothing);

      if let Some(name) = id.strip_prefix(TRACE) {
         let change = |values: &mut Values| {
            let is_on = |own: &&str| {
               if *own == name {
                  input.flag()
               } else {
                  values.traces.contains(own)
               }
            };
            values.traces = TRACES.into_iter().filter(is_on).collect();
         };
         return Some(self.change(project, "Scenario traces", change));
      }

      let deed = match (field, number) {
         ("name", _) => self.change(project, "Scenario name", |own| own.name = text),
         ("description", _) => self.change(project, "Scenario description", |own| own.description = text),
         ("format", _) => {
            let format = named(DEFAULT_TEXT);
            self.change(project, "Scenario format", |own| own.format = format)
         }
         ("seed", Some(seed)) => self.change(project, "Scenario seed", |own| own.seed = seed.into()),
         ("no_escape", _) => self.change(project, "No escape", |own| own.no_escape = input.flag()),
         ("owner_texts", _) => self.change(project, "Owner texts", |own| own.owner_texts = input.flag()),
         ("weather", _) => {
            let weather = named(NONE_TEXT);
            self.change(project, "Field weather", |own| own.weather = weather)
         }
         ("weather_turns", Some(turns)) => {
            self.change(project, "Weather turns", |own| own.weather_turns = turns)
         }
         ("choices", _) => self.change(project, "Choices and answers", |own| own.choices = text),
         ("answers", _) => self.change(project, "Choices and answers", |own| own.answers = text),
         ("stop", _) => self.change(project, "Stop condition", |own| own.stop = text),
         ("stop_count", Some(count)) => self.change(project, "Stop condition", |own| own.stop_count = count),
         _ => return None,
      };
      Some(deed)
   }

   /// The traces the scenario asks for.
   pub fn asks_for(&self, trace: &str) -> bool {
      self
         .values
         .as_ref()
         .is_some_and(|values| values.traces.contains(&trace))
   }
}
