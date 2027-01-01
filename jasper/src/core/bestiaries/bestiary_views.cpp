/// @file
/// See bestiary_views.h.
#include "bestiaries/bestiary_views.h"

#include <algorithm>

#include "collections.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::bestiary_views
{

namespace
{

/// A tier, or nothing for a habitat without tiers.
using Tiers = OrderedMap<std::optional<int>>;

/// The names whose bits are set.
std::vector<std::string> chosen(const std::vector<std::string>& names, uint32_t mask)
{
   std::vector<std::string> found;

   for (int bit = 0; bit < count_of(names); bit++)
   {
      if ((mask & uint32_t{1} << bit) != 0)
      {
         found.push_back(at(names, bit));
      }
   }

   return found;
}

/// The counters by the numbers of their parameters.
bestiaries::Counters numbered(const bestiaries::Compiled& result, const CounterValues& counters)
{
   std::vector<std::string> known = mapped(result.parameters, &bestiaries::Parameter::name);
   std::vector<std::string> unknown;
   bestiaries::Counters values;

   for (const auto& [name, value] : counters)
   {
      int place = index_of(known, name);

      if (place < 0)
      {
         unknown.push_back(json::repr(name));
         continue;
      }

      values[place] = value;
   }

   if (!unknown.empty())
   {
      throw DocumentError(message("no parameter ", join(unknown, ", ")));
   }

   return values;
}

/// The most common tier of an entry in each area it lives in.
Tiers area_tiers(const Bestiary& bestiary, const std::string& key)
{
   std::shared_ptr<const bestiaries::Compiled> result = bestiary.compiled().value;
   Tiers tiers;

   if (result == nullptr || !result->habitat)
   {
      return tiers;
   }

   for (const bestiaries::HabitatPlace& place : at(result->habitat->entries, result->position(key)).places)
   {
      tiers.set(at(result->areas, place.area).name,
                place.tiers.empty() ? std::nullopt : std::optional(std::ranges::min(place.tiers)));
   }

   return tiers;
}

} // namespace

const std::vector<std::string>& dex_states()
{
   static const std::vector<std::string> kStates = {kUnseen, bestiaries::kSeen, bestiaries::kCaught};
   return kStates;
}

std::optional<HabitatView> habitat(const Bestiary& bestiary, const std::string& key)
{
   std::shared_ptr<const bestiaries::Compiled> result = bestiary.compiled().value;

   if (result == nullptr || !result->habitat)
   {
      return std::nullopt;
   }

   const bestiaries::Habitat& all = *result->habitat;
   const bestiaries::EntryHabitat& found = at(all.entries, result->position(key));
   auto area_name = [&](int area) { return at(result->areas, area).name; };
   auto rows = [&](const std::vector<bestiaries::HabitatPlace>& places)
   {
      return mapped(places, [&](const bestiaries::HabitatPlace& place)
      {
         return HabitatRow{area_name(place.area), chosen(all.methods, place.methods),
                           chosen(all.conditions, place.conditions),
                           mapped(place.tiers, [&](int tier) { return at(all.tiers, tier); }), place.shares};
      });
   };
   HabitatView view = {.computed = rows(found.computed), .areas = rows(found.places), .added = {}, .removed = {},
                       .is_hidden = found.is_hidden()};

   if (found.changes)
   {
      view.added = mapped(found.changes->added, area_name);
      view.removed = mapped(found.changes->removed, area_name);
   }

   return view;
}

std::vector<HabitatLevel> habitat_levels(const Bestiary& bestiary, const std::string& key)
{
   std::optional<HabitatView> view = habitat(bestiary, key);
   std::shared_ptr<const bestiaries::Compiled> result = bestiary.compiled().value;

   if (!view || !result->places)
   {
      return {};
   }

   std::vector<std::string> lived_in =
      view->is_hidden ? std::vector<std::string>() : mapped(view->areas, &HabitatRow::area);

   return mapped(result->places->levels, [&](const WorldTree::Place& level)
   {
      std::vector<std::string> inside;

      for (size_t i = 0; i < result->areas.size(); i++)
      {
         const std::optional<WorldTree::Place>& place = result->places->areas[i];

         if (place && place->is_in(level))
         {
            inside.push_back(result->areas[i].name);
         }
      }

      bool is_lived_in = std::ranges::any_of(inside, [&](const std::string& one) { return contains(lived_in, one); });
      return HabitatLevel{level.kind, level.name, is_lived_in, std::move(inside)};
   });
}

OrderedMap<std::string> area_places(const Bestiary& bestiary)
{
   std::shared_ptr<const bestiaries::Compiled> result = bestiary.compiled().value;
   OrderedMap<std::string> found;

   for (size_t i = 0; result != nullptr && result->places && i < result->areas.size(); i++)
   {
      if (const std::optional<WorldTree::Place>& place = result->places->areas[i])
      {
         found.set(result->areas[i].name, place->label());
      }
   }

   return found;
}

OrderedMap<std::optional<int>> map_tiers(const Bestiary& bestiary, const std::string& key)
{
   Tiers of_areas = area_tiers(bestiary, key);
   Tiers tiers;

   for (const json::Object* area : bestiary.areas())
   {
      const std::optional<int>* tier = of_areas.find(area->text_or(bestiaries::kName, ""));

      for (const std::string& map : tier != nullptr ? maps_of(*area) : std::vector<std::string>())
      {
         const std::optional<int>* known = tiers.find(map);
         bool is_better = known == nullptr || !*known || (*tier && **tier < **known);
         tiers.set(map, is_better ? *tier : *known);
      }
   }

   return tiers;
}

std::optional<std::vector<bestiaries::EntryItem>> held_items(const Bestiary& bestiary, const std::string& key)
{
   std::shared_ptr<const bestiaries::Compiled> result = bestiary.compiled().value;
   return result != nullptr && result->held_items
             ? std::optional(at(result->held_items->entries, result->position(key))) : std::nullopt;
}

int held_item_outcomes(const Bestiary& bestiary)
{
   std::shared_ptr<const bestiaries::Compiled> result = bestiary.compiled().value;
   return result != nullptr && result->held_items ? result->held_items->out_of : 1;
}

std::vector<std::pair<std::string, bool>> reveal_preview(const Bestiary& bestiary, const std::string& state,
                                                         const CounterValues& counters,
                                                         const std::optional<std::string>& key)
{
   if (!contains(dex_states(), state))
   {
      throw DocumentError(message("unknown dex state ", json::repr(state), " (one of ", join(dex_states(), ", "), ")"));
   }

   std::shared_ptr<const bestiaries::Compiled> result = bestiary.compiled().value;

   if (result == nullptr)
   {
      return {};
   }

   bestiaries::EntryProgress progress = {.is_seen = state != kUnseen, .is_caught = state == bestiaries::kCaught,
                                         .counters = numbered(*result, counters)};

   if (result->research)
   {
      int entry = key ? result->position(*key) : -1;
      progress.research_level = result->research->level(result->research->points(entry, progress.counters));
   }

   std::vector<std::pair<std::string, bool>> shown;
   auto add = [&](const std::string& name, int subject)
   {
      shown.emplace_back(name, !result->reveal || result->reveal->shows(subject, progress));
   };

   for (int i = 0; i < count_of(result->parameters); i++)
   {
      add(at(result->parameters, i).name, i);
   }

   for (int i = 0; i < count_of(result->functions); i++)
   {
      if (at(result->functions, i).kind != bestiaries::kReveal)
      {
         add(at(result->functions, i).name, bestiaries::kFunctionSubject + i);
      }
   }

   return shown;
}

std::optional<ResearchView> research_preview(const Bestiary& bestiary, const std::string& key,
                                             const CounterValues& counters)
{
   std::shared_ptr<const bestiaries::Compiled> result = bestiary.compiled().value;

   if (result == nullptr || !result->research)
   {
      return std::nullopt;
   }

   const bestiaries::Research& research = *result->research;
   int entry = result->position(key);
   bestiaries::Counters values = numbered(*result, counters);
   ResearchView view = {.tasks = {}, .points = research.points(entry, values), .level = 0,
                        .levels = count_of(research.levels)};
   view.level = research.level(view.points);

   for (const bestiaries::ResearchTask& task : research.tasks)
   {
      if (!task.is_for(entry))
      {
         continue;
      }

      int reached = task.reached(entry, values);
      int64_t points = 0;

      for (int step = 0; step < reached; step++)
      {
         points += at(task.steps, step).points;
      }

      view.tasks.push_back({task.name, task.counter_name, bestiaries::count_in(values, task.counter), reached,
                            count_of(task.steps), points});
   }

   return view;
}

} // namespace jasper::bestiary_views
