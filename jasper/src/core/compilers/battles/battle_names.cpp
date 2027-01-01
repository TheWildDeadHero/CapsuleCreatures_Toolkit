/// @file
/// See battle_names.h.
#include "compilers/battles/battle_names.h"

namespace jasper::battles
{

BattleNames::BattleNames(std::vector<std::string> messages) : messages_(std::move(messages))
{
}

const std::vector<std::string>& BattleNames::messages() const
{
   return messages_;
}

std::vector<std::string> BattleNames::operator[](const std::string& key) const
{
   auto found = lists_.find(key);
   return found != lists_.end() ? found->second.texts() : std::vector<std::string>();
}

void BattleNames::set(const std::string& key, const std::vector<std::string>& names)
{
   lists_[key] = json::Array::of(names);
}

bool BattleNames::has(const std::string& key) const
{
   return lists_.contains(key);
}

void BattleNames::set_slots(const std::string& key,
                            const std::vector<std::pair<std::string, std::optional<int>>>& slots)
{
   json::Array& list = lists_[key];
   list = {};

   for (const auto& [name, input] : slots)
   {
      list.add(json::Object{{"name", name}, {"input", input ? json::Value(*input) : json::Value()}});
   }
}

json::Object BattleNames::point_lists(const std::vector<std::string>& stages) const
{
   return chosen({"types", "categories", "statuses", "weathers", "moves", "items", "passives", "species", "stats",
                  "move_flags", "volatiles", "side_conditions", "field_conditions", "tags", "species_fields"},
                 stages);
}

json::Object BattleNames::chosen(const std::vector<std::string>& keys, const std::vector<std::string>& stages) const
{
   json::Object found;

   for (const std::string& key : keys)
   {
      auto list = lists_.find(key);
      found.set(key, list != lists_.end() ? list->second : json::Array());
   }

   found.set("stages", json::Array::of(stages));
   return found;
}

} // namespace jasper::battles
