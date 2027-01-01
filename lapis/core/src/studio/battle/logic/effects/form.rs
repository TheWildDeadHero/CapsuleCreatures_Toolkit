//! What the Effects panel shows.

use super::*;

impl EffectsPanel {
   pub(super) fn owners_side(&self) -> Element {
      let has_logic = self.has_logic();
      let can_add = self.owner.is_some() && !has_logic && !self.is_broken;
      let chosen = self.reference().unwrap_or_default();
      let mut elements = self.owners.form(&chosen);
      elements.extend([
         Element::button(
            ADD_LOGIC,
            "Add logic",
            "Give the selected entry an empty logic block",
         )
         .when(can_add),
         Element::button(REMOVE_LOGIC, "Remove logic", "Remove the selected owner's logic")
            .when(self.is_usable),
         Element::button(
            GIVE_LOGIC,
            "Give to...",
            "Give this logic to another entry of the same kind",
         )
         .when(self.is_usable),
      ]);
      column("owners_side", elements).wide(OWNERS_WIDTH)
   }

   fn budget_box(&self) -> Element {
      let Some(budget) = &self.budget else {
         let has_handler = self.is_usable && self.handler.is_some();
         let text = if has_handler && !self.has_budgets {
            "Fix the logic's errors to see its budget."
         } else {
            ""
         };
         let empty = |id: &str, text: &str| Element::new(Kind::Progress, id, text).when(false);
         let bars = vec![
            empty("budget_bars.0", "stack: -"),
            empty("budget_bars.1", "events: -"),
         ];
         return titled(
            "budget",
            "Budget of the handler",
            vec![row("budget_bars", bars), Element::text("budget_text", text)],
         );
      };
      let bar = |label: &str, used: i64, most: i64| BudgetRow {
         label: label.to_string(),
         used,
         most,
         note: String::new(),
      };
      let bars = [
         bar("stack", budget.stack, budget.stack_limit),
         bar("events", budget.events, budget.events_limit),
      ];
      let hook = self
         .handler_node()
         .and_then(|own| own.text("on").or(own.text("phase")));
      let hooks = hook_catalog(None).unwrap_or_default();
      let engine = hooks.iter().find(|own| Some(own.name) == hook);
      let engine = engine.map_or("", |own| own.draws);
      let mut draws = if budget.draws {
         "may draw random numbers"
      } else {
         "draws nothing itself"
      }
      .to_string();

      if !engine.is_empty() {
         draws.push_str(&format!("; the engine: {engine}"));
      }

      let events = if budget.yields {
         "events per step (it may yield)"
      } else {
         "events per run (no yield)"
      };
      let asks = if budget.asks { ", asks" } else { "" };
      let text = format!(
         "{draws}\n{events}{asks}\nlocals {} / {}",
         budget.locals, budget.locals_limit
      );
      titled(
         "budget",
         "Budget of the handler",
         vec![
            budget_bars_saying("budget_bars", &bars, |own| {
               format!("{} {} / {}", own.label, own.used, own.most)
            }),
            Element::text("budget_text", text),
         ],
      )
   }

   pub(super) fn handlers_side(&self) -> Element {
      let handlers = self.handlers().iter().enumerate();
      let rows = handlers
         .filter(|(_, own)| !is_comment(own))
         .map(|(at, own)| Row::new(at.to_string(), [handler_line(own)]));
      let chosen = self.handler.map(|at| at.to_string()).unwrap_or_default();
      let button =
         |id: &str, label: &str, tip: &str, is_on: bool| Element::button(id, label, tip).when(is_on);
      let has_handler = self.is_usable && self.handler.is_some();
      let mut picking = self.picker.form();
      let per_foe = Element::check(PER_FOE, "per_foe (for each foe)", self.per_foe);
      picking.push(
         per_foe
            .with_tip(
               "switch_in: also runs once per foe on the field; try_switch: runs when a foe of the holder switches \
                out or runs (a foe's trap), not for the holder's own",
            )
            .when(self.is_usable && self.picker.takes_per_foe()),
      );
      picking.push(row(
         "picking.buttons",
         vec![
            button(
               ADD_HANDLER,
               "Add handler",
               "Add a handler on the hook, phase or point picked above",
               self.is_usable,
            ),
            button(
               SET_HOOK,
               "Set hook",
               "Move the selected handler to the hook, phase or point picked above",
               has_handler,
            ),
         ],
      ));
      column(
         "handlers_side",
         vec![
            Element::heading("handlers_title", "Handlers"),
            Element::rows(HANDLERS, chosen, rows.collect()).growing(),
            row(
               "handlers.buttons",
               vec![
                  button(HANDLER_UP, "Up", "Run it earlier", has_handler),
                  button(HANDLER_DOWN, "Down", "Run it later", has_handler),
                  button(
                     REMOVE_HANDLER,
                     "Remove",
                     "Remove the selected handler",
                     has_handler,
                  ),
               ],
            ),
            titled("picking", "Hook / point", picking),
            self.budget_box(),
         ],
      )
      .wide(HANDLERS_WIDTH)
   }

   fn text_page(&self) -> Element {
      let source = Element {
         marks: self.text.marks.clone(),
         reveal: self.text.reveal,
         ..Element::new(Kind::Code, SOURCE, self.text.file.clone().unwrap_or_default())
      };
      let rows = self.diagnostics.iter().enumerate().map(|(at, found)| {
         let tone = match found.severity {
            Severity::Error => Tone::Problem,
            Severity::Warning => Tone::Warning,
         };
         Row::new(at.to_string(), [diagnostic_line(found)]).toned(tone)
      });
      column(
         TEXT_TAB,
         vec![
            source
               .with_value(&self.text.text)
               .when(self.text.file.is_some())
               .growing(),
            Element::rows(DIAGNOSTICS, "", rows.collect()),
         ],
      )
   }

   fn verdict(&self) -> Element {
      let errors = self
         .diagnostics
         .iter()
         .filter(|own| own.severity == Severity::Error)
         .count();
      let warnings = self.diagnostics.len() - errors;

      match self.diagnostics.len() {
         0 => Element::text("errors", "The logic checks."),
         _ => Element::problem(
            "errors",
            format!("{errors} error(s), {warnings} warning(s) in the logic"),
         ),
      }
   }

   pub(super) fn editor_side(&self) -> Element {
      let mut elements = Vec::new();

      if let Some(problem) = &self.problem {
         let text = format!(
            "Does not parse: {problem}. The blocks show the last version that parsed (read only until the text \
             parses again)."
         );
         let go = Element::button(GO_TO, "Go to", "Show the error in the text");
         elements.push(row("banner", vec![Element::problem("banner_text", text), go]));
      }

      let scene = BlockScene {
         tree: self.tree.as_ref(),
         is_usable: self.is_usable,
         words: &self.words,
      };
      let titled = |id: &str, title: &str, page: Element| Element {
         id: id.to_string(),
         label: title.to_string(),
         ..page
      };
      let pages = vec![
         titled(BLOCKS_TAB, "Block view", self.blocks.form(&scene)),
         titled(TEXT_TAB, "Text view", self.text_page()),
      ];
      elements.push(
         Element::group(Kind::Tabs, VIEW, pages)
            .with_value(self.view)
            .growing(),
      );
      elements.push(self.verdict());
      column("editor_side", elements).growing()
   }
}
