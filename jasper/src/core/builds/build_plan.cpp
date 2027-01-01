/// @file
/// See build_plan.h.
#include "builds/build_plan.h"

#include <algorithm>

#include "collections.h"
#include "errors.h"
#include "json/value.h"
#include "json/json_text.h"
#include "pages/project_manifest.h"
#include "text.h"

namespace jasper::builds
{

namespace
{

using std::filesystem::path;

constexpr const char* kBuildFolder = "build";
constexpr const char* kCmake = "cmake";

#ifdef __HAIKU__
constexpr const char* kAdvice = "install it with HaikuDepot or pkgman";
#else
constexpr const char* kAdvice = "run the umbrella's ./setup (setup.cmd on Windows) to install it";
#endif

} // namespace

BuildPlan BuildPlan::of(const path& manifest, const BuildTarget& target, bool is_debug, const path& engine)
{
   path game = project_manifest::game_folder(manifest);
   json::Object data = json::load(manifest);
   std::string name = data.text_or("name", "");

   if (name.empty())
   {
      throw DocumentError(message(manifest.string(), " has no name"));
   }

   std::string preset = target.preset_of(is_debug);
   BuildPlan plan = {.target = target, .name = name, .folder = game / kBuildFolder / preset, .steps = {},
                     .problems = mapped(build_tools::missing(target), [](const std::string& problem)
   {
      return message(problem, "; ", kAdvice);
   })};

   if (engine.empty())
   {
      plan.problems.emplace_back("the CapsuleCreatures engine; set CAPSULE_ENGINE to its folder");
      return plan;
   }

   Command configure = {kCmake, "--preset", preset, "-B", plan.folder.string(), "-DCAPSULE_GAMES=" + game.string(),
                        "-DCAPSULE_ENGINE_TESTS=OFF"};

   // The engine's own build may have the sources of SDL2 already.
   path sdl = engine / kBuildFolder / preset / "_deps/sdl2-src";

   if (is_regular_file(sdl / "CMakeLists.txt"))
   {
      configure.push_back("-DFETCHCONTENT_SOURCE_DIR_SDL2=" + sdl.string());
   }

   std::map<std::string, std::string> environment = build_tools::environment();
   std::string what = message(name, " (", preset, ")");
   plan.steps = {{"Configuring " + what, configure, engine, environment},
                 {"Building " + what, {kCmake, "--build", plan.folder.string()}, engine, environment}};
   return plan;
}

std::optional<path> BuildPlan::output() const
{
   std::vector<path> files;
   std::error_code problem;
   using Walk = std::filesystem::recursive_directory_iterator;

   for (const auto& entry : Walk(folder, std::filesystem::directory_options::skip_permission_denied, problem))
   {
      if (entry.is_regular_file(problem))
      {
         files.push_back(entry.path());
      }
   }

   std::ranges::sort(files);

   for (const std::string& ending : target.endings)
   {
      std::string file = kProgramPrefix + name + ending;

      if (is_regular_file(folder / file))
      {
         return folder / file;
      }

      auto found = std::ranges::find(files, path(file), &path::filename);

      if (found != files.end())
      {
         return *found;
      }
   }

   return std::nullopt;
}

BuildStep BuildPlan::start(const Command& starter) const
{
   path program = output().value_or(folder / (kProgramPrefix + name + target.endings.front()));
   std::string title = starter.empty() ? "Starting the game"
                                       : message("Starting ", program.filename().string(), " in ",
                                                 path(starter.back()).filename().string());
   Command command = starter;
   command.push_back(program.string());
   return {title, command, program.parent_path()};
}

} // namespace jasper::builds
