/// @file
/// See generators.h.
#include "battles/bench/generators.h"

#include "battles/bench/scenario_words.h"
#include "battles/entry_tools.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "files.h"
#include "games/templates.h"

namespace jasper::battle_edits::generators
{

namespace
{

constexpr const char* kFolder = "compat";
constexpr const char* kFile = "generators.json";
constexpr const char* kSchemaKey = "schema";
constexpr const char* kSchema = "capsule.generators/1";
constexpr const char* kList = "generators";
constexpr const char* kSource = "source";

} // namespace

OrderedMap<std::filesystem::path> all(const std::filesystem::path& engine)
{
   OrderedMap<std::filesystem::path> found;
   found.add(scenario_words::kDefaultGenerator, {});

   if (std::optional<std::filesystem::path> folder = templates::reference_folder(engine))
   {
      std::filesystem::path path = *folder / kFolder / kFile;

      if (is_there(path))
      {
         OrderedMap<std::filesystem::path> declared = read(path);

         for (const auto& [name, source] : declared)
         {
            found.set(name, source);
         }
      }
   }

   return found;
}

std::filesystem::path source_of(const std::string& name, const std::filesystem::path& engine)
{
   if (name == scenario_words::kDefaultGenerator)
   {
      return {};
   }

   OrderedMap<std::filesystem::path> found = all(engine);

   if (!found.contains(name))
   {
      deny("unknown generator ", battles::quote(name), " (available: ", join(found.names(), ", "),
           "; the reference repo declares its generators in ", kFolder, "/", kFile, ")");
   }

   return found.at(name);
}

OrderedMap<std::filesystem::path> read(const std::filesystem::path& path)
{
   static const std::vector<std::string> kKeys = {kName, kSource, "description"};
   json::Object data;

   try
   {
      data = json::load(path);
   }
   catch (const StudioError& error)
   {
      deny(path.string(), ": cannot read (", error.what(), ")");
   }

   json::Value given = data.get(kList, json::Array());

   if (!data.get(kSchemaKey).is(kSchema) || given.array() == nullptr ||
       !without(data.keys(), {kSchemaKey, kList}).empty())
   {
      deny(path.string(), ": a ", kSchema, " manifest {schema, generators}");
   }

   OrderedMap<std::filesystem::path> found;

   for (size_t i = 0; i < given.array()->size(); i++)
   {
      std::string where = message(kFile, ": ", kList, "[", i, "]");
      const json::Object* entry = (*given.array())[i].object();

      if (entry == nullptr || !entry->contains(kName) || !entry->contains(kSource) ||
          !without(entry->keys(), kKeys).empty())
      {
         deny(where, ": {name, source, description}");
      }

      const json::Value& name = entry->get(kName);

      if (!battles::is_identifier(name) || name.is(scenario_words::kDefaultGenerator) ||
          found.contains(*name.text()))
      {
         deny(where, ".name: a new lower-case identifier (not '", scenario_words::kDefaultGenerator, "'), got ",
              battles::quote(name));
      }

      std::string relative = battles::shown(entry->get(kSource));
      std::filesystem::path source = full_path(path.parent_path() / relative);

      if (!std::filesystem::is_regular_file(source))
      {
         deny(where, ".source: ", relative, " does not exist");
      }

      found.add(*name.text(), source);
   }

   return found;
}

} // namespace jasper::battle_edits::generators
