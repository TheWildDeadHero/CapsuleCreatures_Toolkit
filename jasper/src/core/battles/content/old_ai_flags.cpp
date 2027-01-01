/// @file
/// See old_ai_flags.h.
#include "battles/content/old_ai_flags.h"

#include "battles/entry_tools.h"
#include "battles/structure/guarded.h"
#include "collections.h"
#include "compilers/battles/checks.h"

namespace jasper::battle_edits::old_ai_flags
{

namespace
{

constexpr const char* kParties = "parties";
constexpr const char* kProfiles = "ai_profiles";
constexpr const char* kAi = "ai";
constexpr const char* kBasic = "basic";

const std::vector<std::string> kFlags = {"damage", "avoid_useless", "status", "save_resources"};
const std::vector<std::string> kAlways = {"noise", "status_move"};
const std::vector<std::string> kOrder = {"noise", "damage", "avoid_useless", "status", "status_move",
                                         "save_resources"};

bool has(const json::Array& given, const std::string& flag)
{
   return place_of(given, flag) >= 0;
}

std::string profile_name(const json::Array& given)
{
   std::string name = join(kept(kFlags, [&](const std::string& flag) { return has(given, flag); }), "_");
   return name.empty() ? kBasic : name;
}

json::Array rules_of(const json::Array& given)
{
   for (const json::Value& one : given)
   {
      if (battles::position(kFlags, one) < 0)
      {
         battles::refuse("unknown AI flag ", json::repr(one), " (flags: ", join(kFlags, ", "), ")");
      }
   }

   json::Array made;

   for (const std::string& rule : kOrder)
   {
      if (contains(kAlways, rule) || has(given, rule))
      {
         made.add(json::Object{{"rule", rule}});
      }
   }

   return made;
}

} // namespace

std::vector<std::string> parties(const BattleProject& project)
{
   std::vector<std::string> found;

   for (const json::Object* one : project.data_of(kParties).objects(kParties))
   {
      if (one->array(kAi) != nullptr)
      {
         found.push_back(battles::shown(one->get(kName)));
      }
   }

   return found;
}

std::vector<std::string> migrate(const BattleProject& project)
{
   const json::Object& content = project.data_of(kParties);

   if (content.contains(kProfiles))
   {
      return {};
   }

   OrderedMap<json::Array> profiles;
   profiles.add(kBasic, rules_of({}));
   std::vector<std::string> notes;
   json::Array made = content.array(kParties) != nullptr ? *content.array(kParties) : json::Array();
   int number = 0;

   for (size_t i = 0; i < made.size(); i++)
   {
      if (made[i].object() == nullptr)
      {
         continue;
      }

      int place = number++;
      json::Object& party = *edit_object_at(made, static_cast<int>(i));
      json::Value stated = party.get(kAi, json::Array());

      if (stated.array() == nullptr)
      {
         continue;
      }

      const json::Array& given = *stated.array();
      std::string name = profile_name(given);

      try
      {
         profiles.set(name, rules_of(given));
      }
      catch (const ManifestError& error)
      {
         battles::refuse("parties[", place, "].ai: ", error.what());
      }

      put(party, kAi, given.empty() ? json::Value() : json::Value(name));
      notes.push_back(message("party ", json::repr(party.get(kName, place)), ": ai ", json::repr(given),
                              " -> profile ", battles::quote(name)));
   }

   json::Array all;
   std::vector<std::string> named;

   for (const auto& [name, rules] : profiles)
   {
      json::Object profile = {{kName, name}};
      put(profile, "default", name == kBasic ? json::Value(true) : json::Value());
      profile.set("rules", rules);
      all.add(std::move(profile));
      named.push_back(name);
   }

   notes.push_back("ai_profiles: " + join(named, ", "));
   guarded(project, [&]
   {
      json::Object& live = project.live(kParties);
      live.set(kProfiles, all);
      live.set(kParties, made);
   });
   return notes;
}

} // namespace jasper::battle_edits::old_ai_flags
