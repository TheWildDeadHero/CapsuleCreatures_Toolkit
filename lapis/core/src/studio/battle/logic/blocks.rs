//! The block view of effect logic: an owner's handlers and statements as a tree, the statements that can be put in,
//! and the fields of the chosen one.

use std::collections::HashSet;

use super::effect_text::EffectWords;
use super::expression_code::{Draft, code_line, complete_word};
use super::pickers::{CallPicker, INSERT_CALL, INSERT_READ, ReadPicker, titled};
use crate::battle::effect_edits::{
   FLAG_IS_SET, Field, FieldKind, delete_statement, field_text, insert_statement_text, move_statement,
   move_statement_to, set_field, statement_fields,
};
use crate::battle::effect_handlers::{handler_line, statement_line};
use crate::battle::effect_lists::NameLists;
use crate::battle::effect_palette::Template;
use crate::compilers::effects::references::BATTLER_SUBJECTS;
use crate::compilers::effects::{Step, TreePath, statement_blocks};
use crate::compilers::ruleset::Range;
use crate::error::Outcome;
use crate::json::Json;
use crate::studio::battle::{choice_of, column, row};
use crate::studio::canvas::Paint;
use crate::studio::form::{Element, Input, Kind, Row, Side, Tone};
use crate::studio::page::Completion;

const TREE: &str = "blocks";
const PALETTE: &str = "palette";
const INSERT: &str = "palette.insert";
const UP: &str = "statement.up";
const DOWN: &str = "statement.down";
const DELETE: &str = "statement.delete";

/// Starts the name of a field's element.
const FIELD: &str = "field:";

/// Starts the key of a group of the palette.
const GROUP: &str = "group:";

/// Shown in a block without statements.
const EMPTY_TEXT: &str = "(empty)";

const HANDLERS: &str = "handlers";
const BODY: &str = "body";

/// The only field of a handler: when it runs.
const WHEN: Field = ("when", FieldKind::OptionalExpression);

/// Width the palette starts with, in pixels.
const PALETTE_WIDTH: i32 = 220;

/// The group of the statements that decide what runs.
const CONTROL: &str = "Control";

/// The palette's groups with a color of their own.
const GROUP_COLORS: [(&str, Paint); 4] = [
   (CONTROL, Paint(0xFF_3D_7F_D6)),
   ("Values", Paint(0xFF_9A_5F_D0)),
   ("Results", Paint(0xFF_C0_50_7A)),
   ("Presentation", Paint(0xFF_2F_9A_52)),
];

/// The palette's group of a statement; the other ones do something in the battle and have no color.
fn group_of(statement: &str) -> &'static str {
   match statement {
      "if" | "chance" | "repeat" | "for" | "call" => CONTROL,
      "let" | "assign" => "Values",
      "modify" | "immune" | "block" | "stop" | "fail" | "return" | "yield" | "ask" => "Results",
      "text" | "say" | "announce" | "cue" => "Presentation",
      _ => "",
   }
}

fn group_color(group: &str) -> Option<Paint> {
   let own = GROUP_COLORS.iter().find(|(name, _)| *name == group);
   own.map(|(_, color)| *color)
}

/// What a row of the tree is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
   Handler,
   Comment,
   Statement,
   /// A block: one without statements, or what runs otherwise.
   Block,
}

/// A row's part of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Place {
   part: Part,
   path: TreePath,
}

/// A change of an owner's tree; it may give the statement to choose then.
pub type TreeChange = Box<dyn FnOnce(&mut Json) -> Outcome<Option<TreePath>>>;

/// What an input asks the panel to do.
pub enum BlockDeed {
   /// Nothing: the view took care of it.
   Done,
   /// To change the owner's tree, under a name.
   Change(String, TreeChange),
}

/// What the view needs to know of the owner.
pub struct BlockScene<'a> {
   /// The owner's tree.
   pub tree: Option<&'a Json>,
   /// Whether it can be changed.
   pub is_usable: bool,
   /// The words of the language.
   pub words: &'a EffectWords,
}

