//! Compiles effect logic: declares the owners and their handlers, checks the subs, makes the code and links it.

use std::collections::{HashMap, HashSet};

use indexmap::IndexMap;

use super::assembler::{Assembler, prove_stack};
use super::budget::Costs;
use super::catalog::Catalog;
use super::hooks::{
   HookSpec, MOVE_PHASES, PER_FOE_HOOKS, PER_FOE_WORD, UNIT_PHASES, YIELD_HOOKS, YIELD_PHASES, hook,
   hook_index, is_condition_kind, owner_kind_index, owner_list,
};
use super::messages::{Diagnostic, Severity, SourceError};
use super::opcodes::Op;
use super::primitives::{
   EFFECT_CALL_DEPTH, EFFECT_LOCALS, EFFECT_STACK, EVENTS_PER_STEP, HOOK_EVENT_BUDGET, MAX_ID8, MAX_ID16,
   MAX_TAGS,
};
use super::pure::PureHandler;
use super::references::U16_MAX;
use super::tree::{BODIES, owner_key, position, source_file};
use crate::compilers::ruleset::Range;
use crate::json::{Json, Layout, repr_text};

mod declaring;
mod scope;

pub(crate) use scope::{Context, ContextKind, Local, Scope};

/// Most bytes of a program.
const MAX_PROGRAM_BYTES: usize = 0xFFFF;

/// The program suspends its run.
pub const PROGRAM_YIELDS: i64 = 1;

/// The program asks a player or the AI.
pub const PROGRAM_ASKS: i64 = 2;

/// The program draws random numbers.
pub const PROGRAM_DRAWS: i64 = 4;

/// The handler answers a modifier point.
pub const HANDLER_POINT: i64 = 1;

/// The handler runs once per foe.
pub const HANDLER_PER_FOE: i64 = 2;

/// The owner is announced when its logic runs.
pub const OWNER_ANNOUNCES: i64 = 1;

/// Findings whose message names the program itself.
const LABELLED: [&str; 5] = [
   "too-many-locals",
   "stack-depth",
   "hook-budget",
   "step-budget",
   "program-size",
];

/// A handler of an owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handler {
   /// The number of its hook, or of its point.
   pub hook: i64,
   /// [`HANDLER_POINT`] and [`HANDLER_PER_FOE`].
   pub flags: i64,
   /// The number of its program, or of its point function.
   pub program: i64,
}

/// An owner with its handlers.
pub struct Owner<'a> {
   /// Its kind.
   pub kind: &'a str,
   /// Its name.
   pub name: &'a str,
   /// Its number in its kind's list.
   pub id: i64,
   /// Its tags, a bit each.
   pub tags: i64,
   /// [`OWNER_ANNOUNCES`].
   pub flags: i64,
   /// Its handlers.
   pub handlers: Vec<Handler>,
}

/// A handler's or sub's program.
pub struct Program<'a> {
   /// The number of its owner.
   pub owner: usize,
   /// What messages call it.
   pub label: String,
   /// Its tree.
   pub node: &'a Json,
   /// Whether it is a sub.
   pub is_sub: bool,
   /// Its hook or phase; empty for a sub.
   pub hook: &'a str,
   /// Its code.
   pub code: Vec<u8>,
   /// Where its code names locals.
   local_places: Vec<usize>,
   /// The locals it declares itself.
   own_locals: i64,
   /// The first local it may use: those below are its callers'.
   first_local: i64,
   /// The locals it needs with the subs it calls.
   pub locals: i64,
   /// The operand stack it needs with the subs it calls.
   pub max_stack: i64,
   /// [`PROGRAM_YIELDS`], [`PROGRAM_ASKS`] and [`PROGRAM_DRAWS`].
   pub flags: i64,
   /// The most events it can emit.
   pub events: i64,
   /// Whether it may suspend.
   pub yields: bool,
}

/// A handler of a modifier point: a function without effects.
pub struct PointProgram<'a> {
   /// What messages call it.
   pub label: String,
   /// The point.
   pub point: &'a str,
   /// The number of its owner.
   pub owner: usize,
   /// Its tree.
   node: &'a Json,
   /// What it computes.
   pub handler: PureHandler,
}

