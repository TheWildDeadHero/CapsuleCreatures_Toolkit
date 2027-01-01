/// @file
/// See event_tool.h.
#include "editing/event_tool.h"

#include <algorithm>
#include <array>
#include <ranges>

#include "editing/map_session.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr float kOpacity = 0.5f;

/// How an event of each kind is marked, in the order of event_edits::kKinds.
struct Style
{
   const char* letter;
   Rgb color;
};

constexpr std::array<Style, event_edits::kKinds.size()> kStyles = {{
   {"W", {60, 120, 255}}, {"T", {255, 150, 30}}, {"S", {40, 200, 90}},
}};

/// Follows the letter of a warp whose destination the game decides.
constexpr const char* kDynamicMark = "?";

std::string letter_of(const event_edits::Row& row)
{
   std::string letter = kStyles[static_cast<size_t>(row.kind)].letter;

   if (row.kind != EventKind::Warp)
   {
      return letter;
   }

   // Warps that are not fired by a step or a press have letters of their own.
   std::string trigger = event_edits::trigger_of(row.event);
   letter = trigger == event_edits::kDoor      ? "D"
            : trigger == event_edits::kArrow   ? "A"
            : trigger == event_edits::kLanding ? "L"
                                               : letter;
   return letter + (row.event.get("to").is(event_format::kDynamic) ? kDynamicMark : "");
}

} // namespace

// -- the choice -------------------------------------------------------------------------------------------------------

void EventSelection::choose(const std::string& map, EventKind kind, int index, std::optional<Cell> cell)
{
   map_ = map;
   kind_ = kind;
   index_ = index;
   cell_ = cell;
}

std::optional<event_edits::Row> EventSelection::find(const std::string& map, const json::Object& data) const
{
   if (!kind_ || map != map_)
   {
      return std::nullopt;
   }

   std::vector<json::Object> events = event_edits::events(data, *kind_);
   bool is_there = index_ >= 0 && static_cast<size_t>(index_) < events.size();

   if (!is_there || event_edits::cell_of(events[static_cast<size_t>(index_)]) != cell_)
   {
      return std::nullopt;
   }

   return event_edits::Row{*kind_, index_, events[static_cast<size_t>(index_)]};
}

// -- the tool ---------------------------------------------------------------------------------------------------------

EventTool::EventTool(EventSelection& selection) : selection_(selection) {}

std::string EventTool::id() const
{
   return kId;
}

std::string EventTool::title() const
{
   return "Events";
}

std::string EventTool::tip() const
{
   return "Click a cell: place a warp, trigger or sign there (fill it in on the Events tab), move the event chosen "
          "there or placed last, or remove the events on the cell. W: warp (D: door, A: arrow, L: a landing only, ?: "
          "the game decides where to), T: trigger, S: sign";
}

bool EventTool::takes_drags() const
{
   return false;
}

Node EventTool::settings(std::function<void()> changed)
{
   static const std::vector<std::string> kActions = {"Place a new", "Move the chosen event here",
                                                     "Remove the events here"};
   std::vector<std::string> kinds;
   std::ranges::transform(event_edits::kKinds, std::back_inserter(kinds), event_edits::word);

   return nodes::row({
      nodes::choice("Click", kActions, kActions[static_cast<size_t>(action_)],
                    [this, changed](const std::string& picked)
      {
         action_ = static_cast<Action>(index_of(kActions, picked));
         changed();
      }),
      nodes::choice("Event", kinds, event_edits::word(kind_), [this, changed, kinds](const std::string& picked)
      {
         kind_ = event_edits::kKinds.at(static_cast<size_t>(index_of(kinds, picked)));
         changed();
      }).with({.enabled = action_ == Action::Place}),
   });
}

void EventTool::apply(const std::vector<Cell>& cells, MapSession& session)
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

void EventTool::place(Cell cell, MapSession& session)
{
   std::string word = event_edits::word(kind_);
   int index = 0;

   if (session.edit_map("Add " + word, [&](json::Object& map) { index = event_edits::add(map, kind_, cell); }))
   {
      selection_.choose(*session.map_name(), kind_, index, cell);
      session.say(message(word, " added at ", cell.x, ",", cell.y, ": fill it in on the Events tab"));
   }
}

void EventTool::move(Cell cell, MapSession& session)
{
   std::optional<event_edits::Row> chosen = selection_.find(*session.map_name(), *session.map());

   if (!chosen)
   {
      session.say("Choose an event of this map first: on the Events tab, or place one");
      return;
   }

   bool is_moved = session.edit_map("Move " + event_edits::word(chosen->kind), [&](json::Object& map)
   {
      event_edits::move(map, chosen->kind, chosen->index, cell);
   });

   if (is_moved)
   {
      selection_.choose(*session.map_name(), chosen->kind, chosen->index, cell);
   }
}

void EventTool::remove(Cell cell, MapSession& session) const
{
   std::vector<event_edits::Row> here = event_edits::rows_at(*session.map(), cell);

   if (here.empty())
   {
      session.say(message("No events at ", cell.x, ",", cell.y));
      return;
   }

   session.edit_map("Remove events", [&](json::Object&)
   {
      // The highest first, so the numbers of the others stay.
      for (const event_edits::Row& row : here | std::views::reverse)
      {
         event_edits::remove(session.world(), *session.map_name(), row.kind, row.index);
      }
   });
}

MapMarks EventTool::marks(const MapSession& session) const
{
   MapMarks marks;

   if (session.map() == nullptr)
   {
      return marks;
   }

   for (const event_edits::Row& row : event_edits::rows(*session.map()))
   {
      if (std::optional<Cell> cell = event_edits::cell_of(row.event))
      {
         // Events that share a cell show all their letters in the first one's color.
         Rgb color = kStyles[static_cast<size_t>(row.kind)].color;
         marks.try_emplace(*cell, MapMark{color, kOpacity}).first->second.text += letter_of(row);
      }
   }

   return marks;
}

std::optional<std::string> EventTool::describe(Cell cell, const MapSession& session) const
{
   std::vector<std::string> found;

   if (session.map() != nullptr)
   {
      for (const event_edits::Row& row : event_edits::rows_at(*session.map(), cell))
      {
         found.push_back(message(event_edits::word(row.kind), " ", row.index, ": ",
                                 event_edits::describe(row.kind, row.event)));
      }
   }

   return found.empty() ? std::nullopt : std::optional(join(found, "; "));
}

} // namespace jasper
