/// @file
/// Lists of named entries in the structure that are changed in the same way, and answers from forms.
#pragma once

#include <functional>
#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits
{

/// One of the structure's lists. Its changes throw DocumentError, and are refused when they break the battle.
struct NamedList
{
   std::string key;                                         ///< The list.
   std::string noun;                                        ///< One of its entries, as messages say it.
   int most;                                                ///< Most entries.
   std::function<void(const BattleProject&)> check = {};    ///< Compiles the list alone; may be empty.

   /// Its entries that have a name.
   std::vector<const json::Object*> all(const BattleProject& project) const;
   std::vector<std::string> names(const BattleProject& project) const;
   const json::Object& entry(const BattleProject& project, const std::string& name) const;

   /// An entry for changing it. Fetch it again after anything was compiled.
   json::Object& edit_entry(const BattleProject& project, const std::string& name) const;

   /// A name without the blanks around it, if an entry can have it.
   /// @param current  the name the entry has now
   std::string check_name(const BattleProject& project, const std::string& name,
                          const std::optional<std::string>& current = std::nullopt) const;
   void check_room(const BattleProject& project) const;

   /// Makes a change that must not break the battle.
   void change(const BattleProject& project, const std::function<void()>& change) const;

   /// Changes one entry that way.
   void change_entry(const BattleProject& project, const std::string& name,
                     const std::function<void(json::Object&)>& change) const;

   void insert(const BattleProject& project, const json::Object& entry, std::optional<int> at = std::nullopt) const;
   void remove(const BattleProject& project, const std::string& name) const;
   void move(const BattleProject& project, const std::string& name, int by) const;

   /// @param usual  the value that is left out
   void set(const BattleProject& project, const std::string& name, const std::string& part, const json::Value& value,
            const json::Value& usual = {}) const;
   void set_label(const BattleProject& project, const std::string& name, const std::string& label, int longest) const;

private:
   json::Array& live(const BattleProject& project) const;
};

/// Names with commas between them, or "none".
std::string or_none(const std::vector<std::string>& names);

/// Answers from forms.
namespace asked
{

/// One of some words; anything else is refused.
/// @param none  what the message says when there are none
std::string choice(const std::optional<std::string>& value, const std::vector<std::string>& choices,
                   const std::string& what, const std::string& none = "");

/// An expression: a number, a text, or null for an empty one.
json::Value expression(const std::optional<std::string>& text);

/// A text of digits as the number it is.
json::Value number_or_name(const std::string& text);

/// Names written with commas between them.
std::vector<std::string> names(const std::string& text);

} // namespace asked

} // namespace jasper::battle_edits
