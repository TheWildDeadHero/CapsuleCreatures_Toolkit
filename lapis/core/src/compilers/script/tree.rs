//! What a parsed script source is made of.

use super::diagnostics::Place;
use super::language::Word;

/// A value a statement takes.
#[derive(Clone, Debug, PartialEq)]
pub struct Operand {
   /// Where it stands.
   pub place: Place,
   /// What it is.
   pub value: Value,
   /// The word that named an object (`self`, `player`, `camera` ...), when one did.
   pub object: Option<String>,
}

/// What an [`Operand`] is.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
   /// A number.
   Number(i64),
   /// A constant of the scripts, or a name the bestiary or the world gives.
   Constant(String),
   /// `var(NAME)`.
   Variable(String),
   /// An asset, as "namespace:NAME".
   Asset(String),
   /// `map(NAME)`.
   Map(String),
   /// `world(NAME)`, `region(NAME)` or `subregion(NAME)`: the level and the name.
   Level(String, String),
   /// `script(NAME)`.
   Script(String),
   /// A question to the game, with the object it is about.
   Query(String, Option<Box<Operand>>),
   /// A name of the bestiary in quotes.
   Bestiary(String),
   /// An item's name in quotes.
   Item(String),
   /// A storage slot.
   BoxSlot(Box<Operand>),
}

/// A text a statement shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
   /// Where it stands.
   pub place: Place,
   /// What it is.
   pub source: TextSource,
}

/// Where a [`Text`] comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum TextSource {
   /// Written in the script.
   Inline(String),
   /// A text asset, as "text:KEY".
   Asset(String),
   /// One of the game's text buffers.
   Buffer(i64),
}

/// Something that holds or not.
#[derive(Clone, Debug, PartialEq)]
pub struct Condition {
   /// Where it stands.
   pub place: Place,
   /// What it asks.
   pub test: Test,
}

/// What a [`Condition`] asks.
#[derive(Clone, Debug, PartialEq)]
pub enum Test {
   /// Both hold.
   And(Box<Condition>, Box<Condition>),
   /// One of them holds.
   Or(Box<Condition>, Box<Condition>),
   /// It does not hold.
   Not(Box<Condition>),
   /// A flag is set.
   Flag(String),
   /// A self switch is set.
   SelfSwitch(u8),
   /// Two values compare as the operator says.
   Compare(String, Box<Operand>, Box<Operand>),
}

/// The head of a compile-time `when`.
#[derive(Clone, Debug, PartialEq)]
pub struct Variant {
   /// Where it stands.
   pub place: Place,
   /// Whether `not` turns it around.
   pub is_negated: bool,
   /// The games it is for.
   pub games: Vec<String>,
   /// The glitch it is about, instead of games.
   pub glitch: Option<String>,
}

/// A declaration at the top level of a source.
#[derive(Clone, Debug, PartialEq)]
pub struct Declaration {
   /// Where it stands.
   pub place: Place,
   /// The name it gives (empty for a `when`).
   pub name: String,
   /// What it declares.
   pub kind: DeclarationKind,
}

/// What a [`Declaration`] declares.
#[derive(Clone, Debug, PartialEq)]
pub enum DeclarationKind {
   /// A flag, with its lifetime.
   Flag(String),
   /// A variable.
   Variable(VariableDeclaration),
   /// A constant.
   Constant(i64),
   /// A function of the game.
   Native(NativeDeclaration),
   /// A script.
   Script(Vec<Statement>),
   /// The scripts of a map.
   MapScripts(Vec<Trigger>),
   /// A named move route: the words of its steps.
   Movement(Vec<Vec<String>>),
   /// A list of goods.
   Mart(Vec<Operand>),
   /// A route step of the game.
   Step,
   /// Declarations for some builds only, and the ones for the others.
   When(Variant, Vec<Declaration>, Vec<Declaration>),
}

