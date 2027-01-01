/// @file
/// See scenario_files.h.
#include "battles/bench/scenario_files.h"

#include <algorithm>

#include "documents/document.h"
#include "files.h"
#include "pages/project_manifest.h"
#include "text.h"

namespace jasper::battle_edits::scenario_files
{

namespace
{

constexpr const char* kMemberSlot = "passive_slot";
constexpr const char* kParties = "parties";
constexpr const char* kMembers = "members";
constexpr const char* kPokes = "pokes";
constexpr const char* kResources = "resources";
constexpr const char* kVolatiles = "volatiles";
constexpr const char* kMoves = "moves";

/// The keys of a member that name one entry, each with its list.
const std::vector<std::pair<std::string, std::string>> kMemberKeys = {
   {"species", "species"}, {"trait", "traits"}, {"item", "items"}, {"status", "statuses"},
};

/// A way from a scenario's top to a value: a key, or a place in a list.
struct Step
{
   std::string key;
   size_t place = 0;
   bool is_place = false;
};

using Steps = std::vector<Step>;

json::Value* value_at(json::Object& scenario, const Steps& steps)
{
   json::Value* value = scenario.edit(steps[0].key);

   for (size_t i = 1; value != nullptr && i < steps.size(); i++)
   {
      value = steps[i].is_place ? &value->edit_array()->edit(steps[i].place) : value->edit_object()->edit(steps[i].key);
   }

   return value;
}

/// Collects the names of a scenario, with the way to each.
class NameReader
{
public:
   std::vector<ScenarioName> found;

   void value(const json::Object* holder, const Steps& way, const std::string& key, const std::string& list,
              const std::string& where)
   {
      if (holder != nullptr && holder->text(key) != nullptr)
      {
         add(*holder->text(key), list, where, with(way, {key}));
      }
   }

   void values(const json::Object* holder, const Steps& way, const std::string& key, const std::string& list,
               const std::string& where)
   {
      const json::Array* given = holder != nullptr ? holder->array(key) : nullptr;

      for (size_t i = 0; given != nullptr && i < given->size(); i++)
      {
         if ((*given)[i].text() != nullptr)
         {
            add(*(*given)[i].text(), list, message(where, "[", i, "]"), with(with(way, {key}), {"", i, true}));
         }
      }
   }

   void keys(const json::Object* holder, const Steps& way, const std::string& key, const std::string& list,
             const std::string& where)
   {
      const json::Object* given = holder != nullptr ? holder->child(key) : nullptr;

      for (const std::string& name : given != nullptr ? given->keys() : std::vector<std::string>())
      {
         found.push_back({message(where, ".", key, ".", name), list, name,
                          [name, steps = with(way, {key})](json::Object& scenario, const std::string& other)
                          {
                             rename_key(*value_at(scenario, steps)->edit_object(), name, other);
                          }});
      }
   }

