/// @file
/// What a test battle is made of: its parties, starting values, choices and what it traces.
#pragma once

#include <functional>
#include <map>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battle_panels/row_part.h"
#include "battles/battle_project.h"
#include "battles/bench/scenario_cells.h"
#include "json/value.h"

namespace jasper::battle_edits::views
{

class BenchPanel;

class BenchFormPart
{
public:
   explicit BenchFormPart(BenchPanel& panel);

   /// Forgets what was typed but not taken, and the chosen rows.
   void forget();

   Node node(const BattleProject& battle, const json::Object& scenario);

private:
   /// The names a column's cells choose from; none for a text.
   using Offers = std::function<std::vector<std::string>(const ScenarioColumn&)>;

   /// Writes a row that was changed.
   using Put = std::function<void(json::Object& scenario, int row, const json::Object& made)>;

   using Reader = json::Array (*)(const std::string& text);

   /// A table of some of the scenario's parts.
   struct Table
   {
      std::string label;   ///< What changing a cell is called.
      const std::vector<ScenarioColumn>& columns;
      std::vector<json::Object> rows;
      Offers offers;
      Put put;             ///< Empty: the cells stay as they are.
   };

   Node table(RowPart& part, const Table& table, RowActions actions);
   Node head(const BattleProject& battle, const json::Object& scenario);
   Node parties(const BattleProject& battle, const json::Object& scenario);
   Node members(const BattleProject& battle, const json::Object& scenario);
   Node pokes(const BattleProject& battle, const json::Object& scenario);
   Node foot(const json::Object& scenario);

   /// Lines of text that stand for a list.
   Node text_node(const std::string& heading, const std::string& key, const std::string& text, Reader read,
                  const std::string& hint);
   void commit(const std::string& key, const std::string& text, Reader read);

   /// @name Changes of a part; null takes it out
   ///@{
   void put(const std::string& label, const std::string& key, const json::Value& value);
   void put_field(const std::string& label, const std::string& key, const json::Value& value);
   ///@}

   BenchPanel& panel_;
   RowPart parties_;
   RowPart members_;
   RowPart pokes_;

   /// Texts that could not be read, with what is wrong, by their keys.
   std::map<std::string, std::pair<std::string, std::string>> refused_;
};

} // namespace jasper::battle_edits::views
