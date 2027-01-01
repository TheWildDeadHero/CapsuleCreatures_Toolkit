/// @file
/// The tables a combination method looks its results up in.
#include <map>
#include <utility>

#include "battle_panels/fields.h"
#include "battle_panels/structure/combine_parts.h"
#include "battles/structure/combine_rules.h"
#include "battles/structure/combine_words.h"
#include "battles/structure/species_fields.h"
#include "collections.h"
#include "compilers/battles/combine_tables.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kSet = "Combination table";
constexpr const char* kAdd = "Add combination table";
constexpr const char* kRename = "Rename combination table";
constexpr float kGridLines = 16;

bool is_symmetric(const json::Object& table)
{
   const json::Value& given = table.get(combine_rules::kSymmetric);
   return given.flag() == nullptr || *given.flag();
}

} // namespace

CombineTablePart::CombineTablePart(BattlePanel& panel) : panel_(panel)
{
}

Node CombineTablePart::node(const BattleProject& battle, const std::string& method, const json::Object& given)
{
   std::vector<std::string> names = mapped(combine_words::tables(given), [](const auto& table) { return table.first; });

   if (!shown_ || !contains(names, *shown_))
   {
      shown_ = names.empty() ? std::nullopt : std::optional(names.front());
   }

   Node choice = buttons(method, names);

   if (!shown_)
   {
      return choice;
   }

   const json::Object& table = combine_rules::table_of(given, *shown_);
   return nodes::column({choice, settings(battle, method, table), grid(battle, method, table)});
}

Node CombineTablePart::buttons(const std::string& method, const std::vector<std::string>& names)
{
   bool has_one = shown_.has_value();
   return fields::row({
      fields::choice("Table", names, shown_, [this](const std::string& table) { show(table); }),
      nodes::button("Add", [this, method]
      {
         panel_.ask_name(kAdd, "", [this, method](const std::string& name)
         {
            if (panel_.edit(kAdd, [&]
            {
               combine_rules::add_table(panel_.project(), method, name, battles::GroupValues::kType);
            }))
            {
               show(name);
            }
         }, "Name (lower case)");
      }).with({.key = "add table", .tip = "A table keyed by the first type"}),
      nodes::button("Rename", [this, method]
      {
         panel_.ask_name(kRename, *shown_, [this, method](const std::string& name)
         {
            if (panel_.edit(kRename, [&]
            {
               combine_rules::rename_table(panel_.project(), method, *shown_, name);
            }))
            {
               show(name);
            }
         }, "New name");
      }).with({.key = "rename table", .enabled = has_one}),
      nodes::button("Remove", [this, method]
      {
         panel_.edit("Remove combination table",
                     [&] { combine_rules::remove_table(panel_.project(), method, *shown_); });
      }).with({.key = "remove table", .tip = "Remove it (refused while a rule names it)", .enabled = has_one}),
   });
}

Node CombineTablePart::settings(const BattleProject& battle, const std::string& method, const json::Object& table) const
{
   std::vector<std::string> keys = {battles::GroupValues::kType};
   append(keys, kept(species_fields::names(battle), [&](const std::string& field)
   {
      return !combine_rules::key_values(battle, field).empty();
   }));
   auto set = [this, method, name = *shown_](const combine_rules::TableChange& change)
   {
      panel_.edit(kSet, [&] { combine_rules::set_table(panel_.project(), method, name, change); });
   };
   return fields::row({
      fields::choice("key", keys, table.text_or(combine_words::kKey, ""),
                     [set](const std::string& key) { set({.key = key}); }),
      nodes::check("Symmetric", is_symmetric(table), [set](bool is_on) { set({.is_symmetric = is_on}); }),
   });
}

Node CombineTablePart::grid(const BattleProject& battle, const std::string& method, const json::Object& table) const
{
   std::vector<std::string> values = combine_rules::key_values(battle, table.text_or(combine_words::kKey, ""));
   std::map<std::pair<std::string, std::string>, std::string> cells;

   for (const combine_rules::Cell& cell : combine_rules::cells(table))
   {
      cells[{fields::shown(cell.row), fields::shown(cell.column)}] = fields::shown(cell.result);
   }

   auto text_of = [&, mirrors = is_symmetric(table)](const std::string& row, const std::string& column)
   {
      auto found = cells.find({row, column});
      found = found == cells.end() && mirrors ? cells.find({column, row}) : found;
      return found == cells.end() ? std::string() : found->second;
   };

   TableNode shown = {};
   shown.columns.push_back({.title = ""});
   std::vector<std::string> options = {""};
   append(options, values);

   for (const std::string& value : values)
   {
      shown.columns.push_back({.title = value, .options = options});
      Cells row = {{value}};

      for (const std::string& column : values)
      {
         row.push_back({text_of(value, column)});
      }

      shown.rows.push_back(row);
   }

   shown.commit = [this, method, name = *shown_, values](int row, int column, const std::string& text)
   {
      if (column <= 0)
      {
         return;
      }

      std::string result = trimmed(text);
      panel_.edit("Combination cell", [&]
      {
         combine_rules::set_cell(panel_.project(), method, name,
                                 {.row = at(values, row), .column = at(values, column - 1),
                                  .result = result.empty() ? json::Value() : json::Value(result)});
      });
   };
   return Node{std::move(shown)}.with({.key = "combination table", .height = kGridLines});
}

void CombineTablePart::show(const std::string& table)
{
   shown_ = table;
   panel_.refresh();
}

} // namespace jasper::battle_edits::views
