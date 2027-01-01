//! The panel of the parties: who fights, who presents them, and their introduction.

use std::rc::Rc;

use crate::battle::Kind as ListKind;
use crate::battle::members::{MEMBERS_KEY, MemberFields, SHOWN_KEY};
use crate::battle::presenters::FOE_SIDE;
use crate::battle::rules::StatInput;
use crate::compilers::battle::common::U16_MAX;
use crate::compilers::battle::content::DEFAULT_RANK;
use crate::json::{Json, plain};
use crate::studio::battle::{
   BattleSession, Desk, EntryList, NONE_TEXT, Panel, choice_of, chosen, column, row,
};
use crate::studio::form::{Element, Input, Kind, Row};
use crate::studio::page::Answer;

/// What the ids of a member's elements and of its moves start with.
const MEMBER: &str = "member.";
const MOVE: &str = "move:";

/// The key of the choice for the battle's own AI profile.
const USUAL_PROFILE: &str = "";

/// The panel.
pub struct PartiesPanel {
   desk: Desk,
   entries: EntryList,
   /// The party the choices below are of.
   shown: Option<String>,
   presenter: usize,
   /// The presenter to add.
   added: String,
   member: usize,
}

impl PartiesPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::new(session),
         entries: EntryList::new(ListKind::Parties),
         shown: None,
         presenter: 0,
         added: String::new(),
         member: 0,
      }
   }

   fn entry(&self) -> Option<Json> {
      let name = self.entries.chosen()?;
      let entry = self.desk.project.entry(ListKind::Parties, name).ok()?;
      Some(entry.clone())
   }

   fn set(&mut self, key: &str, value: Option<Json>, label: &str) {
      if let Some(name) = self.entries.chosen() {
         self.desk.set_field(ListKind::Parties, name, key, value, label);
      }
   }

   /// The presenters the party does not show yet.
   fn other_presenters(&self, own: &[String]) -> Vec<String> {
      let names = self.desk.project.names(ListKind::Presenters).into_iter();
      names.filter(|name| !own.contains(name)).collect()
   }

   // -- presenters ---------------------------------------------------------------------------------------------------

   fn presenters(&self, entry: &Json) -> Element {
      let project = &self.desk.project;
      let own = shown_presenters(entry);
      let others = self.other_presenters(&own);
      let rows = own.iter().enumerate();
      let rows = rows.map(|(at, name)| Row::new(at.to_string(), [name])).collect();
      let can_add = !others.is_empty() && own.len() < project.presenters_max();
      let button = |id: &str, label: &str, tip: &str| Element::button(id, label, tip).when(!own.is_empty());
      let buttons = vec![
         choice_of("presenter.name", "", &self.added, &others),
         Element::button("presenter.add", "Add", "").when(can_add),
         button("presenter.remove", "Remove", ""),
         button("presenter.up", "Up", "Enters earlier"),
         button("presenter.down", "Down", "Enters later"),
      ];
      let title = format!("{} (the first enters first)", self.desk.words("presenter"));
      Element::section(
         "presenters",
         title,
         true,
         vec![
            Element::rows("presenter.list", self.presenter.to_string(), rows),
            row("presenter.buttons", buttons),
         ],
      )
   }

   fn presenter_input(&mut self, part: &str, input: &Input, entry: &Json) {
      let mut own = shown_presenters(entry);
      let at = self.presenter;
      let party = self.entries.chosen().unwrap_or_default().to_string();

      match part {
         "list" => self.presenter = input.text().and_then(|key| key.parse().ok()).unwrap_or(at),
         "name" => self.added = input.text().unwrap_or_default().to_string(),
         "add" if !self.added.is_empty() => {
            let (label, name) = (format!("Attach {}", self.desk.word("presenter")), &self.added);
            self
               .desk
               .edit(&label, |project| project.attach_presenter(&party, name));
         }
         "remove" => {
            let label = format!("Detach {}", self.desk.word("presenter"));

            if let Some(name) = own.get(at) {
               self
                  .desk
                  .edit(&label, |project| project.detach_presenter(&party, name));
            }
         }
         "up" | "down" => {
            let to = at.checked_add_signed(if part == "up" { -1 } else { 1 });
            let Some(to) = to.filter(|to| *to < own.len() && at < own.len()) else {
               return;
            };
            own.swap(at, to);
            let label = format!("Reorder {}", self.desk.words("presenter"));
            let own = Json::array(own.iter().map(String::as_str));
            self.set(SHOWN_KEY, Some(own), &label);
            self.presenter = to;
         }
         _ => {}
      }
   }

   // -- members ------------------------------------------------------------------------------------------------------

   fn members(&self, entry: &Json) -> Element {
      let level = self.desk.word("level");
      let members = entry.entries(MEMBERS_KEY);
      let text = |member: &Json, key: &str| member.get(key).map_or("?".to_string(), plain);
      let rows = members.iter().enumerate().map(|(at, member)| {
         let line = format!("{}  {level} {}", text(member, "species"), text(member, "level"));
         Row::new(at.to_string(), [line])
      });
      let can_add = (members.len() as i64) < self.desk.project.party_size();
      let buttons = vec![
         Element::button("member.add", format!("Add {}", self.desk.word("creature")), "").when(can_add),
         Element::button("member.remove", "Remove", "").when(!members.is_empty()),
      ];
      let mut elements = vec![
         Element::rows("member.list", self.member.to_string(), rows.collect()),
         row("member.buttons", buttons),
      ];
      elements.extend(
         members
            .get(self.member)
            .map(|member| self.member_form(member))
            .into_iter()
            .flatten(),
      );
      Element::section("members", "Members", true, elements)
   }

   fn member_form(&self, member: &Json) -> Vec<Element> {
      let project = &self.desk.project;
      let word = |concept: &str| self.desk.word(concept);
      let text = |key: &str| member.text(key).filter(|text| !text.is_empty());
      let slots = project.passive_slot_names();
      let genes = StatInput::Gene;
      let most_genes = project.role_max(genes.role());
      let moves = with_none(project.names(ListKind::Moves));
      let own_moves = self.member_moves(member);
      let boxes = own_moves
         .iter()
         .enumerate()
         .map(|(at, own)| choice_of(&format!("{MEMBER}{MOVE}{at}"), "", own, &moves));
      let title = format!("{} (none: learnset)", self.desk.words("move"));
      let moves = std::iter::once(Element::text("member.moves_title", title)).chain(boxes);
      let optional = |id: &str, kind: ListKind| {
         let shown = text(id).unwrap_or(NONE_TEXT);
         choice_of(
            &format!("{MEMBER}{id}"),
            &word(id),
            shown,
            with_none(project.names(kind)),
         )
      };
      vec![
         row(
            "member.who",
            vec![
               choice_of(
                  "member.species",
                  &word("species"),
                  text("species").unwrap_or_default(),
                  project.names(ListKind::Species),
               ),
               Element::number(
                  "member.level",
                  word("level"),
                  member.integer("level").unwrap_or(1),
                  1,
                  project.level_max(),
               ),
               optional("item", ListKind::Items),
            ],
         ),
         row(
            "member.traits",
            vec![
               choice_of(
                  "member.passive",
                  &format!("{} slot", word("passive")),
                  &passive_slot(member, &slots),
                  &slots,
               ),
               Element::number(
                  "member.genes",
                  word("genes"),
                  member.integer("genes").unwrap_or_default(),
                  0,
                  most_genes,
               ),
               optional("trait", ListKind::Traits),
            ],
         ),
         row("member.moves", moves.collect()),
      ]
   }

   /// The moves of a member, one per slot; [`NONE_TEXT`] for an empty one.
   fn member_moves(&self, member: &Json) -> Vec<String> {
      let own = member.entries("moves").iter();
      let mut moves: Vec<String> = own
         .map(|own| own.as_text().unwrap_or(NONE_TEXT).to_string())
         .collect();
      let slots = usize::try_from(self.desk.project.move_slots()).unwrap_or_default();
      moves.resize(slots, NONE_TEXT.to_string());
      moves
   }

   fn set_member(&mut self, entry: &Json, key: &str, value: Option<Json>) {
      let mut members = entry.entries(MEMBERS_KEY).to_vec();
      let Some(member) = members.get_mut(self.member) else {
         return;
      };

      if member.get(key) == value.as_ref() {
         return;
      }

      match value {
         Some(value) => member.set(key, value),
         None => {
            member.remove(key);
         }
      }

      self.set(MEMBERS_KEY, Some(Json::Array(members)), "Edit members");
   }

   fn add_member(&mut self, party: &str, entry: &Json) {
      let project = Rc::clone(&self.desk.project);
      let Some(species) = project.names(ListKind::Species).into_iter().next() else {
         return;
      };
      let last = entry.entries(MEMBERS_KEY).last();
      let last = last.and_then(|member| member.integer("level"));
      let level = last.filter(|level| (1..=project.level_max()).contains(level));
      let added = self.desk.edit("Add member", |project| {
         project.add_member(party, &species, level.unwrap_or(1), &MemberFields::default())
      });
      self.member = added.unwrap_or(self.member);
   }

   fn member_input(&mut self, part: &str, input: &Input, entry: &Json) {
      let text = input.text().unwrap_or_default();
      let party = self.entries.chosen().unwrap_or_default().to_string();
      let member = entry.entries(MEMBERS_KEY).get(self.member);

      match part {
         "list" => self.member = text.parse().unwrap_or(self.member),
         "add" => self.add_member(&party, entry),
         "remove" => {
            let at = self.member as i64;
            self
               .desk
               .edit("Remove member", |project| project.remove_member(&party, at));
         }
         "species" => self.set_member(entry, part, Some(text.into())),
         "item" | "trait" => self.set_member(entry, part, chosen(text).map(Json::from)),
         "level" | "genes" => {
            if let Some(number) = input.number() {
               self.set_member(entry, part, Some(number.into()));
            }
         }
         "passive" => {
            let slots = self.desk.project.passive_slot_names();
            let is_new = member.is_some_and(|member| passive_slot(member, &slots) != text);

            if is_new && !text.is_empty() {
               self.set_member(entry, part, Some(text.into()));
            }
         }
         _ => {
            let at = part.strip_prefix(MOVE).and_then(|at| at.parse::<usize>().ok());
            let (Some(at), Some(member)) = (at, member) else {
               return;
            };
            let mut moves = self.member_moves(member);

            if let Some(own) = moves.get_mut(at) {
               *own = text.to_string();
            }

            let moves: Vec<&str> = moves.iter().filter_map(|own| chosen(own)).collect();
            let moves = (!moves.is_empty()).then(|| Json::array(moves));
            self.set_member(entry, "moves", moves);
         }
      }
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   fn details(&self) -> Vec<Element> {
      let (Some(name), Some(entry)) = (self.entries.chosen(), self.entry()) else {
         return vec![self.desk.errors()];
      };
      let project = &self.desk.project;
      let usual = project.default_ai_profile();
      let usual = format!("default ({})", usual.as_deref().unwrap_or("None"));
      let own_profile = entry.text("ai").unwrap_or(USUAL_PROFILE);
      let mut profiles = project.ai_profile_names();

      if own_profile != USUAL_PROFILE && !profiles.iter().any(|name| name == own_profile) {
         profiles.push(own_profile.to_string());
      }

      let profiles = profiles.into_iter().map(|name| (name.clone(), name));
      let profiles = std::iter::once((USUAL_PROFILE.to_string(), usual)).chain(profiles);
      let intro = project.intro(name, None, FOE_SIDE).map_or_else(
         |problem| format!("(no intro: {problem})"),
         |lines| lines.join("\n"),
      );
      let reward = entry.integer("reward").unwrap_or_default();
      let rank = entry.integer("rank").unwrap_or(DEFAULT_RANK);
      let may_escape = entry.get("escape").and_then(Json::as_bool) != Some(false);
      vec![
         row(
            "numbers",
            vec![
               Element::number(
                  "reward",
                  format!("{} (base)", self.desk.word("reward")),
                  reward,
                  0,
                  U16_MAX,
               ),
               Element::number("rank", "Rank", rank, 0, project.rank_max()),
               Element::check("escape", "the player may escape", may_escape),
               Element::choice("ai", "AI", own_profile, profiles),
            ],
         ),
         self.presenters(&entry),
         self.members(&entry),
         Element::text(
            "intro.title",
            format!("Intro (first {}, foe side)", self.desk.word("format")),
         ),
         Element::text("intro", intro),
         self.desk.errors(),
      ]
   }
}