/// The type of a variable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VariableDeclaration {
   /// "u8", "u16" or "u32".
   pub type_name: String,
   /// Its lifetime.
   pub lifetime: String,
   /// Its bytes.
   pub width: i64,
   /// The range the source gives.
   pub range: Option<(i64, i64)>,
   /// Its lowest value.
   pub lowest: i64,
   /// Its highest value.
   pub highest: i64,
}

/// What a function of the game takes and does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeDeclaration {
   /// The names of what it takes.
   pub parameters: Vec<String>,
   /// Whether it gives a value.
   pub returns: bool,
   /// Whether scripts wait for it.
   pub waits: bool,
}

/// An entry of a map's scripts.
#[derive(Clone, Debug, PartialEq)]
pub struct Trigger {
   /// Where it stands.
   pub place: Place,
   /// When it runs.
   pub kind: Word,
   /// What must hold.
   pub condition: Option<Condition>,
   /// The script it runs.
   pub script: String,
}

/// A statement of a script.
#[derive(Clone, Debug, PartialEq)]
pub struct Statement {
   /// Where it stands.
   pub place: Place,
   /// What it does.
   pub action: Action,
}

/// One `case` of a `switch`.
#[derive(Clone, Debug, PartialEq)]
pub struct Case {
   /// Where it stands.
   pub place: Place,
   /// The values it is for.
   pub values: Vec<Operand>,
   /// What it does.
   pub body: Vec<Statement>,
}

/// The move route a statement gives an object.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
   /// Who moves.
   pub object: Operand,
   /// The words of its steps.
   pub steps: Vec<Vec<String>>,
   /// The named movement it takes instead.
   pub movement: Option<String>,
   /// Whether it starts over at the end.
   pub repeats: bool,
   /// Whether blocked steps are left out.
   pub skips: bool,
   /// Whether the script goes on at once.
   pub goes_on: bool,
}

/// A way to another place.
#[derive(Clone, Debug, PartialEq)]
pub struct Warp {
   /// The map.
   pub map: String,
   /// The column.
   pub x: Operand,
   /// The row.
   pub y: Operand,
   /// The way the player faces there.
   pub facing: Option<u8>,
   /// How the screen changes.
   pub transition: String,
   /// Whether the script goes on at once.
   pub goes_on: bool,
}

/// An encounter with a party: `encounter set`.
#[derive(Clone, Debug, PartialEq)]
pub struct EncounterSetup {
   /// The side's constant.
   pub side: i64,
   /// The party.
   pub party: Operand,
   /// Who has it.
   pub object: Operand,
   /// The flag of a won battle.
   pub beaten: Option<String>,
   /// The texts, by their words.
   pub texts: Vec<(String, Text)>,
   /// The script after the battle.
   pub after: Option<String>,
   /// The script that goes on at once.
   pub then: Option<String>,
   /// The bits of its modifiers.
   pub bits: i64,
   /// The game's own number.
   pub mode: i64,
}

/// The place of a `menu` and how it behaves.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
   /// The list asset.
   pub list: String,
   /// The text box style.
   pub style: Option<String>,
   /// The variable of the answer.
   pub result: String,
   /// Its corner.
   pub at: Option<(i64, i64)>,
   /// The first option.
   pub cursor: i64,
   /// Its columns.
   pub columns: i64,
   /// The rows it shows.
   pub rows: i64,
   /// Frames before it takes input.
   pub delay: i64,
   /// The answer of Back.
   pub cancel: Option<i64>,
   /// The bits of its words.
   pub flags: i64,
   /// Whether Back answers.
   pub has_back: bool,
   /// The mask of the entries it shows.
   pub shown: Option<Operand>,
}

/// Where a `name` statement takes the name from.
#[derive(Clone, Debug, PartialEq)]
pub enum NameSource {
   /// A text.
   Text(Text),
   /// An entry of a list asset.
   List(String, Operand),
   /// A number.
   Number(Operand),
   /// Something of a kind: the kind, which one, how many.
   Kind(String, Operand, Option<Operand>),
}

/// A record role, by name or by number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoleName {
   /// Its name, or a constant's.
   Named(String),
   /// Its number.
   Numbered(i64),
}

