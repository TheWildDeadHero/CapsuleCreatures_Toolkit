//! What the page's buttons do to the scripts: declaring, renaming, adding sources and statements.

use super::*;

impl ScriptPage {
   pub(super) fn ask_to_declare(&mut self) {
      let (Some(project), Some(language)) = (self.project(), &self.language) else {
         return;
      };
      let sources = project.sources();

      if sources.is_empty() {
         return;
      }

      let same = |word: &String| (word.clone(), word.clone());
      let wraps = if wrap_is_on(project.setting("vm")) {
         "A u8 or u16 variable with its type's whole range wraps: the manifest's vm vars switch is wrap. Any other \
          saturates at its range's ends."
      } else {
         "A variable saturates at its range's ends."
      };
      let elements = vec![
         Element::choice("kind", "Kind", "flag", [("flag", "flag"), ("var", "var")]),
         Element::line("name", "Name", ""),
         Element::choice("source", "In file", &self.front, sources.iter().map(same)),
         Element::choice(
            "lifetime",
            "Lifetime",
            language.lifetimes().first().cloned().unwrap_or_default(),
            language.lifetimes().iter().map(same),
         ),
         Element::note(
            "lifetimes",
            "Permanent values are kept; daily ones clear at the day rollover; area ones when the player leaves an \
             outdoor area; map ones on every map change; session ones live in RAM only (never saved, cleared at a \
             new game).",
         ),
         Element::choice(
            "type",
            "Type (var)",
            TYPES[0].0,
            TYPES.map(|(word, ..)| (word, word)),
         ),
         Element::check("ranged", "Range (var)", false),
         Element::number("lowest", "From", 0, 0, HIGHEST),
         Element::number("highest", "To", USUAL_HIGHEST, 0, HIGHEST),
         Element::note("wraps", wraps),
      ];
      self.ask = Some(Ask::form(
         DECLARE,
         "Declare a flag or variable",
         "Declare",
         elements,
      ));
   }

   pub(super) fn declare(&mut self, answer: &Answer) {
      let Some(scripts) = &mut self.scripts else {
         return;
      };
      let value = |id: &str| answer.value(id).unwrap_or_default();
      let is_variable = value("kind") == "var";
      let number = |id: &str| value(id).parse::<i64>().unwrap_or(0);
      let declaration = Declaration {
         kind: if is_variable {
            OutlineKind::Variable
         } else {
            OutlineKind::Flag
         },
         name: value("name").trim(),
         lifetime: value("lifetime"),
         type_name: value("type"),
         range: (is_variable && value("ranged") == "true").then(|| (number("lowest"), number("highest"))),
      };
      let source = value("source");
      let declared = scripts.edit("Declare", |project| project.declare(source, &declaration));

      match declared {
         Ok(line) => {
            self.check();
            self.status = Some(format!("{source}: {line}"));
         }
         Err(problem) => self.refuse("Declare", problem.message()),
      }
   }

   pub(super) fn ask_to_rename(&mut self) {
      let chosen = self.outline_row.strip_prefix(ITEM_PREFIX);
      let chosen = chosen
         .and_then(|item| item.split_once(':'))
         .map(|(_, name)| name.to_string());
      self.renamed = chosen.unwrap_or_default();
      let mut elements = vec![Element::line("new", "New name", &self.renamed)];

      if self.renamed.is_empty() {
         elements.insert(0, Element::line("old", "Name to rename", ""));
      } else {
         elements.insert(
            0,
            Element::text("old_name", format!("New name for {}:", self.renamed)),
         );
      }

      self.ask = Some(Ask::form(RENAME, "Rename", "Rename", elements));
   }

   pub(super) fn rename(&mut self, answer: &Answer) {
      let old = match answer.name("old") {
         Some(old) => old.to_string(),
         None => std::mem::take(&mut self.renamed),
      };
      let new = answer.name("new").unwrap_or_default().to_string();

      if old.is_empty() || new.is_empty() || old == new {
         return;
      }

      let found = self
         .checked
         .as_ref()
         .and_then(|checked| checked.result.outline.find(&old));
      let kind = found.map_or(OutlineKind::Script, |(kind, _)| kind);
      let Some(scripts) = &mut self.scripts else {
         return;
      };
      let line = format!("Renamed {old} to {new}");

      match scripts.rename(Rename {
         kind,
         old,
         new: new.clone(),
      }) {
         Ok(count) => {
            self.outline_row = format!("{ITEM_PREFIX}{}:{new}", kind.word());
            self.check();
            self.status = Some(format!("{line} in {count} place(s)"));
         }
         Err(problem) => self.refuse("Rename", problem.message()),
      }
   }

   pub(super) fn add_source(&mut self, path: &str) {
      let Some(scripts) = &mut self.scripts else {
         return;
      };
      let source = relative_to_folder(Path::new(path), scripts.project.folder());

      match scripts.edit("Add source", |project| project.add_source(&source)) {
         Ok(source) => {
            self.front = source;
            self.check();
         }
         Err(problem) => self.refuse("Add source", problem.message()),
      }
   }

   /// Puts a statement at the cursor of the source in front.
   pub(super) fn insert(&mut self, word: &str) {
      let template = STATEMENT_TEMPLATES.iter().find(|(known, _)| *known == word);
      let source = self.front.clone();
      let at = self.cursors.borrow().get(&source).copied().unwrap_or_default();
      let Some((_, statement)) = template else {
         return;
      };
      let Some(scripts) = &mut self.scripts else {
         return;
      };
      let inserted = scripts.edit(&format!("Insert {word}"), |project| {
         let text = project.text(&source);
         let place = text.char_indices().nth(at).map_or(text.len(), |(place, _)| place);
         let text = format!("{}{statement}{}", &text[..place], &text[place..]);
         project.set_text(&source, &text)
      });

      match inserted {
         Ok(()) => {
            let after = at + statement.chars().count();
            self.cursors.borrow_mut().insert(source, after);
            self.check();
         }
         Err(problem) => self.refuse("Insert statement", problem.message()),
      }
   }

   /// Opens a manifest and names it in the game's project manifest, when there is a game.
   pub(super) fn use_manifest(&mut self, file: &Path) {
      self.open(file);

      if self.scripts.is_none() {
         self.refuse("Open scripts", &self.problem.clone());
         return;
      }

      let project: Option<&DocumentRef> = self.game.project();

      if let (Some(project), Some(folder)) = (project, self.game.folder()) {
         let path = relative_to_folder(file, folder);
         let named = project.edit("Name the scripts", |data| {
            data.set("scripts", path);
            Ok(())
         });

         if let Err(problem) = named.and_then(|()| project.save()) {
            self.refuse("Open scripts", problem.message());
         }
      }
   }
}
