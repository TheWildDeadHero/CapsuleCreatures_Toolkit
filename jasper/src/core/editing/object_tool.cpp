/// @file
/// See object_tool.h.
#include "editing/object_tool.h"

#include <array>
#include <ranges>

#include "editing/map_session.h"
#include "text.h"
#include "world_edits/event_edits.h"
#include "world_edits/object_words.h"
#include "worlds/direction.h"

namespace jasper
{

namespace
{

constexpr float kOpacity = 0.55f;
constexpr float kSightOpacity = 0.25f;
constexpr Rgb kObjectColor = {170, 80, 220};
constexpr Rgb kSpotterColor = {230, 40, 40};

/// The way an object faces, by direction.
constexpr std::array<const char*, direction::kNames.size()> kArrows = {"v", "^", "<", ">"};

} // namespace

// -- the choice -------------------------------------------------------------------------------------------------------

void ObjectSelection::choose(const std::string& map, const object_edits::Row& row)
{
   map_ = map;
   index_ = row.index;
   name_ = row.name();
}

std::optional<object_edits::Row> ObjectSelection::find(const std::string& map, const json::Object& data) const
{
   std::optional<object_edits::Row> found = map == map_ ? object_edits::find(data, index_) : std::nullopt;
   return found && found->name() == name_ ? found : std::nullopt;
}

// -- the tool ---------------------------------------------------------------------------------------------------------

ObjectTool::ObjectTool(ObjectSelection& selection) : selection_(selection) {}

std::optional<std::string> ObjectTool::shifted(const std::vector<std::string>& names)
{
   return names.empty() ? std::nullopt
                        : std::optional(message("The numbers of ", join(names, ", "), " went down by one; scripts that "
                                                "name them by number must follow"));
}

std::string ObjectTool::id() const
{
   return kId;
}

std::string ObjectTool::title() const
{
   return "Objects";
}

std::string ObjectTool::tip() const
{
   return "Click a cell: place an object there (fill it in on the Objects tab), move the object chosen there or placed "
          "last, or remove the objects on the cell. O: object, S: spotter, with the way it faces; a spotter's sight is "
          "tinted";
}

bool ObjectTool::takes_drags() const
{
   return false;
}

Node ObjectTool::settings(std::function<void()> changed)
{
   static const std::vector<std::string> kActions = {"Place a new object", "Move the chosen object here",
                                                     "Remove the objects here"};

   return nodes::choice("Click", kActions, kActions[static_cast<size_t>(action_)],
                        [this, changed](const std::string& picked)
   {
      action_ = static_cast<Action>(index_of(kActions, picked));
      changed();
   });
}

void ObjectTool::apply(const std::vector<Cell>& cells, MapSession& session)
{
   if (cells.empty() || session.map() == nullptr)
   {
      return;
   }

   switch (action_)
   {
   case Action::Place:
      place(cells.front(), session);
      break;

   case Action::Move:
      move(cells.front(), session);
      break;

   case Action::Remove:
      remove(cells.front(), session);
      break;
   }
}

void ObjectTool::place(Cell cell, MapSession& session)
{
   int index = 0;

   if (session.edit_map("Add object", [&](json::Object& map) { index = object_edits::add(map, cell); }))
   {
      selection_.choose(*session.map_name(), *object_edits::find(*session.map(), index));
      session.say(message("Object added at ", cell.x, ",", cell.y, ": fill it in on the Objects tab"));
   }
}

void ObjectTool::move(Cell cell, MapSession& session) const
{
   std::optional<object_edits::Row> chosen = selection_.find(*session.map_name(), *session.map());

   if (!chosen)
   {
      session.say("Choose an object of this map first: on the Objects tab, or place one");
      return;
   }

   session.edit_map("Move object", [&](json::Object& map) { object_edits::move(map, chosen->index, cell); });
}

void ObjectTool::remove(Cell cell, MapSession& session) const
{
   std::vector<object_edits::Row> here = object_edits::rows_at(*session.map(), cell);
   std::vector<std::string> after;

   if (here.empty())
   {
      session.say(message("No objects at ", cell.x, ",", cell.y));
      return;
   }

   bool is_done = session.edit_map("Remove objects", [&](json::Object& map)
   {
      // The highest first, so the numbers of the others stay.
      for (const object_edits::Row& row : here | std::views::reverse)
      {
         after = object_edits::remove(map, row.index);
      }
   });

   if (std::optional<std::string> told = shifted(after); is_done && told)
   {
      session.say(*told);
   }
}

MapMarks ObjectTool::marks(const MapSession& session) const
{
   MapMarks sights;
   MapMarks standing;

   if (session.map() == nullptr)
   {
      return sights;
   }

   for (const object_edits::Row& row : object_edits::rows(*session.map()))
   {
      bool is_spotter = object_edits::is_spotter(row.object);

      for (Cell seen : object_edits::sight_cells(row.object))
      {
         sights.try_emplace(seen, MapMark{kSpotterColor, kSightOpacity});
      }

      if (std::optional<Cell> cell = event_edits::cell_of(row.object))
      {
         MapMark& mark = standing.try_emplace(*cell, MapMark{kObjectColor, kOpacity}).first->second;
         mark.color = is_spotter ? kSpotterColor : mark.color;
         mark.text += is_spotter ? "S" : "O";
         mark.text += kArrows.at(static_cast<size_t>(object_edits::facing(row.object)));
      }
   }

   // An object covers another one's sight.
   standing.merge(sights);
   return standing;
}

std::optional<std::string> ObjectTool::describe(Cell cell, const MapSession& session) const
{
   std::vector<std::string> found;

   if (session.map() != nullptr)
   {
      for (const object_edits::Row& row : object_edits::rows_at(*session.map(), cell))
      {
         found.push_back(message("object ", row.index, " ", row.name(), ": ", object_words::describe(row.object)));
      }
   }

   return found.empty() ? std::nullopt : std::optional(join(found, "; "));
}

} // namespace jasper
