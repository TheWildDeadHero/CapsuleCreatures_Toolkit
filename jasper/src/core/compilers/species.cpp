/// @file
/// See species.h.
#include "compilers/species.h"

#include <algorithm>

#include "compilers/battle_manifest.h"
#include "compilers/manifests.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

using manifests::refuse;

namespace
{

constexpr int kLeastLevelMax = 2;
constexpr int kDefaultLevelMax = 255;   ///< Also the most.
constexpr const char* kNameSpace = "species";

json::Object read_battle(const std::filesystem::path& path, const ManifestSources& sources)
{
   json::Value value = sources.load(path, "world battle");

   if (value.object() == nullptr || !value.object()->get("schema").is(battle_manifest::kSchema))
   {
      refuse("world battle: ", path.filename().string(), " is not a ", battle_manifest::kSchema, " manifest");
   }

   try
   {
      return battle_manifest::read(path, sources);
   }
   catch (const ManifestError& e)
   {
      refuse("world battle: ", e.what());
   }
}

} // namespace

Species::Species(const std::filesystem::path& path, const ManifestSources& sources)
{
   std::filesystem::path full = full_path(path);
   file_ = full.filename().string();
   battle_ = read_battle(full, sources);
   const json::Object& battle = battle_;
   std::vector<std::string> given;

   for (const json::Object* entry : battle.objects(kNameSpace))
   {
      given.push_back(entry->text_or("name", ""));
   }

   if (contains(given, ""))
   {
      refuse("world battle: ", file_, ": every species needs a name");
   }

   // The battle compiler reports a wrong highest level; levels here are then checked against the default.
   const json::Object* rules = battle.child("rules");
   int64_t highest = rules != nullptr ? rules->integer("level_max", kDefaultLevelMax) : kDefaultLevelMax;
   bool is_level = highest >= kLeastLevelMax && highest <= kDefaultLevelMax;
   level_max_ = is_level ? static_cast<int>(highest) : kDefaultLevelMax;

   if (const json::Object* context = battle.child("battle_context"))
   {
      context_ = *context;
   }

   std::vector<std::pair<uint32_t, std::string>> keyed;

   for (const std::string& name : given)
   {
      keyed.emplace_back(manifests::asset_key(kNameSpace, name, message("battle species ", json::repr(name))), name);
   }

   std::ranges::sort(keyed);

   for (const auto& [key, name] : keyed)
   {
      numbers_[key] = static_cast<int>(names_.size());
      names_.push_back(name);
   }
}

const std::vector<std::string>& Species::names() const
{
   return names_;
}

int Species::level_max() const
{
   return level_max_;
}

const json::Object& Species::battle() const
{
   return battle_;
}

const std::string& Species::file() const
{
   return file_;
}

const json::Object& Species::context() const
{
   return context_;
}

int Species::number_of(const json::Value& name, const std::string& where) const
{
   if (name.text() == nullptr || trimmed(*name.text()).empty())
   {
      refuse(where, ": species needs a name");
   }

   auto number = numbers_.find(manifests::asset_key(kNameSpace, *name.text(), where));

   if (number == numbers_.end())
   {
      refuse(where, ": unknown species ", json::repr(name), " (not in ", file_, ")");
   }

   return number->second;
}

} // namespace jasper
