/// @file
/// The command line: what the editor does, without a window.
#include <cstdio>
#include <exception>
#include <string>
#include <vector>

#include "compiled_dump.h"
#include "compilers/png_file.h"
#include "drawing/map_picture.h"
#include "editing/map_session.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "map_actions.h"
#include "region_commands.h"
#include "text.h"
#include "worlds/game_file.h"
#include "worlds/world.h"

namespace
{

using namespace jasper;

constexpr int kSuccess = 0;
constexpr int kFailed = 1;
constexpr int kUsageError = 2;

constexpr const char* kUsage = R"(jasper: CapsuleCreatures Studio's commands

jasper check FILE                      compile every map of a world
jasper render FILE MAP OUT.png         draw a map, border included
jasper edit FILE MAP ACTIONS.json      run the map editor's actions and save
jasper dump FILE                       print every map's compiled data as JSON

FILE is a world.json or a game's reference/project.json.)";

void print_line(const std::string& line)
{
   std::puts(line.c_str());
}

int check(World& world)
{
   int failed = 0;

   for (const std::string& name : world.map_names())
   {
      std::optional<std::string> error = world.compiled_map(name).error;
      failed += error ? 1 : 0;
      print_line(message(name, ": ", error.value_or("ok")));
   }

   return failed == 0 ? kSuccess : kFailed;
}

int render(World& world, const std::string& name, const std::string& output)
{
   /// Cells of border drawn around the map.
   constexpr int kMargin = 4;
   Compiled<CompiledMap> result = world.compiled_map(name);

   if (result.value == nullptr)
   {
      throw DocumentError(*result.error);
   }

   const CellArea& grid = result.value->grid;
   CellArea area = {grid.x * kChunk - kMargin, grid.y * kChunk - kMargin, grid.w * kChunk + kMargin + kMargin,
                    grid.h * kChunk + kMargin + kMargin};
   png::write(output, map_picture::render(*result.value, area));
   return kSuccess;
}

int edit(World& world, const std::string& map, const std::string& actions)
{
   if (!contains(world.map_names(), map))
   {
      throw DocumentError("the world has no map " + json::repr(map));
   }

   json::Value parsed = json::parse(read_text_file(actions));

   if (parsed.array() == nullptr)
   {
      throw DocumentError("an actions file holds a list of actions");
   }

   MapSession session(world);
   session.listeners.status = print_line;
   session.select_map(map);

   for (const json::Object* action : parsed.array()->objects())
   {
      map_actions::run(session, *action);
   }


   for (const std::string& followed : world.save_all())
   {
      print_line(followed);
   }

   return kSuccess;
}

int dump(World& world)
{
   json::Object maps;

   for (const std::string& name : world.map_names())
   {
      Compiled<CompiledMap> result = world.compiled_map(name);
      maps.set(name, result.value != nullptr ? json::Value(compiled_dump::of(*result.value, world.resolved_map(name)))
                                             : json::Value(*result.error));
   }

   print_line(json::format_flat(maps));
   return kSuccess;
}

int run(const std::vector<std::string>& arguments)
{
   /// Where the arguments are, and how many a command needs.
   enum Position : size_t
   {
      kCommand,
      kFile,
      kSimpleCount,
      kMap = kSimpleCount,
      kOther,
      kMapCount,
   };

   std::string command = arguments.empty() ? "" : arguments[kCommand];
   bool is_simple = (command == "check" || command == "dump") && arguments.size() == kSimpleCount;
   bool is_on_a_map = (command == "render" || command == "edit") && arguments.size() == kMapCount;

   if (command == "regions" && region_commands::run({arguments.begin() + kFile, arguments.end()}))
   {
      return kSuccess;
   }

   if (!is_simple && !is_on_a_map)
   {
      std::fprintf(stderr, "%s\n\n%s\n", kUsage, region_commands::kUsage);
      return kUsageError;
   }

   World world(game_file::world_path(arguments[kFile]));

   if (is_simple)
   {
      return command == "check" ? check(world) : dump(world);
   }

   return (command == "render" ? render : edit)(world, arguments[kMap], arguments[kOther]);
}

} // namespace

int main(int count, char** arguments)
{
   try
   {
      return run({arguments + 1, arguments + count});
   }
   catch (const std::exception& e)
   {
      std::fprintf(stderr, "jasper: %s\n", e.what());
      return kFailed;
   }
}
