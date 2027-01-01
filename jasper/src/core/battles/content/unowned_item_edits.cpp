/// @file
/// See unowned_item_edits.h.
#include "battles/content/unowned_item_edits.h"

#include "battles/battle_entries.h"
#include "battles/battle_kinds.h"
#include "battles/structure/guarded.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/unowned_items.h"
#include "text.h"

namespace jasper::battle_edits::unowned_item_edits
{

namespace
{

using battle_kinds::kSpecies;
using battles::UnownedItem;
using battles::UnownedItems;

constexpr const char* kKey = UnownedItems::kKey;
constexpr const char* kRoll = UnownedItems::kRollKey;
constexpr const char* kOutOf = "out_of";
constexpr const char* kEmpty = "empty";

Fraction chance_of(const json::Value& value)
{
   try
   {
      battles::Odds odds = battles::odds(value, kChance);
      return Fraction::of(odds.number, odds.of);
   }
   catch (const ManifestError& error)
   {
      throw DocumentError(error.what());
   }
}

std::optional<UnownedItems> table(const BattleProject& project)
{
   try
   {
      return UnownedItems::read(project.merged(), "battle", "battle");
   }
   catch (const ManifestError&)
   {
      return std::nullopt;
   }
}

/// Where an item is in a species' list, or -1.
int place_in(const json::Object& species, const std::string& item)
{
   const json::Array* list = species.array(kKey);
   return list == nullptr ? -1 : place_of_first(*list, [&](const json::Value& row)
   {
      return row.object() != nullptr && row.object()->get(kItem).is(item);
   });
}

json::Object& edit_species(const BattleProject& project, const std::string& species)
{
   return battle_entries::edit_entry(project, kSpecies, species);
}

struct Part
{
   std::string name;
   int share;
   std::string odds;
};

/// What each outcome of a species' draw gives.
std::string outcomes(const UnownedItems& found, const std::vector<UnownedItem>& rows,
                     const std::vector<std::string>& items)
{
   int empty = found.out_of;
   std::vector<Part> parts;

   for (const UnownedItem& row : rows)
   {
      empty -= row.share;
      parts.push_back({at(items, row.item - 1), row.share,
                       " (" + Fraction::of(row.share, found.out_of).percent_text() + ")"});
   }

   if (rows.size() == 1 && empty == 0)
   {
      return message("holds ", parts[0].name, " without a draw (its whole share)");
   }

   parts.insert(found.empty_first ? parts.begin() : parts.end(), {"nothing", empty, ""});
   std::vector<std::string> lines;
   int from = 0;

   for (const Part& part : parts)
   {
      if (part.share > 0)
      {
         lines.push_back(message(from, "-", from + part.share - 1, " ", part.name, part.odds));
         from += part.share;
      }
   }

   return join(lines, ", ");
}

} // namespace

// -- Reading ----------------------------------------------------------------------------------------------------------

std::string chance_text(const json::Value& value)
{
   try
   {
      return chance_of(value).percent_text();
   }
   catch (const DocumentError&)
   {
      return battles::shown(value);
   }
}

std::vector<const json::Object*> of(const BattleProject& project, const std::string& species)
{
   return battle_entries::entry(project, kSpecies, species).objects(kKey);
}

std::string describe(const BattleProject& project, const std::string& species)
{
   return names_joined(of(project, species), [](const json::Object* one)
   {
      return battles::shown(one->get(kItem)) + " " + chance_text(one->get(kChance));
   });
}

std::pair<std::optional<int64_t>, std::string> roll(const BattleProject& project)
{
   const json::Object* given = project.data_of(kRoll).child(kRoll);
   const std::string& usual = UnownedItems::empty_places()[0];

   if (given == nullptr)
   {
      return {std::nullopt, usual};
   }

   const int64_t* out_of = given->get(kOutOf).integer();
   return {out_of != nullptr ? std::optional(*out_of) : std::nullopt, text_in(*given, kEmpty).value_or(usual)};
}

std::string draw_text(const BattleProject& project)
{
   std::optional<UnownedItems> found = table(project);
   return found ? message("a draw of ", found->out_of, ", nothing ", found->empty_first ? "first" : "last") : "";
}

std::optional<int64_t> draw_size(const BattleProject& project)
{
   std::optional<UnownedItems> found = table(project);
   return found ? std::optional<int64_t>(found->out_of) : std::nullopt;
}

std::vector<std::string> draw_lines(const BattleProject& project)
{
   std::optional<UnownedItems> found = table(project);

   if (!found)
   {
      return {"No species lists unowned held items (Content > Species: Unowned items), so a battle draws nothing; the "
              "layout waits for them."};
   }

   std::vector<std::string> items = project.names(battle_kinds::kItems);
   std::string source = roll(project).first ? "given" : "the least common multiple of the chances";
   std::vector<std::string> lines = {
      message("At a battle's start, each unowned battler holding nothing draws once: 0 to ", found->out_of - 1, " (",
              found->out_of, " outcomes, ", source, "); the share of no item lies ",
              found->empty_first ? "before" : "after", " the items' shares.")};

   for (const auto& [species, rows] : found->by_species)
   {
      lines.push_back(species + ": " + outcomes(*found, rows, items));
   }

   return lines;
}

// -- Changes ----------------------------------------------------------------------------------------------------------

void set(const BattleProject& project, const std::string& species, const std::string& item, const json::Value& chance)
{
   if (!contains(project.names(battle_kinds::kItems), item))
   {
      deny("no item ", json::repr(item));
   }

   if (chance_of(chance).n == 0)
   {
      deny("a chance above 0 (remove the item instead)");
   }

   const json::Object& one = battle_entries::entry(project, kSpecies, species);
   int place = place_in(one, item);

   if (place < 0 && count_of(one.objects(kKey)) >= UnownedItems::kMaxItems)
   {
      deny(species, " lists ", UnownedItems::kMaxItems, " items already (the most)");
   }

   if (place >= 0 && (*one.array(kKey))[static_cast<size_t>(place)].object()->get(kChance) == chance)
   {
      return;
   }

   guarded(project, [&]
   {
      json::Array& list = edit_species(project, species).array_or_new(kKey);

      if (place < 0)
      {
         list.add(json::Object{{kItem, item}, {kChance, chance}});
      }
      else
      {
         edit_object_at(list, place)->set(kChance, chance);
      }
   });
}

void remove(const BattleProject& project, const std::string& species, const std::string& item)
{
   int place = place_in(battle_entries::entry(project, kSpecies, species), item);

   if (place < 0)
   {
      return;
   }

   guarded(project, [&]
   {
      json::Object& one = edit_species(project, species);
      json::Array& list = *one.edit_array(kKey);
      list.remove_at(static_cast<size_t>(place));

      if (list.empty())
      {
         one.remove(kKey);
      }
   });
}

void move(const BattleProject& project, const std::string& species, const std::string& item, int by)
{
   int place = place_in(battle_entries::entry(project, kSpecies, species), item);

   if (place >= 0)
   {
      move_entry(*edit_species(project, species).edit_array(kKey), place, by);
   }
}

void set_roll(const BattleProject& project, std::optional<int64_t> out_of, const std::string& empty)
{
   const std::vector<std::string>& places = UnownedItems::empty_places();

   if (!contains(places, empty))
   {
      deny("empty: one of ", join(places, ", "), ", got ", json::repr(empty));
   }

   if (roll(project) == std::pair(out_of, empty))
   {
      return;
   }

   guarded(project, [&]
   {
      json::Object section;
      put(section, kOutOf, out_of);
      put(section, kEmpty, empty == places[0] ? json::Value() : json::Value(empty));
      put(project.live(kRoll), kRoll, section.empty() ? json::Value() : json::Value(std::move(section)));
   });
}

} // namespace jasper::battle_edits::unowned_item_edits
