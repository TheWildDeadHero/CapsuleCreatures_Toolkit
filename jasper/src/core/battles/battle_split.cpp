/// @file
/// See battle_split.h.
#include "battles/battle_split.h"

#include "battles/entry_tools.h"
#include "compilers/battle_manifest.h"
#include "files.h"

namespace jasper::battle_edits::battle_split
{

std::string structure_file(const std::filesystem::path& battle)
{
   return battle.filename() == "battle.json" ? "structure.json" : battle.stem().string() + ".structure.json";
}

std::filesystem::path run(const std::filesystem::path& path)
{
   using battle_manifest::kStructureKey;
   std::string name = structure_file(path);
   std::filesystem::path target = full_path(path).parent_path() / name;

   if (is_there(target))
   {
      deny(path.string(), ": ", target.string(), " exists already; nothing written");
   }

   json::Object whole = json::load(path);

   if (!whole.get("schema").is(battle_manifest::kSchema))
   {
      deny(path.string(), ": schema must be ", battle_manifest::kSchema);
   }

   if (whole.contains(kStructureKey))
   {
      deny(path.string(), ": already split: it names the structure manifest ", json::repr(whole.get(kStructureKey)));
   }

   json::Object battle;
   json::Object structure = {{"schema", battle_manifest::kStructureSchema}};
   std::string after = whole.contains("ruleset") ? "ruleset" : "id";

   for (const auto& [key, value] : whole)
   {
      bool is_structure = contains(battle_manifest::structure_keys(), key);
      (is_structure ? structure : battle).set(key, value);

      if (key == after)
      {
         battle.set(kStructureKey, name);
      }
   }

   if (!battle.contains(kStructureKey))
   {
      battle.set(kStructureKey, name);
   }

   json::save(target, structure);
   json::save(path, battle);
   return target;
}

} // namespace jasper::battle_edits::battle_split