/// Compiles the owners of a tree.
pub struct Compiler<'a> {
   /// The tree's owners.
   tree: Vec<&'a Json>,
   /// The names they can use.
   pub(crate) catalog: &'a Catalog,
   /// What messages call the source when a handler has none of its own.
   file: String,
   /// What was found.
   pub diagnostics: Vec<Diagnostic>,
   /// The owners.
   pub owners: Vec<Owner<'a>>,
   /// The programs.
   pub programs: Vec<Program<'a>>,
   /// The points' handlers.
   pub points: Vec<PointProgram<'a>>,
   /// The subs, by owner and name.
   pub(super) subs: HashMap<(usize, &'a str), usize>,
   /// The programs every program calls.
   edges: Vec<Vec<usize>>,
   /// Subs that call themselves.
   pub(super) cyclic: HashSet<usize>,
   /// Warnings given already, by their code and node.
   warned: HashSet<(&'static str, *const Json)>,
   /// The code of the present program.
   pub(super) assembler: Assembler,
   /// The flags of the present program.
   pub(super) flags: i64,
   /// Its locals.
   pub(crate) scope: Scope,
   /// The place code is made for.
   pub(crate) context: Context<'a>,
   /// The present statement: where a message without a place of its own points.
   pub(super) present: Option<&'a Json>,
}

/// A name in quotes, as labels have it.
fn quoted(name: &str) -> String {
   let layout = Layout {
      indent: None,
      ascii: true,
   };
   layout.format(&name.into())
}

/// Whether a node is a comment.
pub(super) fn is_comment(node: &Json) -> bool {
   node.text("stmt") == Some("comment")
}

/// The statements of a block and of all blocks inside it.
fn all_statements<'a>(body: &'a [Json], found: &mut Vec<&'a Json>) {
   for statement in body {
      found.push(statement);

      for key in BODIES {
         all_statements(statement.entries(key), found);
      }
   }
}

/// Whether a block holds something that suspends.
fn suspends(body: &[Json]) -> bool {
   body.iter().any(|statement| {
      let is_own = match statement.text("stmt").unwrap_or_default() {
         "yield" | "ask" => true,
         "switch" => matches!(statement.text("mode"), Some("ask" | "pass")),
         "repeat" => {
            let mut inside = Vec::new();
            all_statements(statement.entries("body"), &mut inside);
            inside.iter().any(|inner| inner.text("stmt") == Some("damage"))
         }
         _ => false,
      };
      is_own || BODIES.iter().any(|key| suspends(statement.entries(key)))
   })
}

/// How far the check of a sub's calls is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Visit {
   /// Not begun.
   New,
   /// Under way: a call back to it is a recursion.
   Open,
   /// Done, with how deep its calls nest.
   Done(i64),
}

impl<'a> Compiler<'a> {
   /// Gets ready to compile a tree.
   pub fn new(owners: &'a [Json], catalog: &'a Catalog, file: &str) -> Self {
      Self {
         tree: owners.iter().filter(|owner| owner.has("owner")).collect(),
         catalog,
         file: file.to_string(),
         diagnostics: Vec::new(),
         owners: Vec::new(),
         programs: Vec::new(),
         points: Vec::new(),
         subs: HashMap::new(),
         edges: Vec::new(),
         cyclic: HashSet::new(),
         warned: HashSet::new(),
         assembler: Assembler::default(),
         flags: 0,
         scope: Scope::default(),
         context: Context::default(),
         present: None,
      }
   }

   /// Notes a finding.
   fn report(&mut self, severity: Severity, code: &'static str, node: Option<&Json>, message: &str) {
      let mut place = node.map_or((0, 0), position);

      if place.0 == 0 {
         place = self.present.map_or(place, position);
      }

      let label = &self.context.label;
      let message = if label.is_empty() || LABELLED.contains(&code) {
         message.to_string()
      } else {
         format!("{label}: {message}")
      };
      let files = [node.map_or("", source_file), self.context.file, &self.file];
      let file = files.into_iter().find(|file| !file.is_empty());
      self.diagnostics.push(Diagnostic {
         code,
         severity,
         message,
         file: file.unwrap_or_default().to_string(),
         line: place.0,
         column: place.1,
      });
   }

