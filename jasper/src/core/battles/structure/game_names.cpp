/// @file
/// See game_names.h.
#include "battles/structure/game_names.h"

#include "collections.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "scripts/script_compiler.h"
#include "scripts/script_surroundings.h"

namespace jasper::battle_edits::game_names
{

namespace
{

constexpr const char* kWorld = "maps";
constexpr const char* kSources = "sources";
constexpr const char* kBehaviors = "behaviors";
constexpr const char* kUsualBehavior = "normal";

/// Whether the compiler made a name for the battle's field effects, field actions or step effects.
bool is_made(const ScriptNode& node)
{
   std::string file = node.text_or("file", "");
   return file.ends_with(": field_effects") || file.ends_with(": field_actions / flight_points") ||
          file.ends_with(": step_effects");
}

std::vector<std::string> names_in(const ScriptCompiler::Declarations& declared, bool with_made)
{
   std::vector<std::string> found;

   for (const auto& [name, node] : declared)
   {
      if (with_made || !is_made(node))
      {
         found.push_back(name);
      }
   }

   return found;
}

/// Flags in the order the engine numbers them: by how long they live.
std::vector<std::string> flags_in(const ScriptCompiler& program, const std::vector<std::string>& lifetimes,
                                  bool with_made)
{
   std::vector<std::string> names = names_in(program.flags(), with_made);
   std::vector<std::string> found;

   for (const std::string& lifetime : lifetimes)
   {
      append(found, kept(names, [&](const std::string& name)
      {
         return program.flags().at(name).text_or("lifetime", "") == lifetime;
      }));
   }

   return found;
}

ScriptOutline::Texts sources_of(const json::Object& manifest, const std::filesystem::path& folder)
{
   ScriptOutline::Texts texts;

   for (const std::string& source : manifest.texts(kSources))
   {
      try
      {
         texts[source] = read_text_file(folder / source);
      }
      catch (const StudioError&)
      {
         // The compile reports it.
      }
   }

   return texts;
}

std::optional<DeclaredNames> names_of(const BattleProject& project, bool with_made)
{
   std::optional<std::filesystem::path> path = project.scripts_file();

   if (!path)
   {
      return std::nullopt;
   }

   try
   {
      UnsavedFiles unsaved(project.workspace().unsaved_texts());
      json::Object manifest = json::load(*path);
      ScriptSurroundings surroundings(manifest, *path, project.engine()());
      auto program = surroundings.compile(manifest, sources_of(manifest, path->parent_path()));
      return DeclaredNames{names_in(program->scripts(), with_made),
                           flags_in(*program, surroundings.language().lifetimes, with_made),
                           names_in(program->variables(), with_made)};
   }
   catch (const StudioError&)
   {
      return std::nullopt;   // The Scripts page reports it.
   }
}

json::Object world_of(const BattleProject& project)
{
   try
   {
      if (std::optional<std::filesystem::path> path = project.game_file(kWorld))
      {
         std::shared_ptr<Document> open = project.workspace().find(real_path(*path));
         return open ? open->data() : json::load(*path);
      }
   }
   catch (const StudioError&)
   {
      // The World page reports a manifest that can't be read.
   }

   return {};
}

} // namespace

DeclaredNames of_scripts(const BattleProject& project)
{
   return names_of(project, false).value_or(DeclaredNames());
}

std::optional<DeclaredNames> of_expressions(const BattleProject& project)
{
   return names_of(project, true);
}

std::map<std::string, std::vector<std::string>> of_world(const BattleProject& project)
{
   json::Object world = world_of(project);
   std::vector<std::string> behaviors;

   if (world.contains(kBehaviors))
   {
      behaviors = names(world, kBehaviors);
   }
   else if (!world.empty())
   {
      behaviors = {kUsualBehavior};
   }

   return {{"behavior", behaviors}, {"object", world.texts("object_kinds")}, {"tag", world.texts("map_tags")}};
}

} // namespace jasper::battle_edits::game_names
