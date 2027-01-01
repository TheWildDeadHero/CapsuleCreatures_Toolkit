/// @file
/// See combine_tables.h.
#include "compilers/battles/combine_tables.h"

#include <algorithm>
#include <set>
#include <tuple>

#include "collections.h"

namespace jasper::battles
{

namespace
{

constexpr size_t kCellParts = 3;

const Keys kTableKeys = {"key", "inputs", "symmetric", "cells"};

std::pair<int, int> inputs_of(const json::Value& value, const MethodRecord& method, const std::string& where)
{
   int64_t count = std::ssize(method.roles);
   const json::Array* pair = value.array();
   const int64_t* first = pair != nullptr && pair->size() == kPair ? (*pair)[0].integer() : nullptr;
   const int64_t* second = pair != nullptr && pair->size() == kPair ? (*pair)[1].integer() : nullptr;
   auto is_slot = [&](const int64_t* slot) { return slot != nullptr && *slot >= 0 && *slot < count; };

   if (!is_slot(first) || !is_slot(second) || *first == *second)
   {
      refuse(where, ".inputs: two different input slots (0 to ", count - 1, ")");
   }

   std::pair<int, int> slots = {static_cast<int>(*first), static_cast<int>(*second)};

   if (!at(method.places, slots.first) || !at(method.places, slots.second))
   {
      refuse(where, ".inputs: a table is keyed by records' species, not by an item slot");
   }

   return slots;
}

std::vector<CombineCell> cells_of(const json::Array& cells, const CombineTable& table, const GroupValues& groups,
                                  const std::string& where)
{
   std::set<std::pair<int, int>> seen;
   std::vector<CombineCell> found;

   for (size_t i = 0; i < cells.size(); i++)
   {
      std::string place = message(where, ".cells[", i, "]");
      const json::Array* row = cells[i].array();

      if (row == nullptr || row->size() != kCellParts)
      {
         refuse(place, ": [a, b, value]");
      }

      int a = groups.value((*row)[0], table.key, place);
      int b = groups.value((*row)[1], table.key, place);
      int value = groups.value((*row)[kCellParts - 1], table.key, place);

      if (!seen.insert(table.is_symmetric ? std::pair(std::min(a, b), std::max(a, b)) : std::pair(a, b)).second)
      {
         refuse(place, ": the pair ", quote((*row)[0]), ", ", quote((*row)[1]), " is given twice");
      }

      found.push_back({a, b, value});
   }

   return found;
}

CombineTable compile_table(const std::string& name, const json::Value& value, const MethodRecord& method,
                           const GroupValues& groups, const std::string& where)
{
   if (!is_identifier(name))
   {
      refuse(where, ": a table's name is a lower-case identifier");
   }

   const json::Object& given = check_keys(value, kTableKeys, where);
   const std::string* key = given.text("key");

   if (key == nullptr || (*key != GroupValues::kType && !groups.has_field(*key)))
   {
      refuse(where, ".key: a species field (", listed(groups.names(), "none declared"), ") or ",
             quote(GroupValues::kType));
   }

   CombineTable made = {};
   made.name = name;
   made.key = *key;
   made.field = groups.number_of(*key);
   std::tie(made.first, made.second) = inputs_of(given.get("inputs", json::Array{0, 1}), method, where);
   made.is_symmetric = flag(given, "symmetric", true, where);
   json::Value cells = given.get("cells", json::Array());

   if (cells.array() == nullptr || count_of(*cells.array()) > combine_tables::kMaxCells)
   {
      refuse(where, ".cells: a list of [a, b, value], at most ", combine_tables::kMaxCells);
   }

   made.cells = cells_of(*cells.array(), made, groups, where);
   return made;
}

} // namespace

GroupValues::GroupValues(std::vector<SpeciesField> fields, std::vector<std::string> types) :
   fields_(std::move(fields)), types_(std::move(types))
{
}

std::vector<std::string> GroupValues::names() const
{
   return mapped(fields_, &SpeciesField::name);
}

bool GroupValues::has_field(const json::Value& name) const
{
   return position(names(), name) >= 0;
}

int GroupValues::number_of(const std::string& key) const
{
   return key == kType ? kNone8 : index_of(names(), key);
}

int GroupValues::value(const json::Value& value, const std::string& key, const std::string& where) const
{
   if (key == kType)
   {
      int type = position(types_, value);

      if (type < 0)
      {
         refuse(where, ": ", quote(value), " is not a type (", join(types_, ", "), ")");
      }

      return type;
   }

   const SpeciesField& field = at(fields_, index_of(names(), key));

   if (value.text() == nullptr)
   {
      return integer(value, 0, field.max(), where);
   }

   int index = position(field.values, value);

   if (index < 0)
   {
      refuse(where, ": ", quote(value), " is not a value of ", quote(key), " (", listed(field.values), ")");
   }

   return index;
}

std::vector<CombineTable> combine_tables::compile(const json::Value& value, const MethodRecord& method,
                                                  const GroupValues& groups, const std::string& where)
{
   std::vector<CombineTable> found;

   if (value.is_null())
   {
      return found;
   }

   if (value.object() == nullptr || count_of(*value.object()) > kMaxTables)
   {
      refuse(where, ": {name: table}, at most ", kMaxTables);
   }

   for (const auto& [name, table] : *value.object())
   {
      found.push_back(compile_table(name, table, method, groups, message(where, ".", name)));
   }

   return found;
}

} // namespace jasper::battles