/// What a [`Statement`] does.
#[derive(Clone, Debug, PartialEq)]
#[allow(
   missing_docs,
   reason = "each is the statement of the same name; the fields are its operands"
)]
pub enum Action {
   Label(String),
   Goto(String),
   Call {
      script: String,
      is_loose: bool,
   },
   CallTable {
      selector: Operand,
      scripts: Vec<String>,
   },
   Return,
   End,
   If {
      condition: Condition,
      then: Vec<Statement>,
      other: Option<Vec<Statement>>,
   },
   While {
      condition: Condition,
      body: Vec<Statement>,
   },
   Switch {
      value: Operand,
      cases: Vec<Case>,
      default: Option<Vec<Statement>>,
   },
   When {
      variant: Variant,
      body: Vec<Statement>,
      other: Vec<Statement>,
   },
   SetFlag {
      name: String,
      on: bool,
   },
   SetSelf {
      letter: u8,
      on: bool,
   },
   Assign {
      name: String,
      operator: String,
      value: Operand,
   },
   Random {
      name: String,
      bound: Operand,
   },
   Message {
      text: Text,
      is_box: bool,
      kind: Option<String>,
      flags: i64,
      result: Option<String>,
   },
   WaitButton,
   CloseMessage,
   YesNo(String),
   Choice {
      options: Vec<Text>,
      cancel: Option<i64>,
      result: String,
   },
   Delay(Operand),
   Native {
      name: String,
      arguments: Vec<Operand>,
      result: Option<String>,
   },
   Move {
      object: Operand,
      direction: u8,
      steps: Operand,
      is_checked: bool,
      result: Option<String>,
   },
   Face {
      object: Operand,
      direction: String,
   },
   Show {
      object: Operand,
      on: bool,
   },
   Route(Box<Route>),
   WaitMoves(Option<Operand>),
   InputNumber {
      digits: i64,
      name: String,
   },
   WaitKey(String),
   MessagePosition(u8),
   Warp(Box<Warp>),
   WarpTo {
      slot: u8,
      transition: String,
   },
   Place {
      object: Operand,
      x: Operand,
      y: Operand,
      facing: Option<u8>,
   },
   Scroll {
      direction: Option<u8>,
      cells: Operand,
      speed: i64,
   },
   Tint {
      color: [i64; 3],
      strength: i64,
      frames: i64,
   },
   Flash {
      color: [i64; 3],
      frames: i64,
   },
   Shake {
      power: i64,
      frames: i64,
   },
   TimerStart(Operand),
   TimerStop,
   Encounters(bool),
   EncountersRoll {
      method: Operand,
      result: String,
   },
   Vehicle {
      name: Option<String>,
      index: i64,
   },
   Item {
      kind: String,
      item: Operand,
      count: Operand,
      result: Option<String>,
   },
   BoxMove {
      kind: String,
      at: Operand,
      result: Option<String>,
   },
   /// `count_boxed`, `open_boxes`, `open_bag` or `time_of_day`.
   Ask {
      kind: String,
      result: String,
   },
   FieldEffect {
      kind: Word,
      name: String,
      amount: Option<Operand>,
      result: Option<String>,
   },
   Transform {
      member: Operand,
      result: String,
   },
   Shop {
      shop: String,
      money: String,
   },
   RoleGet {
      slot: Operand,
      role: RoleName,
      element: Operand,
      /// The first bit to read and how many, when not the whole element.
      bits: Option<(i64, i64)>,
      result: String,
   },
   RoleSet {
      slot: Operand,
      role: RoleName,
      element: Operand,
      value: Operand,
   },
   Darkness {
      level: Operand,
      fades: bool,
   },
   /// `map`, `animation`, `camera`, `picture` or `screen`: a kind and the operands after it.
   Scene {
      word: &'static str,
      kind: Option<Word>,
      operands: Vec<Operand>,
   },
   Clock {
      kind: Word,
      hours: Option<Operand>,
      result: Option<String>,
   },
   Save(String),
   Dex {
      kind: Word,
      is_regional: bool,
      species: Option<Operand>,
      result: Option<String>,
      operands: Vec<Operand>,
   },
   Boxes {
      kind: Word,
      /// The move looked for.
      sought: Option<Operand>,
      result: String,
   },
   Plot {
      kind: Word,
      plot: Operand,
      crop: Option<Operand>,
      result: Option<String>,
   },
   Flight {
      kind: Word,
      point: Option<String>,
      transition: String,
      result: Option<String>,
   },
   Escape {
      transition: String,
      result: Option<String>,
   },
   FieldAction {
      kind: Word,
      name: String,
      result: String,
   },
   Party {
      kind: Word,
      only_hatched: bool,
      result: Option<String>,
      species: Option<String>,
      operands: Vec<Operand>,
   },
   Member {
      slot: Operand,
      field: Word,
      data: Option<Operand>,
      result: String,
   },
   BattleSetup {
      kind: Word,
      operands: Vec<Operand>,
      flags: i64,
      result: Option<String>,
   },
   Battle {
      kind: Word,
      operands: Vec<Operand>,
      result: Option<String>,
   },
   Nursery {
      kind: Word,
      operand: Option<Operand>,
      nursery: Option<String>,
      money: Option<String>,
      result: String,
   },
   Contact {
      kind: Word,
      name: String,
      operands: Vec<Operand>,
      role: Option<RoleName>,
      money: Option<String>,
      result: String,
   },
   Combine {
      kind: Word,
      name: String,
      members: Vec<Operand>,
      chosen: Option<Operand>,
      result: String,
   },
   EncounterSet(Box<EncounterSetup>),
   EncounterSelect(Operand),
   EncounterGet {
      field: u8,
      result: String,
   },
   EncounterText {
      which: i64,
      flags: i64,
   },
   EncounterNext(Option<String>),
   /// The encounter statements without operands.
   Encounter(Word),
   Lock(bool),
   Release(bool),
   WaitMessage,
   WaitState,
   Remove(Operand),
   Visible {
      object: Operand,
      on: bool,
   },
   SetTemplate {
      object: Operand,
      kind: u8,
      operands: Vec<Operand>,
   },
   Door {
      kind: Word,
      operands: Vec<Operand>,
   },
   Weather {
      kind: Word,
      value: Option<Operand>,
   },
   Fade {
      kind: Word,
      speed: i64,
      swaps: bool,
   },
   /// `set_metatile`, `set_metatiles`, `flicker_metatile` or `respawn`: an opcode and its operands.
   Plain {
      opcode: &'static str,
      operands: Vec<Operand>,
   },
   PropPlace {
      id: i64,
      sprite: String,
      x: Operand,
      y: Operand,
      level: i64,
      facing: u8,
   },
   PropFace {
      id: i64,
      facing: u8,
   },
   PropRemove(i64),
   Order {
      object: Operand,
      order: Option<i64>,
   },
   Counter {
      kind: Word,
      name: String,
      at: Option<(i64, i64)>,
   },
   Stat {
      name: String,
      amount: Option<Operand>,
   },
   /// `stat get`: a statistic's value.
   StatGet {
      name: String,
      result: String,
   },
   Name {
      slot: String,
      source: Box<NameSource>,
   },
   Menu(Box<Menu>),
   Override {
      kind: Word,
      set: String,
   },
   SetWarp {
      slot: u8,
      map: String,
      x: Operand,
      y: Operand,
   },
   Sound {
      kind: Word,
      operands: Vec<Operand>,
   },
   WaitSound(Word),
   Mart {
      name: String,
      kind: i64,
   },
}

impl Operand {
   /// A number at a place.
   pub fn number(place: &Place, value: i64) -> Self {
      Self::new(place, Value::Number(value))
   }

   /// A value at a place.
   pub fn new(place: &Place, value: Value) -> Self {
      Self {
         place: place.clone(),
         value,
         object: None,
      }
   }

   /// Whether an object word named it.
   pub fn is_object(&self, word: &str) -> bool {
      self.object.as_deref() == Some(word)
   }
}
