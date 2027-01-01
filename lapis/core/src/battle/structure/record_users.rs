//! Where the game's field scripts use the record's roles.

use std::fs;
use std::path::PathBuf;
use std::rc::Rc;

use super::record::RoleKind;
use crate::battle::project::BattleProject;
use crate::compilers::battle::layout::CUSTOM_ROLE_BASE;
use crate::compilers::script::Language;
use crate::compilers::script::lexer::{Token, TokenKind, tokenize};
use crate::json::{self, Json, plain};
use crate::python_text::{BY_PREFIX, whole_number};

/// The statements that name a role.
const ROLE_STATEMENTS: [&str; 2] = ["role_get", "role_set"];

/// The key by which a placeholder names a role.
const RECORD_KEY: &str = "record";

/// The base of a number with zeros before it.
const DECIMAL: u32 = 10;

/// What happens to a role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoleChange {
   /// It gets another name; the ids stay.
   Renamed,
   /// The record no longer holds it, so the ids of the roles after it change.
   Removed,
   /// The record holds it again, so the ids from its new one on change.
   Stored,
}

/// The line, the statement and the role of every statement of a source that names one.
fn role_statements(tokens: &[Token]) -> Vec<(usize, &str, &str)> {
   let is_symbol = |token: &Token, symbol: &str| token.kind == TokenKind::Symbol && token.text == symbol;
   let mut found = Vec::new();

   for (at, token) in tokens.iter().enumerate() {
      let is_statement = token.kind == TokenKind::Name && ROLE_STATEMENTS.contains(&token.text.as_str());

      if !is_statement || tokens.get(at + 1).is_none_or(|next| next.text != "(") {
         continue;
      }

      let mut depth = 0;
      let operands = tokens.get(at + 2..).unwrap_or_default();

      for (place, operand) in operands.iter().enumerate() {
         if is_symbol(operand, "(") {
            depth += 1;
         } else if is_symbol(operand, ")") {
            if depth == 0 {
               break;
            }

            depth -= 1;
         } else if is_symbol(operand, ",") && depth == 0 {
            if let Some(role) = operands.get(place + 1) {
               found.push((token.line, token.text.as_str(), role.text.as_str()));
            }

            break;
         }
      }
   }

   found
}

/// A role a script names by its id.
fn role_number(text: &str) -> Option<i64> {
   if !text.starts_with(|c: char| c.is_ascii_digit()) {
      return None;
   }

   let number = whole_number(text, BY_PREFIX).or_else(|| whole_number(text, DECIMAL))?;
   i64::try_from(number).ok()
}

impl BattleProject {
   /// The manifest of the game's scripts, when they read this battle's record.
   fn scripts_of_record(&self) -> Option<(PathBuf, Json)> {
      let path = self.scripts_manifest()?;
      let data = json::load(&path).ok()?;
      data.as_object()?;
      let own = |path: PathBuf| fs::canonicalize(&path).unwrap_or(path);

      if let Some(battle) = data.text("battle")
         && own(path.with_file_name(battle)) != own(self.battle().path().to_path_buf())
      {
         return None;
      }

      Some((path, data))
   }

   /// Where the game's field scripts use a role, by its name or, when ids change, by a number that does.
   pub fn role_users(&self, name: &str, change: RoleChange) -> Vec<String> {
      let Some((path, data)) = self.scripts_of_record() else {
         return Vec::new();
      };
      let rows = self.role_rows();
      let custom = || rows.iter().filter(|row| row.kind == RoleKind::Custom);
      let id = custom().find(|row| row.name == name).and_then(|row| row.id);
      let stored_before = custom()
         .take_while(|row| row.name != name)
         .filter(|row| row.is_stored);
      let first = match change {
         RoleChange::Renamed => None,
         RoleChange::Removed => id,
         RoleChange::Stored => id.map(|_| CUSTOM_ROLE_BASE + stored_before.count() as i64),
      };
      let moved = first.map(|first| first..CUSTOM_ROLE_BASE + custom().count() as i64);
      let language = Language::current().ok();
      let mut users = Vec::new();

      for source in data.entries("sources").iter().map(plain) {
         let file = path.with_file_name("").join(&source);
         let shown: Rc<str> = file.file_name().unwrap_or_default().to_string_lossy().into();
         let text = fs::read_to_string(&file).ok();
         let tokens = text
            .zip(language.as_ref())
            .and_then(|(text, language)| tokenize(&text, &shown, language).ok())
            .unwrap_or_default();

         for (line, statement, role) in role_statements(&tokens) {
            let has_moved = || {
               moved
                  .as_ref()
                  .zip(role_number(role))
                  .is_some_and(|(moved, id)| moved.contains(&id))
            };

            if role == name {
               users.push(format!("scripts: {source} line {line} ({statement} {name})"));
            } else if has_moved() {
               users.push(format!(
                  "scripts: {source} line {line} ({statement} role ID {role}: a custom role's ID moves)"
               ));
            }
         }
      }

      let placeholders = data.get("placeholders").and_then(Json::as_object);

      for (key, binding) in placeholders.into_iter().flatten() {
         if binding.text(RECORD_KEY) == Some(name) {
            users.push(format!("scripts: placeholder {{{key}}} ({RECORD_KEY} {name})"));
         }
      }

      users
   }
}
