/// @file
/// See map_check.h.
#include "world_edits/map_check.h"

#include <set>

#include "collections.h"
#include "errors.h"
#include "text.h"
#include "world_edits/encounter_words.h"
#include "world_edits/event_edits.h"
#include "world_edits/location_edits.h"
#include "world_edits/object_words.h"
#include "world_edits/override_edits.h"
#include "worlds/world.h"

namespace jasper
{

namespace
{

constexpr size_t kShown = 4;
constexpr const char* kError = "error: ";

TextStyle style_of(const std::string& problem)
{
   return problem.starts_with("error")     ? TextStyle::Error
          : problem.starts_with("warning") ? TextStyle::Warning : TextStyle::Muted;
}

} // namespace

MapCheck::MapCheck(World& world, WorldScripts& scripts, EventCheck& events, EngineFinder engine) :
   world_(world), scripts_(scripts), events_(events), engine_(std::move(engine))
{
}

const std::vector<std::string>& MapCheck::problems(const std::string& map)
{
   scripts_.names();
   std::string state = message(map, "|", world_.state(), "|", scripts_.reading());

   if (state != checked_)
   {
      checked_ = std::move(state);

      try
      {
         found_ = find(map);
      }
      catch (const StudioError& e)
      {
         found_ = {kError + std::string(e.what())};
      }
   }

   return found_;
}

std::vector<std::string> MapCheck::find(const std::string& map)
{
   std::vector<std::string> found;

   if (std::optional<std::string> error = encounter_words::error(world_, map))
   {
      found.push_back(kError + *error);
   }

   append(found, encounter_words::problems(world_, map));
   append(found, event_edits::problems(world_, events_.error(), scripts_.names().waiting, {map}));
   append(found, location_problems(map));
   append(found, object_words::problems(world_, events_.error(), object_words::sprites(world_), {map}));
   append(found, override_edits::problems(world_, scripts_, map));
   return distinct(found);
}

std::vector<std::string> MapCheck::location_problems(const std::string& map) const
{
   std::string own = message("info: map ", map, ":");
   std::vector<std::string> all = location_edits::problems(world_, [this]
   {
      return engine_folder::default_page(engine_());
   });
   return kept(all, [&](const std::string& line) { return line.starts_with(kError) || line.starts_with(own); });
}

Node MapCheck::view(const std::vector<std::string>& problems)
{
   std::vector<Node> lines;
   std::string all = join(problems, "\n");

   for (const std::string& problem : problems)
   {
      if (lines.size() == kShown)
      {
         lines.push_back(nodes::label(message("... and ", problems.size() - kShown, " more"), TextStyle::Muted)
                            .with({.tip = all}));
         break;
      }

      lines.push_back(nodes::label(problem, style_of(problem)).with({.tip = all}));
   }

   return nodes::column(std::move(lines));
}

} // namespace jasper
