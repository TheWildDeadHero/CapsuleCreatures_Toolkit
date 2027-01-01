/// @file
/// See formats.h.
#include "battles/structure/formats.h"

#include <algorithm>
#include <numeric>

#include "battles/battle_entries.h"
#include "battles/structure/guarded.h"
#include "battles/structure/named_list.h"
#include "battles/structure/record.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/turn_compiler.h"
#include "text.h"

namespace jasper::battle_edits
{

int FormatRow::positions() const
{
   int count = 0;

   for (const std::vector<int64_t>& side : sides)
   {
      count += count_of(side);
   }

   return count;
}

namespace formats
{

namespace
{

namespace compiler = battles::turn_compiler;

constexpr const char* kSides = "sides";

std::optional<std::string> problem_with(const BattleProject& project, const json::Object& format)
{
   return problem_of([&]
   {
      json::Array alone;
      alone.add(format);
      compiler::compile_formats(*manifests::strip(alone).array(), "battle", project.texts(),
                                static_cast<int>(record::party_size(project)));
   });
}

/// Changes a format; one that compiled has to compile after it.
void change_kept(const BattleProject& project, const std::string& name,
                 const std::function<void(json::Object&)>& change)
{
   std::optional<std::string> before = problem_with(project, battle_entries::entry(project, kKey, name));
   change(battle_entries::edit_entry(project, kKey, name));

   if (before)
   {
      return;
   }

   if (std::optional<std::string> now = problem_with(project, battle_entries::entry(project, kKey, name)))
   {
      throw DocumentError(*now);
   }
}

std::vector<ScreenPlace> places_in(const json::Value& value)
{
   std::vector<ScreenPlace> found;

   if (const json::Array* list = value.array())
   {
      for (const json::Value& one : *list)
      {
         found.push_back(pair_of(one).value_or(ScreenPlace(0, 0)));
      }
   }

   return found;
}

json::Array written(const std::vector<ScreenPlace>& places)
{
   json::Array list;

   for (const auto& [x, y] : places)
   {
      json::Array one;
      one.add(x);
      one.add(y);
      list.add(std::move(one));
   }

   return list;
}

/// The positions of each side.
std::vector<std::vector<int64_t>> sides_of(const json::Object& format)
{
   std::vector<std::vector<int64_t>> sides;
   const json::Array* given = format.array(kSides);

   for (size_t i = 0; given != nullptr && i < given->size(); i++)
   {
      const json::Array* side = (*given)[i].array();

      if (side == nullptr)
      {
         continue;
      }

      std::vector<int64_t>& positions = sides.emplace_back();

      for (const json::Value& position : *side)
      {
         if (position.integer() != nullptr)
         {
            positions.push_back(*position.integer());
         }
      }
   }

   return sides;
}

} // namespace

std::vector<std::string> names(const BattleProject& project)
{
   return battle_edits::names(project.data_of(kKey), kKey);
}

std::vector<FormatRow> rows(const BattleProject& project)
{
   std::vector<FormatRow> found;

   for (const json::Object* one : project.data_of(kKey).objects(kKey))
   {
      FormatRow row = {count_of(found), one->text_or(kName, ""), sides_of(*one),
                       text_in(*one, kRange).value_or(compiler::format_ranges()[0]), places_in(one->get(kLayout)), {},
                       one->array(kStands) != nullptr, std::nullopt,
                       text_in(*one, kFainted).value_or(compiler::on_target_fainted()[0]),
                       problem_with(project, *one)};

      if (row.has_stands)
      {
         row.stands = places_in(one->get(kStands));
      }
      else
      {
         for (const std::vector<int64_t>& side : row.sides)
         {
            bool is_placed = !side.empty() && side[0] >= 0 && side[0] < count_of(row.layout);
            row.stands.push_back(is_placed ? at(row.layout, static_cast<int>(side[0])) : ScreenPlace(0, 0));
         }
      }

      if (const int64_t* most = one->get(kPartyMax).integer())
      {
         row.party_max = *most;
      }

      found.push_back(std::move(row));
   }

   return found;
}

std::string add(const BattleProject& project, const std::string& name, const std::optional<std::string>& copy_of,
                std::optional<int> at)
{
   std::string used = battle_entries::add(project, kKey, {name, copy_of});

   if (at)
   {
      json::Array& list = *project.live(kKey).edit_array(kKey);
      json::Value made = list[list.size() - 1];
      list.remove_at(list.size() - 1);
      insert_entry(list, std::move(made), at);
   }

   return used;
}

void remove(const BattleProject& project, const std::string& name)
{
   if (count_of(names(project)) <= 1)
   {
      deny("battles need a format");
   }

   battle_entries::remove(project, kKey, name);
}

void set_sides(const BattleProject& project, const std::string& name, const std::vector<int>& counts)
{
   bool is_small = std::ranges::any_of(counts, [](int one) { return one < 1; });

   if (count_of(counts) < compiler::kMinSides || count_of(counts) > compiler::kMaxSides || is_small ||
       std::accumulate(counts.begin(), counts.end(), 0) > compiler::kMaxPositions)
   {
      deny(compiler::kMinSides, "-", compiler::kMaxSides, " sides of one position or more, at most ",
           compiler::kMaxPositions, " positions in all");
   }

   change_kept(project, name, [&](json::Object& one)
   {
      std::vector<ScreenPlace> layout = places_in(one.get(kLayout));

      if (layout.empty())
      {
         layout.emplace_back(0, 0);
      }

      // New positions and sides start where the last known position is.
      auto place_at = [&](int position) { return at(layout, std::min(position, count_of(layout) - 1)); };
      json::Array sides;
      std::vector<ScreenPlace> places;
      std::vector<ScreenPlace> first;

      for (int count : counts)
      {
         json::Array side;
         first.push_back(place_at(count_of(places)));

         for (int i = 0; i < count; i++)
         {
            int position = count_of(places);
            side.add(position);
            places.push_back(place_at(position));
         }

         sides.add(std::move(side));
      }

      one.set(kSides, std::move(sides));
      one.set(kLayout, written(places));

      if (one.array(kStands) != nullptr)
      {
         std::vector<ScreenPlace> stands = places_in(one.get(kStands));

         for (size_t side = 0; side < std::min(first.size(), stands.size()); side++)
         {
            first[side] = stands[side];
         }

         one.set(kStands, written(first));
      }
   });
}

void set_place(const BattleProject& project, const std::string& name, const std::string& what, int index,
               const ScreenPlace& place)
{
   asked::choice(what, {kLayout, kStands}, "places");

   for (int64_t one : {place.first, place.second})
   {
      if (one < 0 || one > battles::kU8Max)
      {
         deny("screen coordinates are 0-", battles::kU8Max, ", got ", one);
      }
   }

   std::vector<FormatRow> all = rows(project);
   auto row = std::ranges::find(all, name, &FormatRow::name);

   if (row == all.end())
   {
      deny("no format ", json::repr(name));
   }

   std::vector<ScreenPlace> places = what == kLayout ? row->layout : row->stands;

   if (index < 0 || index >= count_of(places))
   {
      deny("no ", what == kLayout ? "position" : "side", " ", index, " (0-", count_of(places) - 1, ")");
   }

   places[static_cast<size_t>(index)] = place;
   change_kept(project, name, [&](json::Object& one) { one.set(what, written(places)); });
}

void clear_stands(const BattleProject& project, const std::string& name)
{
   battle_entries::entry(project, kKey, name);
   battle_entries::edit_entry(project, kKey, name).remove(kStands);
}

void set(const BattleProject& project, const std::string& name, const std::string& key, const json::Value& value)
{
   if (!value.is_null() && (key == kRange || key == kFainted))
   {
      const std::vector<std::string>& words = key == kRange ? compiler::format_ranges()
                                                            : compiler::on_target_fainted();

      if (value.text() == nullptr || !contains(words, *value.text()))
      {
         deny(key, ": one of ", join(words, ", "), ", got ", json::repr(value));
      }
   }

   if (!value.is_null() && key == kPartyMax)
   {
      int64_t most = record::party_size(project);
      const int64_t* number = value.integer();

      if (number == nullptr || *number < 1 || *number > most)
      {
         deny(kPartyMax, ": 1 to the party size ", most, ", got ", json::repr(value));
      }
   }

   change_kept(project, name, [&](json::Object& one) { put(one, key, value); });
}

} // namespace formats
} // namespace jasper::battle_edits
