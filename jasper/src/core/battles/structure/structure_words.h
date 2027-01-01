/// @file
/// The names the structure's conditions and expressions use, and its scripts.
#pragma once

#include <functional>
#include <optional>
#include <set>
#include <string>
#include <vector>

#include "battles/battle_project.h"
#include "battles/entry_tools.h"

namespace jasper::battle_edits
{

/// A text of the structure that holds a condition or an expression.
struct WordHolder
{
   json::Object* holder;
   std::string key;                     ///< What the holder keeps it under.
   std::string label;                   ///< The place, for people.
   std::set<std::string> records = {};  ///< The words that stand for a creature: what follows their point is a role.
};

namespace structure_words
{

/// Every text that holds a condition or an expression.
std::vector<WordHolder> holders(const LiveData& data);

/// The new word for a word of a text, or nothing for one that stays. A word that is found but stays gives itself.
using Renaming = std::function<std::optional<std::string>(const std::string& word)>;

/// Goes through the words of every text.
/// @param writes  whether the new words are written
/// @return the places that have a word the renaming knows
std::vector<std::string> follow(const LiveData& data, const Renaming& renamed, bool writes);

/// @name What a rename of something means for the texts
///@{
std::vector<std::string> follow_move(const LiveData& data, const std::string& old, const NewName& name);
std::vector<std::string> follow_passive(const LiveData& data, const std::string& old, const NewName& name);
std::vector<std::string> follow_item(const LiveData& data, const std::string& old, const NewName& name);
std::vector<std::string> follow_role(const LiveData& data, const std::string& old, const NewName& name);
std::vector<std::string> follow_species_field(const LiveData& data, const std::string& old, const NewName& name);
std::vector<std::string> follow_stat(const LiveData& data, const std::string& old, const NewName& name);

/// A flag or variable of the game's scripts, or a name of its world.
/// @param kind  the word before the point
std::vector<std::string> follow_game_name(const LiveData& data, const std::string& kind, const std::string& old,
                                          const NewName& name);
std::vector<std::string> follow_script(const LiveData& data, const std::string& old, const NewName& name);
///@}

/// The words an item and a role are known by.
std::vector<std::string> item_words(const std::string& name);
std::vector<std::string> role_words(const std::string& name);

/// A text with each of its whole words (names with points in them) replaced.
std::string with_words(const std::string& text, const std::function<std::string(const std::string&)>& change);

} // namespace structure_words

} // namespace jasper::battle_edits
