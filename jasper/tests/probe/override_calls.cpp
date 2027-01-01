/// @file
/// The edits of a map's override sets, what is wrong with them, and their pictures.
#include "calls.h"
#include "collections.h"
#include "edit_run.h"
#include "errors.h"
#include "world_edits/override_edits.h"
#include "world_edits/world_scripts.h"
#include "worlds/world.h"

namespace jasper::probe
{

using namespace override_edits;

namespace
{

constexpr size_t kThird = 2;
constexpr size_t kFourth = 3;
constexpr size_t kFifth = 4;

/// The open world with the map that is edited.
struct Open
{
   World& world;
   WorldScripts& scripts;
   std::string map;
};

Cell cell_at(const json::Value& value)
{
   const json::Array& both = *value.array();
   return {static_cast<int>(*both[0].integer()), static_cast<int>(*both[1].integer())};
}

std::vector<Cell> cells_at(const json::Value& value)
{
   return mapped(*value.array(), cell_at);
}

json::Value run_step(Open& open, const Arguments& given, const std::string& name)
{
   Document& document = open.world.map(open.map);
   std::string set = given.text(0);

   if (name == "add_set")
   {
      add(open.world, open.map, set, cell_at(given[1]), given.number(kThird), given.name(kFourth));
   }
   else if (name == "remove_set")
   {
      remove(open.world, open.scripts, open.map, set);
   }
   else if (name == "rename_set")
   {
      return count_of(rename(open.world, open.scripts, open.map, set, given.text(1)));
   }
   else if (name == "set_persist")
   {
      set_persistence(document.edit_data(), set, {given.text(1), given.name(kThird), given[kFourth]});
   }
   else if (name == "paint")
   {
      std::optional<Entries> entries;

      if (const json::Array* raw = given[kFifth].array())
      {
         entries = mapped(*raw, [](const json::Value& one) { return *one.integer(); });
      }

      paint(document.edit_data(), set, cells_at(given[1]), given.number(kThird), given.name(kFourth), entries);
   }
   else if (name == "erase")
   {
      return erase(document.edit_data(), set, cells_at(given[1]), given.number(kThird));
   }
   else
   {
      throw DocumentError("no edit " + name);
   }

   return {};
}

} // namespace

json::Value edit_overrides(const json::Object& request)
{
   std::filesystem::path engine = *request.text("engine");
   World world(*request.text("path"));
   WorldScripts scripts(world, [engine] { return engine; });
   Open open = {world, scripts, *request.text("map")};
   Document& document = world.map(open.map);
   json::Array outcome;

   for (const json::Value& step : *request.array("edits"))
   {
      try
      {
         json::Value result;
         document.edit("edit", [&]
         {
            result = run_step(open, Arguments(*step.array(), engine), *(*step.array())[0].text());
         });
         outcome.add(result);
      }
      catch (const StudioError& e)
      {
         outcome.add(json::Object{{"refused", e.what()}});
      }
   }

   outcome.add(json::Array::of(problems(world, scripts, open.map)));

   for (const std::string& name : names(document.data()))
   {
      for (bool is_applied : {true, false})
      {
         std::optional<PixelImage> image = picture(world, open.map, name, is_applied);
         outcome.add(image ? json::Value(digest(*image)) : json::Value());
      }
   }

   world.save_all();
   return outcome;
}

} // namespace jasper::probe
