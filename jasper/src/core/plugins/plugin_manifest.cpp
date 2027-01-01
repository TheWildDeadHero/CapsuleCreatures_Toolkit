/// @file
/// See plugin_manifest.h.
#include "plugins/plugin_manifest.h"

#include <algorithm>
#include <regex>

#include "collections.h"
#include "compilers/assets/asset_input.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "pages/project_manifest.h"
#include "plugins/calendar_version.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr const char* kSchema = "capsule.plugin/1";
constexpr const char* kStudioKey = "capsule_studio";
constexpr const char* kPluginsKey = "plugins";

const std::vector<std::string> kKeys = {"schema", "id", "version", "api", "requires", "extension", "connector",
                                        "pure_python_deps", "title", "cli", "editor"};

/// @name The numbers of the plugin interface this program knows, and the first one with connectors
///@{
constexpr int64_t kOldestApi = 1;
constexpr int64_t kApi = 4;
constexpr int64_t kConnectorApi = 3;
///@}

bool is_id(const json::Value& value)
{
   static const std::regex pattern(R"([a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)+)");
   return value.text() != nullptr && std::regex_match(*value.text(), pattern);
}

/// Checks one plugin.json.
class Reader
{
public:
   explicit Reader(const std::filesystem::path& folder) :
      folder_(folder), where_((folder / PluginManifest::kFile).string())
   {
   }

   PluginManifest read() const
   {
      json::Value value = load();

      if (value.object() == nullptr)
      {
         refuse("expected an object");
      }

      const json::Object& data = *value.object();
      check_keys(data);
      PluginManifest made;
      made.folder = real_path(folder_);

      if (!is_id(data.get("id")))
      {
         refuse(R"(id must be reverse-domain style (e.g. "acme.day_cycle"), got )" + json::repr(data.get("id")));
      }

      made.id = *data.text("id");
      checked("", [&] { calendar_version::parse(data.get("version")); });
      made.version = *data.text("version");
      made.api = data.integer("api", 0);

      if (data.get("api").integer() == nullptr || made.api <= 0)
      {
         refuse("api must be the plugin API number (an integer)");
      }

      read_requirements(data, made);
      made.extension = module_of(data, "extension");
      made.connector = module_of(data, "connector");

      if (!made.extension && !made.connector)
      {
         refuse("a plugin has an extension, a connector, or both");
      }

      json::Value wheels = data.get("pure_python_deps", json::Array());

      if (wheels.array() == nullptr || wheels.array()->texts().size() != wheels.array()->size())
      {
         refuse("pure_python_deps lists wheel file names");
      }

      if (!data.get("cli").is_null())
      {
         refuse(message("cli (a short command name) is for the studio's own extensions; other plugins' commands run as "
                        "'capsule-studio ", made.id, " COMMAND'"));
      }

      std::string title = data.text_or("title", "");
      made.title = title.empty() ? made.id : title;
      return made;
   }

private:
   [[noreturn]] void refuse(const std::string& problem) const
   {
      throw DocumentError(message(where_, ": ", problem));
   }

   /// Runs a check whose refusals get the file in front.
   template <typename Check>
   void checked(const std::string& what, const Check& check) const
   {
      try
      {
         check();
      }
      catch (const DocumentError& e)
      {
         refuse(what + e.what());
      }
   }

   json::Value load() const
   {
      try
      {
         return json::parse(read_text_file(where_));
      }
      catch (const JsonError& e)
      {
         refuse(asset_input::reason_of(where_, e));
      }
      catch (const FileError& e)
      {
         refuse(message("cannot read (", asset_input::problem_of(where_).value_or(e.what()), ")"));
      }
   }

   void check_keys(const json::Object& data) const
   {
      std::vector<std::string> unknown = without(data.keys(), kKeys);
      std::ranges::sort(unknown);

      if (!unknown.empty())
      {
         refuse("unknown key(s) " + join(unknown, ", "));
      }

      if (!data.get("schema").is(kSchema))
      {
         refuse(message("schema must be '", kSchema, "'"));
      }
   }