   static Steps with(Steps way, const Step& more)
   {
      way.push_back(more);
      return way;
   }

private:
   void add(const std::string& name, const std::string& list, const std::string& where, Steps steps)
   {
      found.push_back({where, list, name, [steps = std::move(steps)](json::Object& scenario, const std::string& other)
      {
         *value_at(scenario, steps) = other;
      }});
   }
};

const json::Array& list_in(const json::Object* holder, const std::string& key)
{
   static const json::Array kNothing;
   const json::Array* list = holder != nullptr ? holder->array(key) : nullptr;
   return list != nullptr ? *list : kNothing;
}

std::optional<json::Object> read(const std::filesystem::path& path)
{
   try
   {
      json::Value value = json::parse(read_text_file(path));
      return value.object() != nullptr ? std::optional(*value.object()) : std::nullopt;
   }
   catch (const std::exception&)
   {
      return std::nullopt;
   }
}

std::optional<json::Object> data_at(const BattleProject& project, const std::filesystem::path& path)
{
   const std::shared_ptr<Document>* opened = project.scenarios().find(path.string());
   return opened != nullptr ? std::optional((*opened)->data()) : read(path);
}

std::vector<std::filesystem::path> every_path(const BattleProject& project)
{
   std::vector<std::filesystem::path> found;

   for (const std::filesystem::path& path : all(project))
   {
      found.push_back(real_path(path));
   }

   for (const auto& [path, document] : project.scenarios())
   {
      if (std::ranges::find(found, std::filesystem::path(path)) == found.end())
      {
         found.emplace_back(path);
      }
   }

   return found;
}

/// Edits the scenarios for which a question is true.
void change(const BattleProject& project, const std::function<bool(const json::Object&)>& is_wanted,
            const std::string& label, const std::function<void(json::Object&, const std::string&)>& edit)
{
   for (const std::filesystem::path& path : every_path(project))
   {
      std::optional<json::Object> data = data_at(project, path);

      if (data && is_wanted(*data))
      {
         std::shared_ptr<Document> document = open(project, path);
         document->edit(label, [&] { edit(document->edit_data(), relative(project, path)); });
      }
   }
}

std::vector<const json::Object*> members(const json::Object& scenario)
{
   std::vector<const json::Object*> found;

   for (const json::Object* party : scenario.objects(kParties))
   {
      for (const json::Object* member : party->objects(kMembers))
      {
         found.push_back(member);
      }
   }

   return found;
}

std::vector<json::Object*> edit_members(json::Object& scenario)
{
   std::vector<json::Object*> found;

   for (json::Object* party : edit_objects(scenario, kParties))
   {
      for (json::Object* member : edit_objects(*party, kMembers))
      {
         found.push_back(member);
      }
   }

   return found;
}

bool has_old_keys_in(const json::Object& scenario)
{
   return std::ranges::any_of(scenario.objects(kPokes), [](const json::Object* poke)
   {
      return std::ranges::any_of(retired_poke_keys(), [&](const auto& one) { return poke->contains(one.first); });
   });
}

} // namespace

const std::vector<std::pair<std::string, std::string>>& retired_poke_keys()
{
   static const std::vector<std::pair<std::string, std::string>> kKeys = {
      {"status_turns", "status_counter"}, {"escalation", "status_aux"},
   };
   return kKeys;
}

const std::vector<std::pair<std::string, std::string>>& lists()
{
   static const std::vector<std::pair<std::string, std::string>> kLists = {
      {"formats", "format"}, {"weathers", "weather"}, {kParties, "party"}, {"species", "species"},
      {kMoves, "move"}, {"traits", "trait"}, {"items", "item"}, {"statuses", "status"}, {kResources, "resource"},
      {kVolatiles, "volatile"}, {"stages", "stage"}, {"ai_profiles", "AI profile"},
   };
   return kLists;
}

std::filesystem::path game_folder(const BattleProject& project)
{
   std::optional<std::filesystem::path> found = project_manifest::find(project.battle().path());
   return found ? found->parent_path().parent_path() : project.battle().path().parent_path();
}

std::filesystem::path folder(const BattleProject& project)
{
   return game_folder(project) / kFolder;
}

std::string relative(const BattleProject& project, const std::filesystem::path& path)
{
   std::string found = relative_path(path, game_folder(project));
   return found.starts_with("..") || std::filesystem::path(found).is_absolute() ? real_path(path).string() : found;
}

std::vector<std::filesystem::path> all(const BattleProject& project)
{
   std::filesystem::path from = folder(project);
   std::vector<std::filesystem::path> found;
   std::error_code problem;

   for (const auto& entry : std::filesystem::directory_iterator(from, problem))
   {
      std::string name = entry.path().filename().string();

      if (name.ends_with(kSuffix) && entry.is_regular_file(problem))
      {
         // What can't be read is listed too, so its problem shows when it is opened.
         std::optional<json::Object> data = read(entry.path());

         if (!data || data->get("schema").is(kSchema))
         {
            found.push_back(entry.path());
         }
      }
   }

   std::ranges::sort(found);
   return found;
}

std::shared_ptr<Document> open(const BattleProject& project, const std::filesystem::path& path)
{
   return project.scenario(path, &Document::open_keeping_layout);
}

std::vector<ScenarioName> names_in(const json::Object& scenario)
{
   NameReader reader;
   reader.value(&scenario, {}, "format", "formats", "format");
   reader.value(scenario.child("field"), {{"field"}}, "weather", "weathers", "field.weather");
   const json::Array& parties = list_in(&scenario, kParties);

   for (size_t i = 0; i < parties.size(); i++)
   {
      const json::Object* party = parties[i].object();
      std::string where = message(kParties, "[", i, "]");
      Steps way = {{kParties}, {"", i, true}};
      reader.value(party, way, "data", kParties, where + ".data");
      reader.value(party, way, "ai", "ai_profiles", where + ".ai");
      const json::Array& given = list_in(party, kMembers);

      for (size_t m = 0; m < given.size(); m++)
      {
         const json::Object* member = given[m].object();
         std::string place = message(where, ".", kMembers, "[", m, "]");
         Steps to = NameReader::with(NameReader::with(way, {kMembers}), {"", m, true});

         for (const auto& [key, list] : kMemberKeys)
         {
            reader.value(member, to, key, list, place + "." + key);
         }

         reader.values(member, to, kMoves, kMoves, place + "." + kMoves);
         reader.keys(member, to, kResources, kResources, place);
      }
   }

   const json::Array& pokes = list_in(&scenario, kPokes);

   for (size_t i = 0; i < pokes.size(); i++)
   {
      const json::Object* poke = pokes[i].object();
      std::string where = message(kPokes, "[", i, "]");
      Steps way = {{kPokes}, {"", i, true}};
      reader.value(poke, way, "status", "statuses", where + ".status");
      reader.value(poke, way, "item", "items", where + ".item");
      reader.values(poke, way, kVolatiles, kVolatiles, where + "." + kVolatiles);
      reader.keys(poke, way, "counters", kVolatiles, where);
      reader.keys(poke, way, "stages", "stages", where);
      reader.keys(poke, way, kResources, kResources, where);
   }

   const json::Array& choices = list_in(&scenario, "choices");

   for (size_t i = 0; i < choices.size(); i++)
   {
      Steps way = {{"choices"}, {"", i, true}};
      const json::Array* picks = choices[i].array();

      if (picks == nullptr)
      {
         reader.value(choices[i].object(), way, "move", kMoves, message("choices[", i, "].move"));
      }

      for (size_t j = 0; picks != nullptr && j < picks->size(); j++)
      {
         reader.value((*picks)[j].object(), NameReader::with(way, {"", j, true}), "move", kMoves,
                      message("choices[", i, "][", j, "].move"));
      }
   }

   return std::move(reader.found);
}

std::vector<std::string> follow(const BattleProject& project, const std::string& list, const std::string& old,
                                const std::string& name, const std::string& label)
{
   bool is_listed = std::ranges::any_of(lists(), [&](const auto& one) { return one.first == list; });
   std::vector<std::string> found;

   if (!is_listed || old == name)
   {
      return found;
   }

   auto is_it = [&](const ScenarioName& one) { return one.list == list && one.name == old; };
   change(project, [&](const json::Object& data) { return std::ranges::any_of(names_in(data), is_it); }, label,
          [&](json::Object& data, const std::string& where)
   {
      for (const ScenarioName& one : names_in(data))
      {
         if (is_it(one))
         {
            one.put(data, name);
            found.push_back(where + ": " + one.where);
         }
      }
   });
   return found;
}

std::vector<std::string> follow_slots(const BattleProject& project, const std::function<std::optional<int>(int)>& moved,
                                      const std::string& label)
{
   auto is_moved = [&](const json::Object& member)
   {
      const int64_t* slot = member.get(kMemberSlot).integer();
      return slot != nullptr && moved(static_cast<int>(*slot)) != static_cast<int>(*slot);
   };
   std::vector<std::string> found;
   change(project, [&](const json::Object& data)
   {
      return std::ranges::any_of(members(data), [&](const json::Object* member) { return is_moved(*member); });
   }, label, [&](json::Object& data, const std::string& where)
   {
      std::vector<json::Object*> all = edit_members(data);

      for (size_t i = 0; i < all.size(); i++)
      {
         if (is_moved(*all[i]))
         {
            put(*all[i], kMemberSlot, moved(static_cast<int>(*all[i]->get(kMemberSlot).integer())));
            found.push_back(message(where, ": member ", i));
         }
      }
   });
   return found;
}

bool has_old_keys(const BattleProject& project)
{
   return std::ranges::any_of(every_path(project), [&](const std::filesystem::path& path)
   {
      std::optional<json::Object> data = data_at(project, path);
      return data && has_old_keys_in(*data);
   });
}

std::vector<std::string> migrate(const BattleProject& project)
{
   const std::string label = "Migrate bench scenarios";
   std::vector<std::string> found;
   EditGroup::run([&]
   {
      change(project, has_old_keys_in, label, [&](json::Object& data, const std::string& where)
      {
         std::vector<json::Object*> pokes = edit_objects(data, kPokes);

         for (size_t i = 0; i < pokes.size(); i++)
         {
            for (const auto& [old, now] : retired_poke_keys())
            {
               if (!pokes[i]->contains(old))
               {
                  continue;
               }

               if (pokes[i]->contains(now))
               {
                  pokes[i]->remove(old);
               }
               else
               {
                  rename_key(*pokes[i], old, now);
               }

               found.push_back(message(where, ": ", kPokes, "[", i, "].", old, " -> ", now));
            }
         }
      });
   });
   return found;
}

} // namespace jasper::battle_edits::scenario_files
