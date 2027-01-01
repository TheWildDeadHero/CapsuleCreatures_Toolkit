/// @file
/// The list of what has effect logic in a battle.
#pragma once

#include <functional>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/logic/logic_owners.h"
#include "panels/node.h"

namespace jasper::battle_edits::views
{

class EffectsPanel;

class LogicOwnersPart
{
public:
   explicit LogicOwnersPart(EffectsPanel& panel);

   /// Forgets what was read of the battle before.
   void forget();

   /// Reads the owners. They stay as they were while a source doesn't parse.
   /// @return whether the sources parse
   bool read(const BattleProject& battle);

   /// An owner's row, or null without logic.
   const OwnerRow* row_of(const std::string& kind, const std::string& name) const;

   /// The last owner that starts at a line of a source or before it, or null.
   const OwnerRow* row_at(const std::string& file, int line) const;

   /// An owner by "kind:name" or by its name alone, or nothing. One without logic is shown in the list from then on.
   std::optional<std::pair<std::string, std::string>> find(const BattleProject& battle, const std::string& wanted);

   Node node(const BattleProject& battle);

private:
   /// An owner as the list shows it.
   struct Shown
   {
      std::string kind;
      std::string name;
      std::optional<std::string> file;   ///< Nothing without logic.
      int handlers;
   };

   std::vector<Shown> shown(const BattleProject& battle) const;
   std::vector<ListEntry> groups(const BattleProject& battle) const;
   ListEntry entry_of(const Shown& one, bool by_file) const;
   void choose(const std::string& id);
   void add();
   void add_global();
   void remove();
   void rename();
   void give(const std::string& name);

   EffectsPanel& panel_;
   std::vector<OwnerRow> rows_;
   int grouping_ = 0;
   bool only_with_logic_ = true;
   std::string hook_;   ///< Only owners with a handler on this are shown (empty: all).
};

} // namespace jasper::battle_edits::views
