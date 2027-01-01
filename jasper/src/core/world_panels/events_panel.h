/// @file
/// The Events tab: a map's warps, triggers and signs with a form for the chosen one, its area, and the world's scripts
/// manifest and step hooks.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "editing/event_tool.h"
#include "world_edits/event_check.h"
#include "world_edits/world_scripts.h"
#include "world_panels/map_panel.h"

namespace jasper
{

class EventsPanel : public MapPanel
{
public:
   /// What it is given must outlive it.
   /// @param selection  shared with the Events tool of the Map tab
   EventsPanel(World& world, WorldScripts& scripts, EventSelection& selection, EventCheck& check);

   /// @name Keys of its controls
   ///@{
   static constexpr const char* kEvents = "event list";
   static constexpr const char* kRemove = "remove event";
   static constexpr const char* kHooks = "hooks";
   static constexpr const char* kAddHook = "add hook";
   static constexpr const char* kRemoveHook = "remove hook";
   ///@}

   Node view() override;

private:
   using Row = event_edits::Row;

   Node problems_view();

   /// @name The map
   ///@{
   Node map_row();
   Node list(const std::optional<Row>& chosen);
   Node buttons(const std::optional<Row>& chosen);
   void choose(EventKind kind, int index, std::optional<Cell> cell);
   void add(EventKind kind);
   void remove(const Row& chosen);
   ///@}

   /// @name The form of an event
   ///@{
   Node form(const Row& chosen);
   std::vector<Node> warp_fields(const Row& row);
   std::vector<Node> trigger_fields(const Row& row);
   std::vector<Node> sign_fields(const Row& row);

   /// An optional name; an empty text takes it away.
   Node name_field(const Row& row, const std::string& label, const char* key, const std::vector<std::string>& offered);

   /// A choice whose first option stands for a field left out.
   Node choice_field(const Row& row, const std::string& label, const char* key, std::vector<std::string> options);

   /// Sets fields that differ from what the event has.
   void set(const Row& row, const json::Object& fields);
   void move(const Row& row, Cell cell);
   ///@}

   /// @name The world
   ///@{
   Node world_view();
   void choose_scripts();
   void add_hook();
   void remove_hook();
   ///@}

   WorldScripts& scripts_;
   EventSelection& selection_;
   EventCheck& check_;

   /// The chosen step hook (empty: none).
   std::string hook_;

   /// Where a new event goes: the cell chosen last.
   Cell cell_ = {0, 0};
};

} // namespace jasper