   /// Notes an error.
   pub(super) fn error<'n>(
      &mut self,
      code: &'static str,
      node: impl Into<Option<&'n Json>>,
      message: impl AsRef<str>,
   ) {
      self.report(Severity::Error, code, node.into(), message.as_ref());
   }

   /// Notes a warning, once for a node.
   pub(super) fn warn(&mut self, code: &'static str, node: &Json, message: impl AsRef<str>) {
      if self.warned.insert((code, std::ptr::from_ref(node))) {
         self.report(Severity::Warning, code, Some(node), message.as_ref());
      }
   }

   /// The errors among the findings.
   pub fn errors(&self) -> impl Iterator<Item = &Diagnostic> {
      self
         .diagnostics
         .iter()
         .filter(|diagnostic| diagnostic.severity == Severity::Error)
   }

   /// The errors in one text.
   pub fn error_text(&self) -> Option<String> {
      let errors: Vec<String> = self.errors().map(Diagnostic::to_string).collect();
      (!errors.is_empty()).then(|| errors.join("; "))
   }

   /// The number of a name that must be in a list; 0 after an error.
   pub(super) fn lookup(&mut self, list: &str, name: &str, node: &Json, what: &str, limit: i64) -> i64 {
      let shown = repr_text(name);

      if !self.catalog.has_list(list) {
         let message = format!("the structure declares no {list} (needed for {shown})");
         self.error("no-list", node, message);
         return 0;
      }

      match self.catalog.lookup(list, name) {
         None => self.error("unknown-id", node, format!("unknown {what} {shown}")),
         Some(id) if id > limit => {
            let message = format!("{what} {shown} has id {id}, above {limit}");
            self.error("id-range", node, message);
         }
         Some(id) => return id,
      }

      0
   }

   /// The number of a text: the condition's own one first.
   pub(super) fn text_id(&mut self, name: &str, node: &Json) -> i64 {
      let owner = (
         self.context.owner_kind.to_string(),
         self.context.owner_name.to_string(),
      );
      let own = self
         .catalog
         .owner_texts
         .get(&owner)
         .and_then(|texts| texts.get(name));

      match own {
         Some(id) => *id,
         None => self.lookup("texts", name, node, "text", MAX_ID16),
      }
   }

   /// Compiles everything. The findings are in `diagnostics`; the code is only linked when there is no error.
   pub fn run(mut self) -> Result<Self, SourceError> {
      let mut seen = HashSet::new();

      for owner in self.tree.clone() {
         self.declare_owner(owner, &mut seen);
      }

      self.check_calls();

      for index in 0..self.programs.len() {
         self.generate(index);
      }

      for index in 0..self.points.len() {
         self.generate_point(index);
      }

      self.context = Context::default();

      if self.errors().next().is_none() {
         self.link()?;
      }

      Ok(self)
   }

   /// Checks what programs call: unknown subs, recursion and too deep nesting. Finds the subs that suspend.
   fn check_calls(&mut self) {
      for index in 0..self.programs.len() {
         let program = &self.programs[index];
         let owner = program.owner;
         let mut statements = Vec::new();
         all_statements(program.node.entries("body"), &mut statements);
         self.context = Context {
            label: program.label.clone(),
            ..Context::default()
         };
         let mut called = Vec::new();

         for statement in statements {
            if statement.text("stmt") != Some("call") {
               continue;
            }

            let name = statement.text("sub").unwrap_or_default();

            match self.subs.get(&(owner, name)) {
               Some(target) => called.push(*target),
               None => {
                  let message = format!("unknown sub {}", repr_text(name));
                  self.error("unknown-sub", statement, message);
               }
            }
         }

         self.edges.push(called);
      }

      let mut visits = vec![Visit::New; self.programs.len()];

      for index in 0..self.programs.len() {
         let depth = self.visit(index, &mut Vec::new(), &mut visits);

         if !self.programs[index].is_sub && depth > EFFECT_CALL_DEPTH {
            self.context = Context {
               label: self.programs[index].label.clone(),
               ..Context::default()
            };
            let message = format!("sub calls nest {depth} deep (at most {EFFECT_CALL_DEPTH})");
            let node = self.programs[index].node;
            self.error("call-depth", node, message);
         }
      }

      let mut known = HashMap::new();

      for index in 0..self.programs.len() {
         if self.programs[index].is_sub {
            self.programs[index].yields = self.program_suspends(index, &mut known);
         }
      }
   }

   /// How deep the calls of a program nest.
   fn visit(&mut self, index: usize, path: &mut Vec<usize>, visits: &mut [Visit]) -> i64 {
      match visits[index] {
         Visit::Done(depth) => return depth,
         Visit::New => {}
         Visit::Open => {
            let first = path.iter().position(|&step| step == index).unwrap_or_default();
            let cycle: Vec<usize> = path[first..].iter().copied().chain([index]).collect();
            let names: Vec<&str> = cycle
               .iter()
               .map(|&step| {
                  let program = &self.programs[step];
                  program.node.text("sub").unwrap_or(program.hook)
               })
               .collect();
            let message = format!("recursion: {} (subs may not call themselves)", names.join(" -> "));
            self.context = Context {
               label: self.programs[index].label.clone(),
               ..Context::default()
            };
            let node = self.programs[index].node;
            self.error("recursion", node, message);
            self.cyclic.extend(cycle);
            return 0;
         }
      }

      visits[index] = Visit::Open;
      path.push(index);
      let mut depth = 0;

      for target in self.edges[index].clone() {
         depth = depth.max(1 + self.visit(target, path, visits));
      }

      path.pop();
      visits[index] = Visit::Done(depth);
      depth
   }

   /// Whether a program or one it calls suspends.
   fn program_suspends(&self, index: usize, known: &mut HashMap<usize, bool>) -> bool {
      if let Some(answer) = known.get(&index) {
         return *answer;
      }

      known.insert(index, false);
      let answer = suspends(self.programs[index].node.entries("body"))
         || self.edges[index]
            .iter()
            .any(|&target| self.program_suspends(target, known));
      known.insert(index, answer);
      answer
   }

   /// Makes a program's code.
   fn generate(&mut self, index: usize) {
      let program = &self.programs[index];
      let owner = &self.owners[program.owner];
      let node = program.node;
      let spec = hook(program.hook);
      self.context = Context {
         label: program.label.clone(),
         owner: program.owner,
         owner_kind: owner.kind,
         owner_name: owner.name,
         hook: program.hook,
         spec,
         may_yield: program.yields,
         kind: if program.is_sub {
            ContextKind::Sub
         } else {
            ContextKind::Handler
         },
         repeats: 0,
         is_pure: spec.is_some_and(|spec| spec.pure),
         file: source_file(node),
      };
      self.scope = Scope::default();
      self.assembler = Assembler::default();
      self.flags = 0;
      let end = self.assembler.label();

      if let Some(condition) = node.get("when") {
         self.present = Some(node);
         self.jump_if_false(condition, end);
      }

      self.body(node.entries("body"));
      self.assembler.place(end);
      let ending = self.program_end();
      self.assembler.emit(ending, &[]);
      let code = self.assembler.finish();
      let size = code.len();
      let program = &mut self.programs[index];
      program.own_locals = self.scope.highest;
      program.flags = self.flags;
      program.local_places = std::mem::take(&mut self.assembler.local_places);
      program.code = code;

      if size > MAX_PROGRAM_BYTES {
         let message = format!(
            "{}: {size} bytes of code (at most {MAX_PROGRAM_BYTES})",
            program.label
         );
         self.error("program-size", node, message);
      }

      self.present = None;
   }

   /// The instruction the present program ends with.
   pub(super) fn program_end(&self) -> Op {
      match self.context.kind {
         ContextKind::Sub => Op::Ret,
         _ => Op::End,
      }
   }

   /// Makes a point's function.
   fn generate_point(&mut self, index: usize) {
      let program = &self.points[index];
      let node = program.node;
      self.context = Context {
         label: program.label.clone(),
         owner: program.owner,
         owner_kind: self.owners[program.owner].kind,
         hook: program.point,
         kind: ContextKind::Point,
         ..Context::default()
      };
      self.scope = Scope::default();
      self.present = Some(node);
      self.points[index].handler = self.pure_handler(node);
      self.present = None;
   }

   /// Gives programs their final locals, and proves that their stack, locals and events stay within the engine's
   /// limits.
   fn link(&mut self) -> Result<(), SourceError> {
      let count = self.programs.len();
      let mut callers = vec![Vec::new(); count];

      for (index, targets) in self.edges.iter().enumerate() {
         for &target in targets {
            callers[target].push(index);
         }
      }

      let mut order = Vec::new();
      let mut seen = vec![false; count];

      for index in 0..count {
         place_after(index, &callers, &mut seen, &mut order);
      }

      for &index in &order {
         let ends = callers[index].iter().map(|&caller| {
            let caller = &self.programs[caller];
            caller.first_local + caller.own_locals
         });
         let first = ends.max().unwrap_or_default();
         let program = &mut self.programs[index];
         program.first_local = first;

         for &at in &program.local_places {
            program.code[at] = program.code[at].wrapping_add(first as u8);
         }
      }

      for &index in order.iter().rev() {
         self.measure(index)?;
      }

      let mut costs = Costs::default();

      for index in 0..count {
         if !self.programs[index].is_sub {
            self.programs[index].events = costs.program(self, index, 1).worst();
            self.check_budget(index);
         }
      }

      for index in 0..count {
         if self.programs[index].is_sub {
            self.programs[index].events = costs.program(self, index, 1).worst();
         }
      }

      Ok(())
   }

   /// Works out a program's stack, locals and flags from those of the subs it calls.
   fn measure(&mut self, index: usize) -> Result<(), SourceError> {
      let callees: IndexMap<usize, (i64, i64, i64)> = self.edges[index]
         .iter()
         .map(|&target| {
            let callee = &self.programs[target];
            (target, (callee.locals, callee.max_stack, callee.flags))
         })
         .collect();
      let stacks = callees
         .iter()
         .map(|(&target, &(_, stack, _))| (target as i64, stack))
         .collect();
      let program = &mut self.programs[index];
      let own = program.first_local + program.own_locals;
      program.locals = callees.values().map(|callee| callee.0).fold(own, i64::max);
      program.max_stack = prove_stack(&program.code, &stacks)?;
      program.flags = callees
         .values()
         .fold(program.flags, |flags, callee| flags | callee.2);
      let (node, label) = (program.node, program.label.clone());
      let (locals, stack) = (program.locals, program.max_stack);

      if locals > EFFECT_LOCALS {
         let message = format!("{label}: needs {locals} locals (at most {EFFECT_LOCALS})");
         self.error("too-many-locals", node, message);
      }

      if stack > EFFECT_STACK {
         let message = format!("{label}: needs {stack} operand stack slots (at most {EFFECT_STACK})");
         self.error("stack-depth", node, message);
      }

      Ok(())
   }

   /// Checks that a handler cannot emit more events than its step or hook allows.
   fn check_budget(&mut self, index: usize) {
      let program = &self.programs[index];
      let (node, label, events) = (program.node, program.label.clone(), program.events);
      let is_unit = self.owners[program.owner].kind == "move" && UNIT_PHASES.contains(&program.hook);

      if program.yields || is_unit {
         if events > EVENTS_PER_STEP {
            let message = format!(
               "{label}: a segment between yields can emit {events} events (at most {EVENTS_PER_STEP} per step)"
            );
            self.error("step-budget", node, message);
         }
      } else if events > HOOK_EVENT_BUDGET {
         let message =
            format!("{label}: worst case {events} events (a hook program allows {HOOK_EVENT_BUDGET})");
         self.error("hook-budget", node, message);
      }
   }
}

/// Puts a program after all that call it.
fn place_after(index: usize, callers: &[Vec<usize>], seen: &mut [bool], order: &mut Vec<usize>) {
   if std::mem::replace(&mut seen[index], true) {
      return;
   }

   for &caller in &callers[index] {
      place_after(caller, callers, seen, order);
   }

   order.push(index);
}