/// The view.
#[derive(Default)]
pub struct BlockView {
   chosen: Option<Place>,
   closed: HashSet<String>,
   /// The chosen template.
   template: Option<usize>,
   templates: Vec<Template>,
   lists: NameLists,
   words: Vec<String>,
   draft: Draft,
   /// The expression field used last, and the cursor in it.
   last_field: Option<(String, Option<usize>)>,
   read: ReadPicker,
   call: CallPicker,
   /// What the expressions of the chosen statement can give, by field.
   ranges: Vec<(&'static str, Option<Range>)>,
}

impl Part {
   const ALL: [Self; 4] = [Self::Handler, Self::Comment, Self::Statement, Self::Block];

   fn key(self) -> &'static str {
      match self {
         Self::Handler => "handler",
         Self::Comment => "comment",
         Self::Statement => "stmt",
         Self::Block => "block",
      }
   }
}

impl Place {
   fn new(part: Part, path: TreePath) -> Self {
      Self { part, path }
   }

   fn key(&self) -> String {
      let steps = self.path.steps().iter().map(|step| match step {
         Step::Key(key) => key.clone(),
         Step::Index(index) => index.to_string(),
      });
      format!("{}:{}", self.part.key(), steps.collect::<Vec<_>>().join("/"))
   }

   fn read(key: &str) -> Option<Self> {
      let (part, path) = key.split_once(':')?;
      let part = Part::ALL.into_iter().find(|own| own.key() == part)?;
      Some(Self::new(part, TreePath::read(path)))
   }

   /// The handler it is in.
   fn handler(&self) -> Option<usize> {
      match self.path.steps().get(1) {
         Some(Step::Index(index)) => Some(*index),
         _ => None,
      }
   }
}

fn is_comment(node: &Json) -> bool {
   node.text("stmt") == Some("comment")
}

/// Whether a field is written as an expression.
fn is_written(kind: FieldKind) -> bool {
   kind.is_expression() || kind == FieldKind::Expressions
}

/// The rows of a tree.
struct RowMaker<'a> {
   closed: &'a HashSet<String>,
   rows: Vec<Row>,
}

impl RowMaker<'_> {
   fn add(&mut self, place: Place, text: String, depth: usize, has_rows: bool) -> &mut Row {
      let key = place.key();
      let row = Row::new(&key, [text]).below(depth);
      self.rows.push(if has_rows {
         row.grouping(!self.closed.contains(&key))
      } else {
         row
      });
      let last = self.rows.len() - 1;
      &mut self.rows[last]
   }

   fn block(&mut self, path: &TreePath, statements: &[Json], depth: usize) {
      if statements.is_empty() {
         let place = Place::new(Part::Block, path.clone());
         self.add(place, EMPTY_TEXT.to_string(), depth, false).tone = Tone::Faint;
      }

      for (index, statement) in statements.iter().enumerate() {
         self.statement(&path.index(index), statement, depth);
      }
   }

   fn statement(&mut self, path: &TreePath, statement: &Json, depth: usize) {
      let blocks = statement_blocks(statement.text("stmt").unwrap_or_default());
      let place = Place::new(Part::Statement, path.clone());
      let row = self.add(place, statement_line(statement), depth, !blocks.is_empty());

      if is_comment(statement) {
         row.tone = Tone::Faint;
      } else {
         row.color = group_color(group_of(statement.text("stmt").unwrap_or_default()));
      }

      for (at, key) in blocks.iter().enumerate() {
         let path = path.key(key);

         if at == 0 {
            self.block(&path, statement.entries(key), depth + 1);
         } else if statement.has(key) {
            let place = Place::new(Part::Block, path.clone());
            self.add(place, "else".to_string(), depth + 1, true).color = group_color(CONTROL);

            for (index, inner) in statement.entries(key).iter().enumerate() {
               self.statement(&path.index(index), inner, depth + 2);
            }
         }
      }
   }

   fn owner(&mut self, tree: &Json) {
      let handlers = TreePath::default().key(HANDLERS);

      for (index, handler) in tree.entries(HANDLERS).iter().enumerate() {
         let path = handlers.index(index);
         let text = handler_line(handler);

         if is_comment(handler) {
            self.add(Place::new(Part::Comment, path), text, 0, false).tone = Tone::Faint;
         } else {
            self
               .add(Place::new(Part::Handler, path.clone()), text, 0, true)
               .is_bold = true;
            self.block(&path.key(BODY), handler.entries(BODY), 1);
         }
      }
   }
}

