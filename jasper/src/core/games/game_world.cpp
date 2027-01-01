/// @file
/// See game_world.h.
#include "games/game_world.h"

#include <algorithm>
#include <array>

#include "errors.h"
#include "files.h"
#include "games/starter_world.h"
#include "games/world_import.h"
#include "json/json_text.h"
#include "pages/project_manifest.h"
#include "text.h"
#include "world_edits/encounter_edits.h"
#include "worlds/map_format.h"

namespace jasper::game_world
{

namespace
{

constexpr const char* kMaps = "maps";
constexpr const char* kBattle = "battle";
constexpr const char* kSampleWorld = "apps/sandbox_map/data/world.json";
/// @name What a new world starts with
///@{
constexpr const char* kFirstMode = "foot";
constexpr const char* kFirstBehavior = "normal";
///@}

constexpr const char* kNewWorld = "data/world.json";

/// The numbers other names of a new world get: world_2.json, up to world_99.json.
constexpr int kFirstNumber = 2;
constexpr int kLastNumber = 99;

/// The project manifest's keys of data files; a new world goes before the first of them.
constexpr std::array<std::string_view, 6> kFileKeys = {"maps", "assets", "scripts", "battle", "audio", "bestiary"};

std::filesystem::path folder_of(const Document& project)
{
   return project_manifest::game_folder(project.path());
}

bool is_inside(const std::filesystem::path& path, const std::filesystem::path& folder)
{
   auto [end, rest] = std::mismatch(folder.begin(), folder.end(), path.begin(), path.end());
   return end == folder.end();
}

/// The file a project manifest names under a key, or nothing.
std::optional<std::filesystem::path> named_file(const Document& project, const std::string& key)
{
   project_manifest::Files files = project_manifest::files(project.data(), project.path());
   auto found = files.find(key);
   return found != files.end() ? std::optional(found->second) : std::nullopt;
}

bool opens_as_world(const std::filesystem::path& path)
{
   try
   {
      World world(path);
      return true;
   }
   catch (const StudioError&)
   {
      return false;
   }
}

/// The first name a new world can take in a game.
/// @param takes_world  whether a world that is there already may be it
std::filesystem::path new_world_file(const std::filesystem::path& game, bool takes_world)
{
   std::filesystem::path first = game / kNewWorld;

   if (!is_there(first) || (takes_world && opens_as_world(first)))
   {
      return first;
   }

   for (int number = kFirstNumber; number <= kLastNumber; number++)
   {
      std::filesystem::path other = first.parent_path() / message(first.stem().string(), "_", number, ".json");

      if (!is_there(other))
      {
         return other;
      }
   }

   throw DocumentError("no free name for a new world beside " + first.string());
}

std::unique_ptr<World> new_world(const Document& project, const std::filesystem::path& file)
{
   json::Value name = project.data().get("name");
   std::string folder = folder_of(project).filename().string();

   json::Object data = {
      {"schema", kWorldSchema},
      {"id", name.is_truthy() ? name : json::Value(folder.empty() ? "world" : folder)},
      {"vehicle_classes", json::Array{kFirstMode}},
      {"behaviors", json::Array{json::Object{{"name", kFirstBehavior}}}},
      {"tilesets", json::Object{}},
      {"maps", json::Object{}},
   };
   auto document = std::make_unique<Document>(std::move(data), file, kWorldSchema);
   document->mark_unsaved();
   return std::make_unique<World>(std::move(document));
}

/// Names the game's world in its project manifest.
void link(Document& project, const std::string& relative)
{
   if (project.data().get(kMaps).is(relative))
   {
      return;
   }

   project.edit("Add world to game", [&]
   {
      json::Object& data = project.edit_data();

      if (data.contains(kMaps))
      {
         data.set(kMaps, relative);
         return;
      }

      // A new key goes before the manifest's other data files.
      json::Object rebuilt;

      for (const auto& [key, value] : data)
      {
         if (std::ranges::find(kFileKeys, key) != kFileKeys.end() && !rebuilt.contains(kMaps))
         {
            rebuilt.set(kMaps, relative);
         }

         rebuilt.set(key, value);
      }

      rebuilt.set(kMaps, relative);
      data = std::move(rebuilt);
   });
}

} // namespace

std::optional<std::filesystem::path> sample_world(const std::filesystem::path& engine)
{
   std::filesystem::path world = engine / kSampleWorld;
   return !engine.empty() && is_there(world) ? std::optional(world) : std::nullopt;
}

Plan plan(const Document& project, const std::filesystem::path& given)
{
   std::filesystem::path game = folder_of(project);
   std::filesystem::path source = full_path(given);

   try
   {
      World world(source);
   }
   catch (const StudioError& e)
   {
      throw DocumentError(message(source.string(), ": not a world file (", e.what(), ")"));
   }

   std::optional<std::filesystem::path> current = named_file(project, kMaps);
   const std::string* named = project.data().text(kMaps);
   std::optional<std::string> replaced = named != nullptr ? std::optional(*named) : std::nullopt;

   if (is_inside(source, game))
   {
      std::string relative = relative_path(source, game);

      if (current == source)
      {
         return {Action::Linked, source, source, relative, std::nullopt, false};
      }

      return {Action::Link, source, source, relative, replaced, false};
   }

   // An import goes into the world the game names, which is made when it is missing, else into a new one.
   bool is_usable = current && is_inside(*current, game) && (!is_there(*current) || opens_as_world(*current));
   std::filesystem::path target = is_usable ? *current : new_world_file(game, true);
   return {Action::Import, source, target, relative_path(target, game),
           current != target ? replaced : std::nullopt, !is_there(target)};
}

std::unique_ptr<World> target_world(const Document& project, const Plan& plan)
{
   return plan.creates ? new_world(project, plan.target) : std::make_unique<World>(plan.target);
}

std::optional<std::string> follow_battle(const Document& project, World& world)
{
   std::optional<std::filesystem::path> battle = named_file(project, kBattle);

   if (!battle || !std::filesystem::is_regular_file(*battle))
   {
      return std::nullopt;
   }

   std::optional<std::string> own = encounter_edits::battle_file(world.file().data());

   if (own && is_inside(world.resolve(*own), folder_of(project)))
   {
      return std::nullopt;
   }

   std::string relative = relative_path(*battle, world.file().path().parent_path());
   world.file().edit("Battle data", [&] { encounter_edits::set_battle(world.file().edit_data(), relative); });
   return message("battle data: ", relative, " (the game's)");
}

std::vector<std::string> create(Document& project, const std::filesystem::path& engine, bool starter)
{
   std::filesystem::path game = folder_of(project);
   std::optional<std::filesystem::path> current = named_file(project, kMaps);

   if (current && is_there(*current))
   {
      throw DocumentError(message("the game has a world already (", project.data().text_or(kMaps, ""), ")"));
   }

   std::filesystem::path target = current && is_inside(*current, game) ? *current : new_world_file(game, false);
   std::string relative = relative_path(target, game);
   std::unique_ptr<World> world = new_world(project, target);
   std::vector<std::string> lines;

   if (starter)
   {
      lines = starter_world::fill(*world, engine);
      lines.insert(lines.begin(), "new world " + relative);
   }
   else
   {
      lines.push_back(message("new empty world ", relative, " (no tileset or map yet)"));
   }

   if (std::optional<std::string> followed = follow_battle(project, *world))
   {
      lines.push_back(*followed);
   }

   world->save_all();
   link(project, relative);
   project.save();
   lines.push_back(message(kMaps, ": ", relative));
   return lines;
}

std::vector<std::string> run(Document& project, const std::filesystem::path& source,
                             const std::optional<Choice>& chosen, const EngineFinder& engine)
{
   Plan plan = game_world::plan(project, source);

   if (plan.action == Action::Linked)
   {
      return {message("the game names this world already (", plan.relative, ")")};
   }

   std::vector<std::string> lines;
   std::unique_ptr<World> world = target_world(project, plan);

   if (plan.action == Action::Import)
   {
      World origin(plan.source);
      Choice wanted = chosen.value_or(Choice{origin.map_names(), {}});

      if (wanted.maps.empty() && wanted.tilesets.empty())
      {
         throw DocumentError(plan.source.string() + ": nothing to import (the world has no maps)");
      }

      lines = world_import::run(*world, origin, wanted.maps, wanted.tilesets, engine);
   }

   if (std::optional<std::string> followed = follow_battle(project, *world))
   {
      lines.push_back(*followed);
   }

   world->save_all();
   link(project, plan.relative);
   project.save();
   lines.push_back(message(kMaps, ": ", plan.relative, plan.replaces ? message(" (was ", *plan.replaces, ")") : ""));
   return lines;
}

} // namespace jasper::game_world
