/// @file
/// Places, moves and removes objects by clicking on the map, and marks the cells they stand on.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "editing/map_extra.h"
#include "world_edits/object_edits.h"

namespace jasper
{

/// The object chosen in the Objects tab and on the map.
class ObjectSelection
{
public:
   void choose(const std::string& map, const object_edits::Row& row);

   /// The object, if it is still the one chosen on this map.
   /// @param map   the map's name
   /// @param data  its manifest
   std::optional<object_edits::Row> find(const std::string& map, const json::Object& data) const;

private:
   std::string map_;
   int index_ = -1;

   /// Its name when it was chosen: after an undo or a removal its number may be another object's.
   std::string name_;
};

class ObjectTool : public MapExtra
{
public:
   /// @param selection  shared with the Objects tab; it must outlive the tool
   explicit ObjectTool(ObjectSelection& selection);

   /// The name of the tool.
   static constexpr const char* kId = "objects";

   /// What to tell after a removal, as scripts name objects by number; nothing when no number changed.
   /// @param names  the objects whose numbers went down
   static std::optional<std::string> shifted(const std::vector<std::string>& names);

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
   void move(Cell cell, MapSession& session) const;
   void remove(Cell cell, MapSession& session) const;

   ObjectSelection& selection_;
   Action action_ = Action::Place;
};

} // namespace jasper