impl BlockView {
   /// Takes the battle's names, the statements to offer and what expressions can name.
   pub fn set_names(&mut self, lists: NameLists, templates: Vec<Template>, words: Vec<String>) {
      self.read.set_lists(lists.clone());
      self.lists = lists;
      self.template = self.template.filter(|at| *at < templates.len());
      self.templates = templates;
      self.words = words;
   }

   /// Forgets what is chosen: another owner is shown.
   pub fn clear(&mut self) {
      self.choose(None);
      self.closed.clear();
   }

   fn choose(&mut self, place: Option<Place>) {
      if self.chosen != place {
         self.chosen = place;
         self.draft = Draft::default();
         self.last_field = None;
      }
   }

   /// Follows the tree; `range_of` tells what an expression at a path can give.
   pub fn follow(&mut self, scene: &BlockScene<'_>, range_of: impl Fn(&TreePath) -> Option<Range>) {
      let is_there = |place: &Place| scene.tree.is_some_and(|tree| place.path.node(tree).is_some());

      if !self.chosen.as_ref().is_some_and(is_there) {
         self.choose(None);
      }

      let fields = self.fields(scene);
      let written = fields.iter().filter(|(_, kind)| is_written(*kind));
      let place = self.chosen.as_ref();
      let range = |key: &str| range_of(&place?.path.key(key));
      let ranges = written.map(|(key, _)| (*key, range(key))).collect();
      self.ranges = ranges;
   }

   /// Chooses a handler, unless something in it is chosen.
   pub fn choose_handler(&mut self, index: usize) {
      if self.chosen.as_ref().and_then(Place::handler) != Some(index) {
         let path = TreePath::default().key(HANDLERS).index(index);
         self.choose(Some(Place::new(Part::Handler, path)));
      }
   }

   /// The handler something is chosen in.
   pub fn handler(&self) -> Option<usize> {
      let place = self.chosen.as_ref().filter(|place| place.part != Part::Comment)?;
      place.handler()
   }

   /// Chooses a statement.
   pub fn choose_statement(&mut self, path: TreePath) {
      self.choose(Some(Place::new(Part::Statement, path)));
   }

