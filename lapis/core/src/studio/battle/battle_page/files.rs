//! The battle's files: opening, parting, settling, saving and moving them to today's form.

use super::*;

impl BattlePage {
   pub(super) fn open_file(&mut self, path: &Path) {
      match BattleProject::open(path, Some(self.game.workspace())) {
         Ok(project) => self.attach(project),
         Err(problem) => {
            let problem = problem.message().to_string();

            match split_needed(path) {
               Some((keys, target)) => self.offer_split(path, &keys, &target),
               None => self.refuse_open(&format!("{}: {problem}", path.display())),
            }
         }
      }
   }

   fn refuse_open(&mut self, problem: &str) {
      if self.open.is_none() {
         self.problem = Some(problem.to_string());
      }

      self.warn(OPEN_TITLE, problem);
   }

   /// Shows battle data. What only the old one held is closed; its changes were saved or given up before.
   fn attach(&mut self, project: Rc<BattleProject>) {
      let front = self.open.as_ref().and_then(|open| open.panel());
      let front = front.map(|panel| panel.id().to_string());
      let session = BattleSession::new(&self.game, project);
      let groups = (self.make_groups)(&session);
      let first = groups.iter().position(|group| !group.panels.is_empty());
      // The page's revision must not fall with the old panels gone.
      self.changes = self.revision() + 1;
      let old = self.open.replace(OpenBattle {
         session: Rc::clone(&session),
         groups,
         closed: Vec::new(),
         front: (first.unwrap_or_default(), 0),
         seen: None,
      });
      self.problem = None;
      self.form = None;

      if let Some(old) = old {
         self.game.workspace().release(old.session.project.owner());
      }

      if let Some(open) = &mut self.open
         && !front.is_some_and(|front| open.show(&front))
      {
         open.refresh();
      }

      if session.project.needs_migration() {
         self.ask = Some(Ask::form(
            MIGRATE,
            MIGRATE_TITLE,
            "Yes",
            vec![Element::text("text", MIGRATE_QUESTION)],
         ));
      }
   }

   fn offer_split(&mut self, path: &Path, keys: &[&str], target: &str) {
      let name = path.file_name().unwrap_or_default().to_string_lossy();
      let question = format!(
         "{name} holds the battle structure ({}) that now lives in its own file. Split it into {name} + {target}? The \
          values move unchanged.",
         keys.join(", ")
      );
      self.problem = Some(question.clone());
      self.ask = Some(Ask::form(
         SPLIT,
         "Split battle data",
         "Yes",
         vec![Element::text("text", question)],
      ));
      self.next = Some(Next::Open(path.to_path_buf()));
   }

   pub(super) fn answer_split(&mut self, answer: &Answer) {
      let Some(Next::Open(path)) = self.next.take() else {
         return;
      };

      if !matches!(answer, Answer::Accept(_)) {
         let refused = BattleProject::open(&path, Some(self.game.workspace())).err();
         let refused = refused.map(|problem| problem.message().to_string());
         self.refuse_open(&refused.unwrap_or_default());
         return;
      }

      match split(&path, false) {
         Ok((structure, keys)) => {
            self.open_file(&path);
            let file = |path: &Path| {
               path
                  .file_name()
                  .unwrap_or_default()
                  .to_string_lossy()
                  .into_owned()
            };
            self.say(format!(
               "Split {}: {} structure key(s) moved to {}",
               file(&path),
               keys.len(),
               file(&structure)
            ));
         }
         Err(problem) => self.refuse_open(problem.message()),
      }
   }

   /// Goes on at once, or asks about unsaved changes first.
   pub(super) fn settle(&mut self, next: Next) {
      if !self.is_dirty() {
         self.go_on(next);
         return;
      }

      let question = Element::text("text", "Save all changes first?");
      let ask = Ask::form(SETTLE, "Unsaved changes", "Save", vec![question]);
      self.ask = Some(ask.or("Don't save"));
      self.next = Some(next);
   }

   fn go_on(&mut self, next: Next) {
      match next {
         Next::New => {
            let folder = self.game.folder().filter(|_| self.open.is_none());
            let folder = folder.map(|folder| folder.join("data").display().to_string());
            self.form = Some(NewForm::new(folder.unwrap_or_default()));
         }
         Next::Open(path) => self.open_file(&path),
      }
   }

   pub(super) fn answer_settle(&mut self, answer: &Answer) {
      let Some(next) = self.next.take() else {
         return;
      };

      match answer {
         Answer::Accept(_) => match self.save() {
            Ok(()) => self.go_on(next),
            Err(problem) => self.warn("Save", problem.message()),
         },
         Answer::Other => self.go_on(next),
         Answer::Cancel => {}
      }
   }

   pub(super) fn save_file(&mut self) {
      let document = self.open.as_ref().and_then(|open| open.panel()?.document());
      let Some(document) = document else {
         return;
      };
      let mut saved = Vec::new();

      for unsaved in document.unsaved_with_groups() {
         if !unsaved.is_dirty() {
            continue;
         }

         if let Err(problem) = unsaved.save() {
            self.warn("Save", problem.message());
            return;
         }

         saved.push(file_text(&unsaved));
      }

      let own = file_text(&document);
      self.say(format!(
         "Saved {}",
         if saved.is_empty() { own } else { saved.join(", ") }
      ));
      self.refresh();
   }

   pub(super) fn migrate(&mut self) {
      let Some(project) = self.open.as_ref().map(|open| Rc::clone(&open.session.project)) else {
         return;
      };
      let done = project.migrate();
      self.say(if done.is_empty() {
         "Nothing to migrate".to_string()
      } else {
         format!("Migrated: {}", done.join(", "))
      });
      self.refresh();
   }

   pub(super) fn validate(&mut self) {
      if let Some(open) = &self.open {
         match open.session.compile() {
            Some(problem) => self.warn("Validate", &problem),
            None => self.say("The battle data compiles."),
         }
      }
   }
}
