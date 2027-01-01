/// @file
/// The placeholders and terms of a game's field texts. Each change is one undo step of the scripts, and one that would
/// break placeholders that were right is refused.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "json/value.h"
#include "scripts/script_placeholders.h"
#include "scripts/script_project.h"
#include "scripts/script_surroundings.h"

namespace jasper::placeholder_edits
{

using Kind = ScriptPlaceholders::Kind;

/// A placeholder as a list shows it.
struct Row
{
   std::string name;
   std::optional<Kind> kind;   ///< What it is bound to, or nothing when the binding is broken.
   json::Value value;
   json::Object extra;         ///< The keys besides the kind's own: a form or a slot.
   std::optional<int> cells;   ///< The most cells it prints, or nothing when the placeholders are wrong.
   int uses;                   ///< How many texts use it.
};

/// A term as a list shows it.
struct TermRow
{
   std::string concept_name;
   std::string word;
   std::string plural;
   std::vector<std::string> bindings;   ///< The placeholders bound to it.
   int uses;
};

/// @name Reading
///@{

/// Whether field texts are markup: braces then stand for placeholders, terms and controls.
bool has_markup(const ScriptProject& project);

/// What is wrong with the placeholders, or nothing.
std::optional<std::string> problem(const ScriptProject& project, const ScriptSurroundings& surroundings);
std::vector<Row> rows(const ScriptProject& project, const ScriptSurroundings& surroundings);
std::vector<TermRow> term_rows(const ScriptProject& project, const ScriptLanguage& language);
///@}

/// @name Placeholders
///@{

/// Makes field texts markup, or plain texts when there are no placeholders.
void set_markup(ScriptProject& project, bool is_on);

/// Declares a placeholder for a name of the longest length.
void add(ScriptProject& project, const std::string& name, const ScriptSurroundings& surroundings);

/// Binds a placeholder.
/// @param extra  a form or a slot, for the kinds that take one
void bind(ScriptProject& project, const std::string& name, Kind kind, const json::Value& value,
          const json::Object& extra, const ScriptSurroundings& surroundings);

/// Renames a placeholder, in the sources' texts too.
void rename(ScriptProject& project, const std::string& old_name, const std::string& name,
            const ScriptSurroundings& surroundings);

/// Removes a placeholder no text uses.
void remove(ScriptProject& project, const std::string& name, const ScriptLanguage& language);

/// Moves a placeholder up (-1) or down (1). The game's code knows it by its place.
void move(ScriptProject& project, const std::string& name, int step);
///@}

/// @name Terms
///@{

/// Gives a concept its word, with a plural or without (empty).
void set_term(ScriptProject& project, const std::string& concept_name, const std::string& word,
              const std::string& plural, const ScriptSurroundings& surroundings);

/// Removes a term nothing uses.
void remove_term(ScriptProject& project, const std::string& concept_name, const ScriptLanguage& language);
///@}

} // namespace jasper::placeholder_edits