   fn node<'a>(&self, scene: &BlockScene<'a>) -> Option<&'a Json> {
      self.chosen.as_ref()?.path.node(scene.tree?)
   }

   /// The fields of what is chosen.
   fn fields(&self, scene: &BlockScene<'_>) -> Vec<Field> {
      match (self.chosen.as_ref().map(|place| place.part), self.node(scene)) {
         (Some(Part::Handler), Some(_)) => vec![WHEN],
         (Some(Part::Statement), Some(node)) => statement_fields(node.text("stmt").unwrap_or_default()),
         _ => Vec::new(),
      }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   fn tree(&self, scene: &BlockScene<'_>) -> Element {
      let mut maker = RowMaker {
         closed: &self.closed,
         rows: Vec::new(),
      };
      scene.tree.into_iter().for_each(|tree| maker.owner(tree));
      let chosen = self.chosen.as_ref().map(Place::key).unwrap_or_default();
      Element::rows(TREE, chosen, maker.rows)
         .dropping_between()
         .growing()
   }

   fn palette(&self, is_usable: bool) -> Element {
      let mut rows: Vec<Row> = Vec::new();
      let mut group = "";

      for (at, template) in self.templates.iter().enumerate() {
         if template.group != group {
            group = template.group;
            let key = format!("{GROUP}{group}");
            let is_open = !self.closed.contains(&key);
            rows.push(Row {
               color: group_color(group),
               ..Row::new(key, [group]).grouping(is_open)
            });
         }

         let row = Row::new(at.to_string(), [&template.label]).below(1);
         rows.push(match &template.text {
            Some(text) => row.with_tip(text),
            None => row
               .toned(Tone::Faint)
               .with_tip("the battle has no name for it yet"),
         });
      }

      let chosen = self.template.map(|at| at.to_string()).unwrap_or_default();
      let insert = Element::button(
         INSERT,
         "Insert",
         "Insert the palette's statement after the selected row (or into the selected block)",
      );
      column(
         "palette_side",
         vec![
            Element::rows(PALETTE, chosen, rows).growing(),
            insert.when(is_usable),
         ],
      )
      .wide(PALETTE_WIDTH)
   }

   /// Names a field's expression for its draft.
   fn field_place(&self, key: &str) -> String {
      let place = self.chosen.as_ref().map(Place::key).unwrap_or_default();
      format!("{place}/{key}")
   }

   /// What stops a text from being a field's.
   fn field_problem(&self, scene: &BlockScene<'_>, field: Field, text: &str) -> Option<String> {
      let path = &self.chosen.as_ref()?.path;
      let mut tree = scene.tree?.clone();
      let problem = set_field(&mut tree, path, field, text).err();
      problem.map(|problem| problem.to_string())
   }

   fn expression_field(&self, scene: &BlockScene<'_>, field: Field, stored: &str) -> Vec<Element> {
      let (key, _) = field;
      let id = format!("{FIELD}{key}");
      let is_wrong = |text: &str| self.field_problem(scene, field, text).is_some();
      let text = self.draft.shown(&self.field_place(key), stored, is_wrong);
      let range = self.ranges.iter().find(|(own, _)| *own == key);
      let range = match range {
         Some((_, Some((lowest, highest)))) if text.trim() == stored => format!("range {lowest}..{highest}"),
         _ => "range: ?".to_string(),
      };
      let line = code_line(&id, key, text, scene.words.marks(text)).when(scene.is_usable);
      let mut elements = vec![row(
         &format!("{id}.row"),
         vec![line.growing(), Element::note(format!("{id}.range"), range)],
      )];

      if let Some(problem) = (text.trim() != stored)
         .then(|| self.field_problem(scene, field, text))
         .flatten()
      {
         elements.push(Element::problem(format!("{id}.problem"), problem));
      }

      elements
   }

   fn field(&self, scene: &BlockScene<'_>, node: &Json, field: Field) -> Vec<Element> {
      let (key, kind) = field;
      let id = format!("{FIELD}{key}");
      let text = field_text(node, key, kind).unwrap_or_default();

      if is_written(kind) {
         return self.expression_field(scene, field, &text);
      }

      let optional = |names: Vec<String>, is_optional: bool| {
         let nothing = is_optional.then(String::new);
         nothing.into_iter().chain(names).collect::<Vec<_>>()
      };
      let of_list = |list: &str| self.lists.get(list).cloned().unwrap_or_default();
      let battlers = || BATTLER_SUBJECTS.map(str::to_string).to_vec();
      let line = |names: Vec<String>| Element::line(&id, key, &text).suggesting(names);
      let element = match kind {
         FieldKind::Flag => Element::check(&id, key, !text.is_empty()),
         FieldKind::Choice(words) => choice_of(&id, key, &text, words.iter().copied()),
         FieldKind::Id(list) => line(of_list(list)),
         FieldKind::OptionalId(list) => line(optional(of_list(list), true)),
         FieldKind::Subject => line(battlers()),
         FieldKind::OptionalSubject => line(optional(battlers(), true)),
         _ => Element::line(&id, key, &text),
      };
      vec![element.when(scene.is_usable)]
   }

   fn fields_box(&self, scene: &BlockScene<'_>) -> Element {
      let node = self.node(scene);
      let title = match (self.chosen.as_ref().map(|place| place.part), node) {
         (Some(Part::Handler), Some(node)) => format!("Handler: {}", handler_line(node)),
         (Some(Part::Statement), Some(node)) => {
            format!("Statement: {}", node.text("stmt").unwrap_or_default())
         }
         (Some(Part::Block), Some(_)) => "Block".to_string(),
         _ => "Selected: nothing".to_string(),
      };
      let fields = self.fields(scene).into_iter();
      let fields = fields.zip(std::iter::repeat(node));
      let elements =
         fields.flat_map(|(field, node)| node.map_or(Vec::new(), |node| self.field(scene, node, field)));
      titled("fields", &title, elements.collect())
   }

   /// Everything it shows.
   pub fn form(&self, scene: &BlockScene<'_>) -> Element {
      let is_statement = self
         .chosen
         .as_ref()
         .is_some_and(|place| place.part == Part::Statement);
      let can_move = scene.is_usable && is_statement;
      let button = |id: &str, label: &str| Element::button(id, label, "").when(can_move);
      let left = column(
         "blocks_side",
         vec![
            self.tree(scene),
            row(
               "statement.buttons",
               vec![button(UP, "Up"), button(DOWN, "Down"), button(DELETE, "Delete")],
            ),
         ],
      );
      let top = Element::group(
         Kind::Split,
         "blocks.split",
         vec![left.growing(), self.palette(scene.is_usable)],
      );
      let can_insert = scene.is_usable && self.expression_to_use(scene).is_some();
      column(
         "blocks.page",
         vec![
            top.growing(),
            self.fields_box(scene),
            self.read.form(can_insert),
            self.call.form(can_insert),
         ],
      )
   }

   // -- input --------------------------------------------------------------------------------------------------------

   /// Where a statement is put in: behind the chosen one, or at the end of the chosen block or handler.
   fn target(&self, scene: &BlockScene<'_>) -> Option<(TreePath, Option<usize>)> {
      let end_of = |handler: &TreePath| (handler.key(BODY), None);

      match &self.chosen {
         Some(Place {
            part: Part::Statement,
            path,
         }) => match path.split_last()? {
            (block, Step::Index(index)) => Some((block, Some(index + 1))),
            _ => None,
         },
         Some(Place {
            part: Part::Block,
            path,
         }) => Some((path.clone(), None)),
         Some(Place {
            part: Part::Handler,
            path,
         }) => Some(end_of(path)),
         _ => {
            let handlers = scene.tree?.entries(HANDLERS);
            let first = handlers.iter().position(|handler| !is_comment(handler))?;
            Some(end_of(&TreePath::default().key(HANDLERS).index(first)))
         }
      }
   }

   fn insert(&self, scene: &BlockScene<'_>, template: Option<usize>) -> BlockDeed {
      let text = template
         .and_then(|at| self.templates.get(at))
         .and_then(|own| own.text.clone());
      let (Some(text), Some((block, index))) = (text, self.target(scene)) else {
         return BlockDeed::Done;
      };
      change("Insert statement", move |tree| {
         let index = insert_statement_text(tree, &block, index, &text)?;
         Ok(Some(block.index(index)))
      })
   }

   fn move_chosen(&self, is_down: bool) -> BlockDeed {
      let Some(path) = self.statement() else {
         return BlockDeed::Done;
      };
      change("Move statement", move |tree| {
         let moved = move_statement(tree, &path, is_down)?;
         let next = match path.split_last() {
            Some((block, Step::Index(index))) if moved => {
               Some(block.index(if is_down { index + 1 } else { index - 1 }))
            }
            _ => None,
         };
         Ok(next)
      })
   }

   fn statement(&self) -> Option<TreePath> {
      let place = self
         .chosen
         .as_ref()
         .filter(|place| place.part == Part::Statement)?;
      Some(place.path.clone())
   }

   /// Moves a statement to a row: into its block, or before or behind it when a side is given.
   fn drop_at(scene: &BlockScene<'_>, moved: &str, onto: &str, side: Option<Side>) -> BlockDeed {
      let (Some(moved), Some(onto)) = (Place::read(moved), Place::read(onto)) else {
         return BlockDeed::Done;
      };

      if moved.part != Part::Statement || moved == onto {
         return BlockDeed::Done;
      }

      let is_above = side == Some(Side::Above);
      // Above a handler or a block is its start, anywhere else its end.
      let edge = is_above.then_some(0);
      let target = match onto.part {
         Part::Comment => None,
         Part::Handler => Some((onto.path.key(BODY), edge)),
         Part::Block => Some((onto.path.clone(), edge)),
         Part::Statement => {
            let word = scene
               .tree
               .and_then(|tree| onto.path.node(tree)?.text("stmt"))
               .unwrap_or_default();

            match (statement_blocks(word), onto.path.split_last()) {
               ([first, ..], _) if side.is_none() => Some((onto.path.key(first), None)),
               (_, Some((block, Step::Index(index)))) => Some((block, Some(index + usize::from(!is_above)))),
               _ => None,
            }
         }
      };
      let Some((block, index)) = target else {
         return BlockDeed::Done;
      };
      change("Move statement", move |tree| {
         move_statement_to(tree, &moved.path, &block, index).map(Some)
      })
   }

   /// The expression a read or a call goes in: the one used last, or the first.
   fn expression_to_use(&self, scene: &BlockScene<'_>) -> Option<Field> {
      let written: Vec<Field> = self
         .fields(scene)
         .into_iter()
         .filter(|(_, kind)| is_written(*kind))
         .collect();
      let last = self.last_field.as_ref().map(|(key, _)| key.as_str());
      let used = written.iter().find(|(key, _)| Some(*key) == last);
      used.or(written.first()).copied()
   }

   /// Puts a text into the expression used last, where the cursor is.
   fn insert_text(&mut self, scene: &BlockScene<'_>, text: &str) -> BlockDeed {
      let (Some(field), Some(node)) = (self.expression_to_use(scene), self.node(scene)) else {
         return BlockDeed::Done;
      };
      let (key, kind) = field;
      let stored = field_text(node, key, kind).unwrap_or_default();
      let is_wrong = |own: &str| self.field_problem(scene, field, own).is_some();
      let shown = self.draft.shown(&self.field_place(key), &stored, is_wrong);
      let count = shown.chars().count();
      let cursor = match &self.last_field {
         Some((own, Some(cursor))) if own == key => *cursor,
         _ => count,
      };
      let mut longer: String = shown.chars().take(cursor).collect();
      longer.push_str(text);
      let end = longer.chars().count();
      longer.extend(shown.chars().skip(cursor));
      self.last_field = Some((key.to_string(), Some(end)));
      self.field_given(scene, key, &longer)
   }

   /// Takes a field's new text; an expression that is not right yet stays as it is typed.
   fn field_given(&mut self, scene: &BlockScene<'_>, key: &str, text: &str) -> BlockDeed {
      let field = self.fields(scene).into_iter().find(|(own, _)| *own == key);
      let (Some(field), Some(node), Some(place)) = (field, self.node(scene), self.chosen.clone()) else {
         return BlockDeed::Done;
      };
      let (_, kind) = field;

      if is_written(kind) {
         self.draft = Draft::new(self.field_place(key), text);

         if self.field_problem(scene, field, text).is_some() {
            return BlockDeed::Done;
         }
      }

      if field_text(node, key, kind).is_ok_and(|stored| stored == text.trim()) {
         return BlockDeed::Done;
      }

      let text = text.to_string();
      change(&format!("Edit {key}"), move |tree| {
         set_field(tree, &place.path, field, &text)?;
         Ok(None)
      })
   }

   fn open_row(&mut self, key: &str, is_open: bool) {
      if is_open {
         self.closed.remove(key);
      } else {
         self.closed.insert(key.to_string());
      }
   }

   /// Takes what the user did with one of its elements; nothing when it is none of them.
   pub fn input(&mut self, scene: &BlockScene<'_>, id: &str, input: &Input) -> Option<BlockDeed> {
      if let Some(key) = id.strip_prefix(FIELD) {
         let kind = self.kind_of(scene, key)?;
         let text = match input.text()? {
            _ if kind == FieldKind::Flag => {
               if input.flag() {
                  FLAG_IS_SET
               } else {
                  ""
               }
            }
            text => text,
         };
         let is_other = self.last_field.as_ref().is_none_or(|(own, _)| own != key);

         if is_written(kind) && is_other {
            self.last_field = Some((key.to_string(), None));
         }

         return Some(self.guarded(scene, |view| view.field_given(scene, key, text)));
      }

      if self.read.input(id, input) || self.call.input(id, input) {
         return Some(BlockDeed::Done);
      }

      let deed = match (id, input) {
         (TREE | PALETTE, Input::OpenRow(key, is_open)) => {
            self.open_row(key, *is_open);
            BlockDeed::Done
         }
         (TREE, Input::Value(key)) => {
            self.choose(Place::read(key));
            BlockDeed::Done
         }
         (TREE, Input::DropRow(moved, onto)) => {
            self.guarded(scene, |_| Self::drop_at(scene, moved, onto, None))
         }
         (TREE, Input::DropBeside(moved, onto, side)) => {
            self.guarded(scene, |_| Self::drop_at(scene, moved, onto, Some(*side)))
         }
         (PALETTE, Input::Value(key)) => {
            self.template = key.parse().ok();
            BlockDeed::Done
         }
         (PALETTE, Input::ActivateRow(key)) => {
            let template = key.parse().ok();
            self.guarded(scene, |view| view.insert(scene, template))
         }
         (INSERT, _) => self.guarded(scene, |view| view.insert(scene, view.template)),
         (UP | DOWN, _) => self.guarded(scene, |view| view.move_chosen(id == DOWN)),
         (DELETE, _) => match self.statement() {
            Some(path) => self.guarded(scene, |_| {
               change("Delete statement", move |tree| {
                  delete_statement(tree, &path).map(|_| None)
               })
            }),
            None => BlockDeed::Done,
         },
         (INSERT_READ, _) => {
            let text = self.read.text();
            self.guarded(scene, |view| view.insert_text(scene, &text))
         }
         (INSERT_CALL, _) => {
            let text = self.call.text();
            self.guarded(scene, |view| view.insert_text(scene, &text))
         }
         _ => return None,
      };
      Some(deed)
   }

   fn kind_of(&self, scene: &BlockScene<'_>, key: &str) -> Option<FieldKind> {
      let mut fields = self.fields(scene).into_iter();
      fields.find(|(own, _)| *own == key).map(|(_, kind)| kind)
   }

   /// Does something only while the tree can be changed.
   fn guarded(&mut self, scene: &BlockScene<'_>, deed: impl FnOnce(&mut Self) -> BlockDeed) -> BlockDeed {
      if scene.is_usable {
         deed(self)
      } else {
         BlockDeed::Done
      }
   }

   /// What can stand at the cursor of an expression.
   pub fn complete(&self, id: &str, text: &str, cursor: usize) -> Option<Completion> {
      id.strip_prefix(FIELD)
         .map(|_| complete_word(&self.words, text, cursor))
   }

   /// Where the cursor of an expression is.
   pub fn cursor_moved(&mut self, id: &str, cursor: usize) {
      if let Some(key) = id.strip_prefix(FIELD) {
         self.last_field = Some((key.to_string(), Some(cursor)));
      }
   }
}

fn change(label: &str, change: impl FnOnce(&mut Json) -> Outcome<Option<TreePath>> + 'static) -> BlockDeed {
   BlockDeed::Change(label.to_string(), Box::new(change))
}
