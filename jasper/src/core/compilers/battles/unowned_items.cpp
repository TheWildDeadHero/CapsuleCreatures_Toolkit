/// @file
/// See unowned_items.h.
#include "compilers/battles/unowned_items.h"

#include <algorithm>
#include <numeric>

#include "collections.h"
#include "compilers/battles/inventory_compiler.h"
#include "compilers/effects/effect_numbers.h"
#include "compilers/fraction.h"

namespace jasper::battles
{

namespace
{

using effects::Wide;

/// What a draw can have at most, for a message: a longer one is not written out.
constexpr Wide kWidest = static_cast<Wide>(1) << 100;

const Keys kItemKeys = {"item", "chance"};
const Keys kRollKeys = {"out_of", "empty"};

struct Row
{
   int item;
   Fraction chance;
};

using SpeciesRows = std::vector<std::pair<std::string, std::vector<Row>>>;

Wide divisor_of(Wide a, Wide b)
{
   while (b != 0)
   {
      a = std::exchange(b, a % b);
   }

   return a;
}

/// @return whether the chances together are more than sure
bool is_above_one(const std::vector<Row>& rows)
{
   Wide number = 0;
   Wide of = 1;

   for (const Row& row : rows)
   {
      number = number * row.chance.d + row.chance.n * of;
      of *= row.chance.d;
      Wide shared = divisor_of(number, of);
      number /= shared;
      of /= shared;
   }

   return number > of;
}

std::vector<Row> rows_of(const json::Value& given, const std::vector<std::string>& items, const std::string& place)
{
   if (given.array() == nullptr || given.array()->size() > UnownedItems::kMaxItems)
   {
      refuse(place, ": a list of up to ", UnownedItems::kMaxItems, " {\"item\", \"chance\"} entries");
   }

   std::vector<Row> rows;

   for (const json::Value& value : *given.array())
   {
      std::string at_row = message(place, "[", rows.size(), "]");
      const json::Object& entry = check_keys(value, kItemKeys, at_row);
      const json::Value& item = entry.get("item");
      int id = position(items, item) + 1;

      if (id == 0)
      {
         refuse(at_row, ".item: an item of the manifest, got ", quote(item));
      }

      if (std::ranges::find(rows, id, &Row::item) != rows.end())
      {
         refuse(at_row, ".item: ", quote(item), " is listed twice (give it once, with the chances added)");
      }

      Odds chance = odds(entry.get("chance"), at_row + ".chance");

      if (chance.number <= 0)
      {
         refuse(at_row, ".chance: above 0 (leave the item out instead)");
      }

      rows.push_back({id, Fraction::of(chance.number, chance.of)});
   }

   if (is_above_one(rows))
   {
      refuse(place, ": the chances add up to more than 1");
   }

   return rows;
}

std::string shown_chance(const Fraction& chance)
{
   return chance.d == 1 ? std::to_string(chance.n) : message(chance.n, "/", chance.d);
}

/// @return how many outcomes the draw has
int outcomes_of(const json::Object& given, const SpeciesRows& lists, const std::string& place)
{
   const json::Value& stated = given.get("out_of");

   if (stated.is_null())
   {
      Wide all = 1;

      for (const auto& [name, rows] : lists)
      {
         for (const Row& row : rows)
         {
            all = all > kWidest ? all : all / divisor_of(all, row.chance.d) * row.chance.d;
         }
      }

      if (all > kU16Max)
      {
         refuse(place, ": the chances need a draw of ", quote(effects::number_node(all)), " outcomes (above ", kU16Max,
                "); give \"out_of\" with a value every chance divides");
      }

      return static_cast<int>(all);
   }

   const int64_t* out_of = stated.integer();

   if (out_of == nullptr || *out_of < 1 || *out_of > kU16Max)
   {
      refuse(place, ".out_of: an integer 1-", kU16Max, ", got ", quote(stated));
   }

   for (const auto& [name, rows] : lists)
   {
      for (const Row& row : rows)
      {
         if (*out_of % row.chance.d != 0)
         {
            refuse(place, ".out_of: a chance of ", shown_chance(row.chance), " is not a whole share of ", *out_of);
         }
      }
   }

   return static_cast<int>(*out_of);
}

} // namespace

const std::vector<std::string>& UnownedItems::empty_places()
{
   static const std::vector<std::string> kPlaces = {"last", "first"};
   return kPlaces;
}

std::optional<UnownedItems> UnownedItems::read(const json::Object& battle, const std::string& where,
                                               const std::string& structure_where)
{
   json::Array listed = list_of(battle, "items");
   std::vector<std::string> items;

   for (const json::Object* item : listed.objects())
   {
      items.push_back(item->text_or("name", ""));
   }

   SpeciesRows lists;
   json::Array species = list_of(battle, "species");

   for (size_t i = 0; i < species.size(); i++)
   {
      json::Value given = value_in(species[i], kKey);

      if (given.is_null())
      {
         continue;
      }

      std::string name = shown(value_in(species[i], "name"));
      std::vector<Row> rows = rows_of(given, items, message(where, ": species[", i, "] (", name, ").", kKey));

      if (!rows.empty())
      {
         lists.emplace_back(name, std::move(rows));
      }
   }

   std::string place = message(structure_where, ": ", kRollKey);
   json::Value given = battle.get(kRollKey).is_null() ? json::Value(json::Object()) : battle.get(kRollKey);
   const json::Object& roll = check_keys(given, kRollKeys, place);
   UnownedItems found;
   found.empty_first = choice(roll.get("empty", empty_places()[0]), empty_places(), place + ".empty") == 1;
   found.out_of = outcomes_of(roll, lists, place);

   for (const auto& [name, rows] : lists)
   {
      found.by_species.emplace_back(name, mapped(rows, [&](const Row& row)
      {
         return UnownedItem{row.item, static_cast<int>(row.chance.n * (found.out_of / row.chance.d)), row.chance};
      }));
   }

   return lists.empty() ? std::nullopt : std::optional(std::move(found));
}

void UnownedItems::check_items(const std::vector<std::optional<ItemFields>>& fields,
                               const std::vector<std::string>& item_names, const std::string& where) const
{
   for (const auto& [name, rows] : by_species)
   {
      for (const UnownedItem& row : rows)
      {
         if (!at(fields, row.item)->holdable)
         {
            refuse(where, ": species ", quote(name), " ", kKey, ": ", quote(at(item_names, row.item - 1)),
                   " is not holdable");
         }
      }
   }
}

Lines UnownedItems::write(const std::vector<SpeciesInfo>& species) const
{
   std::vector<size_t> first = {0};
   std::vector<UnownedItem> all;

   for (const SpeciesInfo& one : species)
   {
      for (const auto& [name, rows] : by_species)
      {
         if (name == one.name)
         {
            append(all, rows);
         }
      }

      first.push_back(all.size());
   }

   std::string list = names_joined(all, [](const UnownedItem& row)
   {
      return message("{", row.item, ", ", row.share, "}");
   });
   return {
      "namespace capsule::battle {",
      "",
      "namespace {",
      "",
      "/// Each species' first unowned held item (and the end).",
      message("const uint16_t kUnownedFirst[] = {", numbers_joined(first), "};"),
      "/// The unowned held items, species by species: {item, share of out_of}.",
      message("const UnownedItem kUnownedList[] = {", list, "};"),
      message("const UnownedItemData kUnownedItems = {kUnownedFirst, kUnownedList, ", out_of, ", ",
              hex_byte(empty_first ? 1 : 0), ", 0};"),
      "",
      "} // namespace",
      "",
      "const UnownedItemData* unowned_item_data()",
      "{",
      "   return &kUnownedItems;",
      "}",
      "",
      "} // namespace capsule::battle",
      "",
   };
}

} // namespace jasper::battles
