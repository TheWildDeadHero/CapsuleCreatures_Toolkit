/// @file
/// See scenario_cells.h.
#include "battles/bench/scenario_cells.h"

#include <algorithm>

#include "battles/bench/scenario_words.h"
#include "battles/entry_tools.h"
#include "collections.h"
#include "compilers/battles/checks.h"

namespace jasper::battle_edits::scenario_cells
{

namespace
{

using battles::shown;

constexpr const char* kEmpty = "-";
constexpr char kSeparator = ',';
constexpr char kSlotSeparator = '/';

/// An object's entries as "NAME VALUE" with commas between them.
template <typename Write>
std::string pairs_text(const json::Object& given, Write write)
{
   return names_joined(given, [&](const auto& one) { return message(one.first, " ", write(one.second)); });
}

std::string stage_text(const json::Value& value)
{
   return (value.integer() != nullptr && *value.integer() >= 0 ? "+" : "") + shown(value);
}

std::string pool_text(const json::Value& value)
{
   return value.array() != nullptr ? join(mapped(*value.array(), shown), std::string(1, kSlotSeparator))
                                   : shown(value);
}

std::string cell_text(const json::Value& value, CellForm form)
{
   const json::Object* object = value.object();

   if (form == CellForm::Names && value.array() != nullptr)
   {
      return names_joined(*value.array(), [](const json::Value& one) { return one.is_null() ? kEmpty : shown(one); });
   }

   if (object != nullptr && form == CellForm::Stages)
   {
      return pairs_text(*object, stage_text);
   }

   if (object != nullptr && form == CellForm::Counts)
   {
      return pairs_text(*object, shown);
   }

   if (object != nullptr && form == CellForm::Pools)
   {
      return pairs_text(*object, pool_text);
   }

   return shown(value);
}

/// What stands between the commas of a cell.
std::vector<std::string> parts_of(const std::string& text)
{
   return kept(mapped(split(text, kSeparator), trimmed), [](const std::string& one) { return !one.empty(); });
}

/// A pool's value: a number, or a list with one per move slot; null for anything else.
json::Value read_pool(const std::string& text)
{
   json::Array slots;

   for (const std::string& part : split(text, kSlotSeparator))
   {
      json::Value slot = scenario_words::number(part);

      if (slot.is_null())
      {
         return {};
      }

      slots.add(std::move(slot));
   }

   return slots.size() > 1 ? json::Value(std::move(slots)) : slots[0];
}

template <typename Read>
json::Object read_pairs(const std::string& text, Read read, const std::string& rule)
{
   json::Object made;

   for (const std::string& part : parts_of(text))
   {
      size_t space = part.rfind(' ');
      json::Value value = space != std::string::npos ? read(part.substr(space + 1)) : json::Value();

      if (value.is_null())
      {
         deny(battles::quote(part), ": ", rule);
      }

      made.set(trimmed(part.substr(0, space)), std::move(value));
   }

   return made;
}

json::Value read_cell(const std::string& text, const ScenarioColumn& column)
{
   switch (column.form)
   {
   case CellForm::Number:
   {
      json::Value number = scenario_words::number(text);

      if (number.is_null())
      {
         deny(column.key, ": ", battles::quote(text), " is not a number");
      }

      return number;
   }

   case CellForm::Names:
   {
      json::Array names;

      for (const std::string& part : parts_of(text))
      {
         names.add(part == kEmpty ? json::Value() : json::Value(part));
      }

      return names;
   }

   case CellForm::Stages:
   case CellForm::Counts:
      return read_pairs(text, scenario_words::number, "a stage is NAME VALUE (e.g. attack +2)");

   case CellForm::Pools:
      return read_pairs(text, read_pool, "a resource is NAME VALUE or NAME V/V/... (one per move slot)");

   default:
      return text == kEmpty ? json::Value() : json::Value(text);
   }
}

} // namespace

const std::vector<ScenarioColumn>& parties()
{
   static const std::vector<ScenarioColumn> kColumns = {
      {"side", "Side", CellForm::Number},
      {"controller", "Controller", CellForm::Name},
      {"flags", "Flags", CellForm::Names},
      {scenario_words::kPartyData, "Party of the data", CellForm::Name},
   };
   return kColumns;
}

const std::vector<ScenarioColumn>& members()
{
   static const std::vector<ScenarioColumn> kColumns = {
      {"species", "Species", CellForm::Name}, {"level", "Level", CellForm::Number},
      {"item", "Item", CellForm::Name},       {"trait", "Trait", CellForm::Name},
      {"moves", "Moves", CellForm::Names},    {"hp", "HP", CellForm::Number},
      {"status", "Status", CellForm::Name},   {"resources", "Resources", CellForm::Pools},
   };
   return kColumns;
}

const std::vector<ScenarioColumn>& pokes()
{
   static const std::vector<ScenarioColumn> kColumns = {
      {"party", "Party", CellForm::Number},
      {"member", "Member", CellForm::Number},
      {"hp", "HP", CellForm::Number},
      {"status", "Status", CellForm::Name},
      {"status_counter", "Status turns", CellForm::Number},
      {"status_aux", "Confusion", CellForm::Number},
      {"counters", "Counters", CellForm::Counts},
      {"item", "Item", CellForm::Name},
      {"volatiles", "Volatiles", CellForm::Names},
      {"stages", "Stages", CellForm::Stages},
      {"resources", "Resources", CellForm::Pools},
   };
   return kColumns;
}

std::vector<std::string> texts(const json::Object& row, const std::vector<ScenarioColumn>& columns)
{
   return mapped(columns, [&](const ScenarioColumn& column)
   {
      const json::Value* value = row.find(column.key);
      return value == nullptr   ? std::string()
             : value->is_null() ? std::string(kEmpty)
                                : cell_text(*value, column.form);
   });
}

json::Object row(const std::vector<std::string>& texts, const std::vector<ScenarioColumn>& columns,
                 const json::Object& old)
{
   json::Object made;

   for (size_t i = 0; i < std::min(texts.size(), columns.size()); i++)
   {
      std::string text = trimmed(texts[i]);

      if (!text.empty())
      {
         made.set(columns[i].key, read_cell(text, columns[i]));
      }
   }

   for (const auto& [key, value] : old)
   {
      if (std::ranges::find(columns, key, &ScenarioColumn::key) == columns.end())
      {
         made.set(key, value);
      }
   }

   return made;
}

} // namespace jasper::battle_edits::scenario_cells