/// The presenters of a party.
fn shown_presenters(entry: &Json) -> Vec<String> {
   let own = entry.entries(SHOWN_KEY).iter();
   own.filter_map(Json::as_text).map(str::to_string).collect()
}

/// The name of the slot a member's passive is of.
fn passive_slot(member: &Json, slots: &[String]) -> String {
   match member.get("passive") {
      None => slots.first().cloned().unwrap_or_default(),
      Some(own) => {
         let place = own.as_integer().and_then(|at| usize::try_from(at).ok());
         let named = place.and_then(|at| slots.get(at));
         named.cloned().unwrap_or_else(|| plain(own))
      }
   }
}

/// Names after a choice for none.
fn with_none(names: Vec<String>) -> Vec<String> {
   std::iter::once(NONE_TEXT.to_string()).chain(names).collect()
}

impl Panel for PartiesPanel {
   fn id(&self) -> &'static str {
      "parties"
   }

   fn title(&self) -> String {
      self.desk.project.kind_label(ListKind::Parties, true)
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      self.entries.refresh(&self.desk.project);
      let party = self.entries.chosen().map(str::to_string);

      if party != self.shown {
         self.shown = party;
         (self.presenter, self.member) = (0, 0);
      }

      let entry = self.entry().unwrap_or_default();
      let own = shown_presenters(&entry);
      let last = |count: usize| count.saturating_sub(1);
      self.presenter = self.presenter.min(last(own.len()));
      self.member = self.member.min(last(entry.entries(MEMBERS_KEY).len()));
      let others = self.other_presenters(&own);

      if !others.contains(&self.added) {
         self.added = others.into_iter().next().unwrap_or_default();
      }
   }

   fn form(&self) -> Element {
      let details = Element::group(Kind::Scroll, "details", vec![column("fields", self.details())]);
      Element::group(
         Kind::Split,
         "parties",
         vec![self.entries.form(&self.desk), details.growing()],
      )
      .growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      if self.entries.input(&mut self.desk, id, &input) {
         return;
      }

      let Some(entry) = self.entry() else {
         return;
      };

      if let Some(part) = id.strip_prefix("presenter.") {
         self.presenter_input(part, &input, &entry);
         return;
      }

      if let Some(part) = id.strip_prefix(MEMBER) {
         self.member_input(part, &input, &entry);
         return;
      }

      match id {
         "reward" | "rank" => {
            if let Some(number) = input.number() {
               self.set(id, Some(number.into()), &format!("Set {id}"));
            }
         }
         "escape" => {
            let value = (!input.flag()).then_some(Json::Bool(false));
            self.set(id, value, "Set escape");
         }
         "ai" => {
            let profile = input.text().filter(|profile| *profile != USUAL_PROFILE);
            self.set(id, profile.map(Json::from), "Set AI profile");
         }
         _ => {}
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      self.entries.answer(&mut self.desk, id, answer);
   }

   fn choose(&mut self, what: &str) -> bool {
      self.entries.choose(&self.desk.project, what)
   }
}