   void read_requirements(const json::Object& data, PluginManifest& made) const
   {
      json::Value given = data.get("requires", json::Object());

      if (given.object() == nullptr || !without(given.object()->keys(), {kStudioKey, kPluginsKey}).empty())
      {
         refuse("requires holds capsule_studio and plugins");
      }

      const json::Object& required = *given.object();

      if (const json::Value* studio = required.find(kStudioKey))
      {
         checked("requires.capsule_studio: ", [&]
         {
            if (studio->text() == nullptr)
            {
               throw DocumentError("a requirement is a text");
            }

            calendar_version::satisfies(calendar_version::kStudio, *studio->text());
         });
         made.studio = *studio->text();
      }

      json::Value needed = required.get(kPluginsKey, json::Array());

      if (needed.array() == nullptr || !std::ranges::all_of(*needed.array(), is_id))
      {
         refuse("requires.plugins lists plugin ids");
      }

      made.plugins = needed.array()->texts();
   }

   std::optional<std::string> module_of(const json::Object& data, const std::string& kind) const
   {
      const json::Value& value = data.get(kind);

      if (value.is_null())
      {
         return std::nullopt;
      }

      const json::Object* part = value.object();

      if (part == nullptr || part->size() != 1 || part->text("module") == nullptr)
      {
         refuse(message(kind, R"( is {"module": "package.module"})"));
      }

      return *part->text("module");
   }

   std::filesystem::path folder_;
   std::string where_;
};

/// Why a plugin cannot be used, or nothing. Its own code is checked when it is asked.
/// @param loaded  the plugins used so far
std::optional<std::string> problem_of(const PluginManifest& manifest, const std::vector<PluginManifest>& loaded)
{
   std::string start = message("plugin ", manifest.id, ": ");

   for (const PluginManifest& other : loaded)
   {
      if (other.id == manifest.id)
      {
         return message(start, "loaded twice (", other.folder.string(), " and ", manifest.folder.string(), ")");
      }
   }

   if (manifest.api < kOldestApi || manifest.api > kApi)
   {
      return message(start, "written for plugin API ", manifest.api, "; this studio has API ", kApi,
                     " (it loads plugins written for API ", kOldestApi, " to ", kApi, ")");
   }

   if (manifest.studio && !manifest.studio->empty() &&
       !calendar_version::satisfies(calendar_version::kStudio, *manifest.studio))
   {
      return message(start, "needs capsule-studio ", *manifest.studio, "; this is ", calendar_version::kStudio);
   }

   std::vector<std::string> missing = without(manifest.plugins, mapped(loaded, &PluginManifest::id));

   if (!missing.empty())
   {
      return message(start, "needs plugin(s) ", join(missing, ", "), " (list them first)");
   }

   if (manifest.connector && manifest.api < kConnectorApi)
   {
      return message(start, "has a connector, which needs plugin API ", kConnectorApi, " (plugin.json \"api\" is ",
                     manifest.api, ")");
   }

   return std::nullopt;
}

} // namespace

PluginManifest PluginManifest::read(const std::filesystem::path& folder)
{
   return Reader(folder).read();
}

std::vector<GamePlugin> GamePlugin::all(const Document& project)
{
   std::vector<GamePlugin> found;
   std::vector<PluginManifest> loaded;

   for (const std::filesystem::path& folder : folders(project))
   {
      try
      {
         PluginManifest manifest = PluginManifest::read(folder);
         std::optional<std::string> problem = problem_of(manifest, loaded);

         if (!problem)
         {
            loaded.push_back(manifest);
         }

         found.push_back({folder, std::move(manifest), std::move(problem)});
      }
      catch (const DocumentError& e)
      {
         found.push_back({folder, std::nullopt, e.what()});
      }
   }

   return found;
}

std::vector<std::filesystem::path> GamePlugin::folders(const Document& project)
{
   std::filesystem::path game = project_manifest::game_folder(project.path());
   json::Value listed = project.data().get(kPluginsKey, json::Array());

   if (listed.array() == nullptr || listed.array()->texts().size() != listed.array()->size())
   {
      throw DocumentError(message(project.path().string(), ": plugins lists plugin folders (relative to ",
                                  game.string(), ")"));
   }

   return mapped(listed.array()->texts(), [&](const std::string& entry) { return real_path(game / entry); });
}

} // namespace jasper
