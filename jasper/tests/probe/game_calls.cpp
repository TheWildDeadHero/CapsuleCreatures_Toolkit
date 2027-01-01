/// @file
/// What the Studio menu makes: new games, copies of samples, and worlds of games.
#include "calls.h"
#include "documents/document.h"
#include "errors.h"
#include "games/game_world.h"
#include "games/samples.h"
#include "games/starter_scene.h"
#include "games/templates.h"
#include "games/world_import.h"
#include "worlds/map_format.h"

namespace jasper::probe
{

namespace
{

template <typename T>
const T& named(const std::vector<T>& found, const std::string& id)
{
   for (const T& one : found)
   {
      if (one.id == id)
      {
         return one;
      }
   }

   throw DocumentError("nothing of that name was found");
}

} // namespace

json::Value make_game(const json::Object& request)
{
   std::filesystem::path engine = request.text_or("engine", "");
   ProgramFiles program = ProgramFiles::in(request.text_or("program", ""));
   std::string what = request.text_or("do", "");
   std::string id = request.text_or("id", "");
   std::filesystem::path folder = request.text_or("folder", "");
   std::string name = request.text_or("name", "");

   if (what == "names")
   {
      return json::Array{starter_scene::build_name(name), starter_scene::rom_title(name),
                         starter_scene::title_text(name)};
   }

   if (what == "list")
   {
      json::Array labels;

      for (const templates::Template& one : templates::discover(program, engine).templates)
      {
         labels.add(one.label());
      }

      for (const samples::Sample& one : samples::discover(engine).samples)
      {
         labels.add(one.name);
      }

      return labels;
   }

   std::filesystem::path made =
      what == "sample" ? samples::copy(named(samples::discover(engine).samples, id), folder, name, {engine})
                       : templates::new_game(folder, named(templates::discover(program, engine).templates, id), name,
                                             program, engine);
   return made.lexically_relative(folder).generic_string();
}

json::Value add_world(const json::Object& request)
{
   std::filesystem::path engine = request.text_or("engine", "");
   std::unique_ptr<Document> project = Document::open(request.text_or("project", ""), kProjectSchema);

   if (request.text("source") == nullptr)
   {
      return json::Array::of(game_world::create(*project, engine, false));
   }

   std::filesystem::path source = request.text_or("source", "");
   game_world::Choice chosen = {request.texts("maps"), request.texts("tilesets")};
   game_world::Plan plan = game_world::plan(*project, source);
   std::vector<std::string> described;

   if (plan.action == game_world::Action::Import)
   {
      World origin(source);
      described = world_import::describe(
         world_import::plan(*game_world::target_world(*project, plan), origin, chosen.maps, chosen.tilesets));
   }

   return json::Array{json::Array::of(described),
                      json::Array::of(game_world::run(*project, source, chosen, [engine] { return engine; }))};
}

} // namespace jasper::probe
