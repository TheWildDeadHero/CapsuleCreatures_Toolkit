/// @file
/// A list of named entries of the battle, with the buttons that change it.
#pragma once

#include <functional>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/battle_panel.h"

namespace jasper::battle_edits::views
{

/// How a list of named entries is read and changed. A function that is missing leaves its button out.
struct EntryActions
{
   using Names = std::vector<std::string>;

   std::function<Names(const BattleProject&)> names;
   std::function<std::string(const BattleProject&, const std::string&)> line = {};   ///< What the list shows of one.
   std::function<std::string(const BattleProject&, const std::string&)> tip = {};
   std::function<void(BattleProject&, const std::string&)> add = {};
   std::function<void()> ask_add = {};                                               ///< Asks for more than a name.
   std::function<Names(const BattleProject&)> offers = {};                           ///< The names one can add.
   std::function<void(BattleProject&, const std::string& old, const std::string& name)> copy = {};
   std::function<void(BattleProject&, const std::string& old, const std::string& name)> rename = {};
   std::optional<std::string> rename_question = {};
   std::function<void(BattleProject&, const std::string&)> remove = {};

   /// What to ask before one is removed, or nothing.
   std::function<std::optional<std::string>(const BattleProject&, const std::string&)> warning = {};
   std::function<void(BattleProject&, const std::string&, int by)> move = {};
};

class EntryPart
{
public:
   /// @param panel  the panel it is in, which must outlive it
   /// @param noun   one of the entries, as people say it
   EntryPart(BattlePanel& panel, std::string noun, EntryActions actions);

   /// The entry chosen: the one before when it is still there, or the first (empty: there is none).
   std::string selected(const BattleProject& battle);

   void pick(const std::string& name);

   /// The list alone.
   Node list(const BattleProject& battle, const std::string& heading = "");

   /// The list beside what it chooses.
   /// @param otherwise  shown while there is no entry
   Node beside(const BattleProject& battle, const std::function<Node(const std::string& name)>& form,
               const std::optional<Node>& otherwise = std::nullopt);

private:
   void start_new();
   void add_named(const std::string& name);
   void start_copy(const std::string& name);
   void start_rename(const std::string& old);
   void start_remove(const std::string& name);
   void shift(const std::string& name, int by);

   BattlePanel& panel_;
   std::string noun_;
   EntryActions actions_;
   std::string picked_;
};

} // namespace jasper::battle_edits::views
