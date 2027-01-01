/// @file
/// The parts of the chosen statement or handler of effect logic.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/logic/logic_read_part.h"
#include "battles/battle_project.h"
#include "battles/logic/node_path.h"
#include "battles/logic/statement_fields.h"

namespace jasper::battle_edits::views
{

class EffectsPanel;

class LogicFieldsPart
{
public:
   explicit LogicFieldsPart(EffectsPanel& panel);

   /// Forgets what was typed but not taken.
   void forget();

   /// @param now  the chosen statement or handler, or null for nothing or a block
   Node node(const BattleProject& battle, const json::Object* now);

private:
   /// What the fields are made with.
   struct Shown
   {
      const BattleProject& battle;
      const json::Object& node;
      const NodePath& path;
      const NameLists& names;
      const std::vector<std::string>& words;
   };

   Node field_node(const Shown& shown, const StatementField& field);
   Node value_node(const Shown& shown, const StatementField& field, const std::string& text);

   /// Asks which value the texts below go into, when there are several.
   std::optional<Node> target(const std::vector<std::string>& values);

   bool set(const NodePath& path, const StatementField& field, const std::string& text);

   /// Changes an expression. One that is refused stays in its field, with what is wrong.
   void set_value(const NodePath& path, const StatementField& field, const std::string& text);

   /// Puts a text behind a value or in its place.
   void insert(const json::Object& now, const NodePath& path, const StatementField& field, const std::string& text,
               bool replaces);

   EffectsPanel& panel_;
   std::map<std::string, std::string> typed_;   ///< Refused texts by their fields.
   LogicReadPart reads_;
   std::string into_;
};

} // namespace jasper::battle_edits::views
