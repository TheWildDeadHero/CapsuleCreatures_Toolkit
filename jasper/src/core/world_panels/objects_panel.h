/// @file
/// The Objects tab: a map's people, spotters and pickups with a form for the chosen one and its event pages.
///
/// objects_panel.cpp holds the map, the list and the object's form, object_pages.cpp the pages.
#pragma once

#include <functional>
#include <optional>
#include <string>
#include <vector>

#include "editing/object_tool.h"
#include "world_edits/event_check.h"
#include "world_edits/world_scripts.h"
#include "world_panels/map_panel.h"
#include "world_panels/route_box.h"

namespace jasper
{

class ObjectsPanel : public MapPanel
{
public:
   /// What it is given must outlive it.
   /// @param selection  shared with the Objects tool of the Map tab
   ObjectsPanel(World& world, WorldScripts& scripts, ObjectSelection& selection, EventCheck& check);

   /// @name Keys of its controls
   ///@{
   static constexpr const char* kObjects = "object list";
   static constexpr const char* kRemove = "remove object";
   static constexpr const char* kPages = "page list";
   static constexpr const char* kAddPage = "add page";
   static constexpr const char* kRemovePage = "remove page";
   static constexpr const char* kRoute = "route";
   static constexpr const char* kPageRoute = "page route";

   /// A page's controls are named like the object's: their keys start with this.
   static constexpr const char* kPage = "page ";
   ///@}

   Node view() override;

private:
   using Row = object_edits::Row;
   using Names = WorldScripts::Names;

   /// Takes the value a control was set to.
   using SetValue = std::function<void(const json::Value&)>;

   /// Takes a movement option; nothing is the default.
   using SetOption = std::function<void(const std::string& option, std::optional<bool> is_on)>;

   /// @name The map
   ///@{
   Node view_row();
   Node list(const std::optional<Row>& chosen);
   Node buttons(const std::optional<Row>& chosen);
   void choose(int index);
   void add();
   void remove(const Row& chosen);
   ///@}

   /// @name The form of an object
   ///@{
   Node form(const Row& row, const std::vector<std::string>& sprites);
   std::vector<Node> basic_fields(const Row& row, const std::vector<std::string>& sprites);
   std::vector<Node> movement_fields(const Row& row);
   std::vector<Node> action_fields(const Row& row);

   /// An optional name; an empty text takes it away.
   Node optional_name(const Row& row, const std::string& label, const char* key,
                      const std::vector<std::string>& offered);
   Node number_field(const Row& row, const std::string& label, const char* key, int64_t least, int64_t most);
   Node choice_field(const Row& row, const std::string& label, const char* key,
                     const std::vector<std::string>& offered);

   /// Sets fields that differ from what the object has.
   void set(const Row& row, const json::Object& fields);
   void move(const Row& row, Cell cell);
   void rename(const Row& row, const std::string& name);
   ///@}

   /// @name Controls the object's form and its pages share
   ///@{
   /// @param prefix  starts the controls' keys
   static Node range_fields(const json::Value& value, const std::string& prefix, const SetValue& set);
   static Node option_boxes(const json::Object& given, const std::string& prefix, const SetOption& set);

   /// The flags a route may name, or nothing when the scripts don't tell.
   std::optional<std::vector<std::string>> route_flags();
   ///@}

   /// @name Pages (object_pages.cpp)
   ///@{
   Node pages_view(const Row& row, const std::vector<std::string>& sprites);
   Node conditions(const Row& row, const json::Object& page);
   Node page_form(const Row& row, const json::Object& page, const std::vector<std::string>& sprites);

   /// The parts of a page about how it moves.
   Node page_movement(const Row& row, const json::Object& page);
   Node page_route(const Row& row, const json::Object& page);

   /// An optional name of a page; an empty text takes it away.
   Node page_name(const Row& row, const json::Object& page, const std::string& label, const char* key,
                  const std::vector<std::string>& offered);
   Node page_choice(const Row& row, const json::Object& page, const std::string& label, const char* key,
                    std::vector<std::string> offered);
   Node page_number(const Row& row, const json::Object& page, const std::string& label, const char* key, int64_t most);

   void add_page(const Row& row);
   void remove_page(const Row& row);
   void move_page(const Row& row, int delta);

   /// Sets a field of the chosen page when it differs from what the page has.
   void set_page_field(const Row& row, const json::Object& page, const std::string& key, const json::Value& value);
   ///@}

   WorldScripts& scripts_;
   ObjectSelection& selection_;
   EventCheck& check_;
   RouteBox route_box_;
   RouteBox page_route_box_;

   /// The chosen page.
   int page_ = 0;

   /// Where a new object goes: the cell chosen last.
   Cell cell_ = {0, 0};
};

} // namespace jasper
