/// @file
/// The words of the script language for the editor: which fit at a place, and what they are for.
#pragma once

#include <map>
#include <optional>
#include <set>
#include <string>
#include <utility>
#include <vector>

#include "scripts/script_cursor.h"
#include "scripts/script_language.h"
#include "scripts/script_surroundings.h"

namespace jasper
{

class ScriptWords
{
public:
   using Words = std::vector<std::string>;

   explicit ScriptWords(const ScriptLanguage& language);

   /// Example statements to insert, with their first word.
   static const std::vector<std::pair<std::string, std::string>>& templates();

   /// Every word of the language.
   const std::set<std::string>& keywords() const;

   /// The words that may come at the cursor.
   /// @param text   the source before it
   /// @param check  what the sources declare
   Words completions(const std::string& text, const ScriptCheck& check) const;

   /// The help of a word: that of a route's steps.
   /// @param text  the source before it
   static std::optional<std::string> help(const std::string& text, const std::string& word);

private:
   Words candidates(const ScriptCursor& cursor, const ScriptCheck& check) const;

   /// The words after a flag's or variable's name.
   Words declaration(const Words& words) const;
   Words map_scripts(const Words& words, const ScriptCheck& check) const;
   Words route(const Words& words, const ScriptCheck& check) const;
   Words statement(const Words& words, const ScriptCheck& check) const;

   /// The words a statement takes after its first one, or after its object.
   Words kinds_of(const std::string& statement) const;

   Words lifetimes_;
   Words triggers_;

   /// The words that begin statements.
   Words statements_;
   std::map<std::string, Words> kinds_;
   std::set<std::string> keywords_;
};

} // namespace jasper
