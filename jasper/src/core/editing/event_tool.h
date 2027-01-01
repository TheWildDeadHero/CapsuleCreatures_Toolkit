/// @file
/// Places, moves and removes events by clicking on the map, and marks the cells with events.
#pragma once

#include <optional>
#include <string>

#include "editing/map_extra.h"
#include "world_edits/event_edits.h"

namespace jasper
{

/// The event chosen in the Events tab and on the map.
class EventSelection
{
public:
   void choose(const std::string& map, EventKind kind, int index, std::optional<Cell> cell);

   /// The event, if it is still the one chosen on this map.
   /// @param map   the map's name
   /// @param data  its manifest
   std::optional<event_edits::Row> find(const std::string& map, const json::Object& data) const;

private:
   std::optional<EventKind> kind_;
   std::string map_;
   int index_ = 0;

   /// Its cell when it was chosen: after an undo or a removal its number may be another event's.
   std::optional<Cell> cell_;
};

class EventTool : public MapExtra
{
public:
   /// @param selection  shared with the Events tab; it must outlive the tool
   explicit EventTool(EventSelection& selection);

   /// The name of the tool.
   static constexpr const char* kId = "events";

   std::string id() const override;
   std::string title() const override;
   std::string tip() const override;
   bool takes_drags() const override;
   Node settings(std::function<void()> changed) override;
   void apply(const std::vector<Cell>& cells, MapSession& session) override;
   MapMarks marks(const MapSession& session) const override;
   std::optional<std::string> describe(Cell cell, const MapSession& session) const override;

private:
   /// What a click does.
   enum class Action : int
   {
      Place,
      Move,
      Remove,
   };

   void place(Cell cell, MapSession& session);
   void move(Cell cell, MapSession& session);
   void remove(Cell cell, MapSession& session) const;

   EventSelection& selection_;
   Action action_ = Action::Place;
   EventKind kind_ = EventKind::Sign;
};

} // namespace jasper
