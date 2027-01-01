/// @file
/// See effect_catalog.h.
#include "compilers/effects/effect_catalog.h"

#include <algorithm>

#include "collections.h"
#include "compilers/effects/effect_error.h"
#include "compilers/effects/effect_hooks.h"
#include "compilers/effects/effect_limits.h"
#include "compilers/effects/effect_tree.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::effects
{

namespace
{

/// The name of an entry, which is a text or an object with a name.
const std::string& name_in(const json::Value& entry)
{
   return entry.text() != nullptr ? *entry.text() : text_of(*entry.object(), "name");
}

} // namespace

const std::vector<std::string>& Catalog::lists()
{
   static const std::vector<std::string> names =
   {
      "types", "categories", "statuses", "volatiles", "weathers", "side_conditions", "field_conditions", "moves",
      "items", "passives", "species", "stats", "stages", "move_flags", "tags", "texts", "messages", "cues", "roles",
      "species_fields", "move_fields", "points", "resources", "delayed_hits", "forms", "field_effects", "step_effects",
      "combine_methods", "combine_slots", "combine_items", "encounter_methods", "map_kinds", "battle_kinds",
      "times_of_day",
   };
   return names;
}

Catalog::Catalog(const json::Object& structure)
{
   read_lists(structure);
   number_slots();

   for (const std::string& kind : hooks::condition_kinds())
   {
      read_conditions(kind);
   }

   read_points();
   read_roles();
}

void Catalog::read_lists(const json::Object& structure)
{
   for (const std::string& key : lists())
   {
      const json::Value& value = structure.get(key);

      if (value.is_null())
      {
         continue;
      }

      if (value.array() == nullptr)
      {
         throw EffectError(message("structure: ", key, " must be a list"));
      }

      std::map<std::string, int>& ids = ids_[key];
      int number = 0;

      for (const json::Value& entry : *value.array())
      {
         bool is_named =
            entry.text() != nullptr || (entry.object() != nullptr && entry.object()->text("name") != nullptr);

         if (!is_named)
         {
            throw EffectError(message("structure: every ", key, " entry is a name or an object with \"name\""));
         }

         ids[name_in(entry)] = number++;
      }

      entries_.emplace(key, *value.array());
   }
}

void Catalog::number_slots()
{
   for (const json::Object* one : all("volatiles").objects())
   {
      const std::string& name = text_of(*one, "name");

      if (is_truthy(*one, "counter"))
      {
         counters_.add(name, count_of(counters_));
      }

      if (is_truthy(*one, "word"))
      {
         words_.add(name, count_of(words_));
      }
   }

   if (count_of(counters_) > kMaxCounters || count_of(words_) > kMaxWords)
   {
      throw EffectError(message("structure: at most ", kMaxCounters, " volatile counters and ", kMaxWords, " words"));
   }
}

void Catalog::read_conditions(const std::string& kind)
{
   const std::string& key = hooks::owner_kinds().at(kind);
   auto is_outside = [](const json::Value& value, int highest)
   { return value.integer() == nullptr || *value.integer() < 0 || *value.integer() > highest; };

   for (const json::Object* entry : all(key).objects())
   {
      const std::string& name = text_of(*entry, "name");
      std::string place = message("structure: ", key, " ", json::repr(name));
      json::Value own = entry->get("texts", json::Object());

      if (own.object() == nullptr ||
          std::ranges::any_of(*own.object(), [&](const auto& text) { return is_outside(text.second, kMaxId16); }))
      {
         throw EffectError(place + ": texts must map names to text ids");
      }

      texts_.insert_or_assign({kind, name}, *own.object());

      if (const json::Value* turns = entry->find("turns"))
      {
         if (is_outside(*turns, kMaxId8))
         {
            throw EffectError(message(place, ": turns must be 0-", kMaxId8));
         }

         turns_[{key, name}] = *turns->integer();
      }
   }
}

void Catalog::read_points()
{
   if (!has_list("points"))
   {
      points_ = hooks::points();
      return;
   }

   std::map<std::string, Bounds> ranges;
   std::vector<std::string> names;

   for (const json::Value& entry : all("points"))
   {
      const json::Array* range = entry.object() != nullptr ? entry.object()->array("range") : nullptr;
      constexpr size_t kEnds = 2;
      bool has_range = range != nullptr && range->size() == kEnds && (*range)[0].integer() != nullptr &&
         (*range)[1].integer() != nullptr;
      names.push_back(name_in(entry));
      ranges[names.back()] = has_range ? Bounds{*(*range)[0].integer(), *(*range)[1].integer()} : Bounds{0, kMaxWord};
   }

   for (const std::string& name : names)
   {
      points_.add(name, ranges.at(name));
   }
}

void Catalog::read_roles()
{
   int number = 0;
   std::map<std::string, int> ids;
   std::vector<std::string> names;

   for (const json::Value& entry : all("roles"))
   {
      const json::Object* role = entry.object();
      names.push_back(name_in(entry));
      ids[names.back()] = role != nullptr ? static_cast<int>(role->integer("id", number)) : number;
      const json::Value* stored = role != nullptr ? role->find("stored") : nullptr;

      if (stored != nullptr && stored->flag() != nullptr && !*stored->flag())
      {
         unstored_roles_.push_back(names.back());
      }

      number++;
   }

   for (const std::string& name : names)
   {
      roles_.add(name, ids.at(name));
   }
}

const json::Array& Catalog::all(const std::string& key) const
{
   static const json::Array none;
   auto found = entries_.find(key);
   return found != entries_.end() ? found->second : none;
}

const OrderedMap<int>& Catalog::counters() const
{
   return counters_;
}

const OrderedMap<int>& Catalog::words() const
{
   return words_;
}

const OrderedMap<Bounds>& Catalog::points() const
{
   return points_;
}

const OrderedMap<int>& Catalog::roles() const
{
   return roles_;
}

bool Catalog::is_unstored(const std::string& role) const
{
   return contains(unstored_roles_, role);
}

bool Catalog::has_list(const std::string& key) const
{
   return ids_.contains(key);
}

std::optional<int> Catalog::find(const std::string& key, const std::string& name) const
{
   auto names = ids_.find(key);

   if (names == ids_.end())
   {
      return std::nullopt;
   }

   auto found = names->second.find(name);
   return found != names->second.end() ? std::optional(found->second) : std::nullopt;
}

std::vector<std::string> Catalog::names_of(const std::string& key) const
{
   return distinct(mapped(all(key), name_in));
}

OrderedMap<std::optional<int>> Catalog::slots_of(const std::string& key) const
{
   OrderedMap<std::optional<int>> slots;

   for (const json::Object* entry : all(key).objects())
   {
      const int64_t* input = entry->get("input").integer();
      slots.add(text_of(*entry, "name"), input != nullptr ? std::optional(static_cast<int>(*input)) : std::nullopt);
   }

   return slots;
}

std::optional<int> Catalog::own_text(const std::string& kind, const std::string& owner, const std::string& name) const
{
   auto own = texts_.find({kind, owner});
   const int64_t* id = own != texts_.end() ? own->second.get(name).integer() : nullptr;
   return id != nullptr ? std::optional(static_cast<int>(*id)) : std::nullopt;
}

int64_t Catalog::turns_of(const std::string& list, const std::string& name) const
{
   auto found = turns_.find({list, name});
   return found != turns_.end() ? found->second : 0;
}

} // namespace jasper::effects
