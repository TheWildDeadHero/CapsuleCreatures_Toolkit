/// @file
/// See battle_manifest.h.
#include "compilers/battle_manifest.h"

#include <algorithm>

#include "compilers/manifests.h"
#include "files.h"
#include "text.h"

namespace jasper::battle_manifest
{

using manifests::refuse;

json::Value load(const std::filesystem::path& path, const ManifestSources& sources)
{
   try
   {
      return sources.load(path, path.string());
   }
   catch (const ManifestError& e)
   {
      // This compiler words a missing file differently.
      std::string problem = e.what();
      std::string prefix = message(path.string(), ": cannot read ", path.string(), ": ");

      if (!problem.starts_with(prefix))
      {
         throw;
      }

      refuse(path.string(), ": cannot read (", problem.substr(prefix.size()), ")");
   }
}

namespace
{

constexpr const char* kSchemaKey = "schema";
constexpr const char* kExtensionKey = "ext";
constexpr const char* kContentFile = "battle.json";
constexpr const char* kStructureFile = "structure.json";
constexpr const char* kMigrationCommand = "python3 tools/battle_split.py";

/// A key that older manifests had, and what took its place.
constexpr const char* kRetiredKey = "stage_names";
constexpr const char* kRetiredWhy = "stage_names is gone: each stage of \"stages\" has its \"label\" (and its name, "
                                    "kind, range and table)";

void check_keys(const json::Object& found, const std::vector<std::string>& allowed, const std::string& where)
{
   std::vector<std::string> unknown = found.keys();
   std::erase_if(unknown, [&](const std::string& key) { return contains(allowed, key); });
   std::ranges::sort(unknown);

   if (!unknown.empty())
   {
      refuse(where, ": unknown key(s) ", join(unknown, ", "));
   }
}

void check_retired(const json::Object& manifest, const std::string& where)
{
   if (manifest.contains(kRetiredKey))
   {
      refuse(where, ": ", kRetiredWhy);
   }
}

/// The keys of a list that an object has.
std::vector<std::string> present(const std::vector<std::string>& keys, const json::Object& manifest)
{
   std::vector<std::string> found = keys;
   std::erase_if(found, [&](const std::string& key) { return key == kSchemaKey || !manifest.contains(key); });
   return found;
}

/// A manifest of a schema.
json::Object load_checked(const std::filesystem::path& path, const char* schema, const ManifestSources& sources)
{
   json::Value value = load(path, sources);
   std::string where = path.filename().string();

   if (value.object() == nullptr || !value.object()->get(kSchemaKey).is(schema))
   {
      refuse(where, ": schema must be ", schema);
   }

   check_retired(*value.object(), where);
   return *value.object();
}

} // namespace

std::filesystem::path structure_path(const json::Object& battle, const std::filesystem::path& path)
{
   std::string where = path.filename().string();

   if (battle.get(kStructureKey).is_null())
   {
      std::vector<std::string> own = present(structure_keys(), battle);

      if (!own.empty())
      {
         std::string split_file = where == kContentFile ? kStructureFile
                                                        : message(path.stem().string(), ".", kStructureFile);
         refuse(where, ": the battle structure (", join(own, ", "), ") moved to its own manifest, ", kStructureSchema,
                "; split this file with `", kMigrationCommand, " ", path.string(), "` (it writes ", split_file,
                " and names it under \"", kStructureKey, "\")");
      }
   }

   std::string name = battle.text_or(kStructureKey, "");

   if (name.empty())
   {
      refuse(where, ": ", kStructureKey, " must name a ", kStructureSchema, " file");
   }

   return real_path(path.parent_path() / name);
}

const std::vector<std::string>& structure_keys()
{
   static const std::vector<std::string> kKeys = {
      "monster_layout", "stats", "stages", "rules", "chart", "categories", "statuses", "volatiles", "weathers",
      "side_conditions", "field_conditions", "move_flags", "tags", "growth", "formats", "turn", "learn", "exp_policy",
      "generation", "terms", "resources", "category_by_type", "passive_slots", "species_fields",
      "hit_category_by_type", "pockets", "delayed_hits", "recruit", "storage", "transformation", "training",
      "weather_suppress_tag", "lead", "field_effects", "field_actions", "step_effects", "combine_methods", "eggs",
      "nursery", "nurseries", "calls", "transfer_eggs", "unowned_item_roll", "battle_context"};
   return kKeys;
}

const std::vector<std::string>& content_keys()
{
   static const std::vector<std::string> kKeys = {
      "schema", "id", "ruleset", "structure", "types", "moves", "passives", "items", "traits", "species",
      "presenters", "parties", "messages", "effects", "texts", "cues", "shops", "ai_profiles"};
   return kKeys;
}

const std::vector<std::string>& extended_lists()
{
   static const std::vector<std::string> kLists = {"species", "moves", "items", "parties", "presenters"};
   return kLists;
}

json::Object without_extensions(const json::Object& battle)
{
   json::Object plain = battle;
   plain.remove(kExtensionKey);

   for (const std::string& key : extended_lists())
   {
      json::Array* listed = plain.edit_array(key);

      for (size_t i = 0; listed != nullptr && i < listed->size(); i++)
      {
         const json::Object* entry = (*listed)[i].object();

         if (entry != nullptr && entry->contains(kExtensionKey))
         {
            listed->edit(i).edit_object()->remove(kExtensionKey);
         }
      }
   }

   return plain;
}

json::Object read(const std::filesystem::path& path, const ManifestSources& sources)
{
   std::string where = path.filename().string();
   json::Object battle = load_checked(path, kSchema, sources);
   std::filesystem::path other = structure_path(battle, path);
   std::string structure_name = other.filename().string();
   std::vector<std::string> moved = present(structure_keys(), battle);

   if (!moved.empty())
   {
      refuse(where, ": ", join(moved, ", "), " belong(s) in the structure manifest ", structure_name, " (",
             kStructureSchema, ")");
   }

   json::Object plain = without_extensions(battle);
   battle.remove(kExtensionKey);
   check_keys(battle, content_keys(), where);

   json::Object structure = load_checked(other, kStructureSchema, sources);
   std::vector<std::string> content = present(content_keys(), structure);

   if (!content.empty())
   {
      refuse(structure_name, ": ", join(content, ", "), " belong(s) in the battle manifest ", where, " (", kSchema,
             ")");
   }

   structure.remove(kSchemaKey);
   check_keys(structure, structure_keys(), structure_name);

   for (const auto& [key, value] : structure)
   {
      plain.set(key, value);
   }

   return plain;
}

} // namespace jasper::battle_manifest
