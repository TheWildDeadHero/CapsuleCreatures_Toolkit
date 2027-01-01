/// @file
/// The world's maps, in their groups or by the worlds tree, with a filter.
#pragma once

#include <functional>
#include <memory>
#include <optional>
#include <set>
#include <string>
#include <vector>

#include <Button.h>
#include <GroupView.h>
#include <Menu.h>
#include <OutlineListView.h>
#include <StringItem.h>
#include <TextControl.h>

#include "editing/map_session.h"
#include "worlds/map_groups.h"
#include "worlds/world_regions.h"

namespace jasper::app
{

/// Where an item of the list belongs.
struct MapListPlace
{
   GroupPath group;                 ///< The group it is, or is in (empty: the top level).
   std::optional<LevelRef> level;   ///< The level of the worlds tree it is, or is in.
};

/// A map, a group or a level of the worlds tree in the list.
class MapItem : public BStringItem
{
public:
   /// What an item stands for.
   enum class Kind
   {
      Map,
      Group,
      Level,
   };

   MapItem(Kind kind, const std::string& name, MapListPlace place, uint32 depth, bool is_expanded);

   Kind kind() const;

   /// The map's, group's or level's name.
   const std::string& name() const;

   const MapListPlace& place() const;

   void DrawItem(BView* owner, BRect frame, bool complete) override;

private:
   Kind kind_;
   std::string name_;
   MapListPlace place_;
};

/// The list itself: it tells its owner about right clicks, opened and closed groups, and maps dragged onto groups and
/// subregions.
class MapOutline : public BOutlineListView
{
public:
   MapOutline();

   /// Called for a right click, with the item under it (or null) and where it was on the screen.
   std::function<void(MapItem*, BPoint)> menu_wanted;

   /// Called when the user opens or closes a group.
   std::function<void(const MapItem&, bool is_expanded)> toggled;

   /// Called when a map is dropped, with the item under it (or null).
   std::function<void(const std::string& map, MapItem*)> dropped;

   void MouseDown(BPoint where) override;
   bool InitiateDrag(BPoint where, int32 index, bool was_selected) override;
   void MessageReceived(BMessage* message) override;

   MapItem* item_at(BPoint where) const;

protected:
   void ExpandOrCollapse(BListItem* item, bool expand) override;
};

/// The filter, the list and its buttons. A right click offers new maps and groups, renaming, removing and moving a map
/// to another group; a map can also be dragged onto one. A world with a worlds tree lists its maps by that instead:
/// worlds, regions and subregions, and a map moves to another subregion.
class MapTree : public BGroupView
{
public:
   MapTree();

   /// Shows a session's maps, or nothing (null).
   void show(MapSession* session);

   void AttachedToWindow() override;
   void MessageReceived(BMessage* message) override;

private:
   void fill();
   void build();

   /// @name Adding a node with its content
   /// @return whether the filter left something of it
   ///@{
   bool add_node(const MapNode& node, const GroupPath& group, uint32 depth);
   bool add_node(const LevelNode& node, const std::optional<LevelRef>& level, uint32 depth);

   /// Adds an item, then what is in it.
   template <typename Children>
   bool add_branch(std::unique_ptr<MapItem> item, const Children& add_children);
   ///@}

   bool add_map_item(const std::string& name, MapListPlace place, uint32 depth);
   bool is_expanded(const MapListPlace& place) const;

   void choose();
   GroupPath chosen_group() const;
   void show_menu(MapItem* clicked, BPoint where);
   void add_moves(BMenu& menu, const MapItem& clicked);
   void move_map(const std::string& map, const GroupPath& target);
   void move_to_subregion(const std::string& map, const std::string& subregion);

   /// Adds an entry to the menu being made.
   void add_action(BMenu& menu, const std::string& label, std::function<void()> action);

   void add_map(const GroupPath& group);
   void add_group(const GroupPath& parent);
   void rename_group(const GroupPath& path);

   MapSession* session_ = nullptr;
   BTextControl* filter_;
   MapOutline* list_;
   BButton* new_group_;
   std::vector<std::unique_ptr<MapItem>> items_;
   std::set<GroupPath> collapsed_groups_;
   std::set<std::string> collapsed_levels_;   ///< As "region north".

   /// True while the list is being filled: groups opened then are not the user's doing.
   bool is_filling_ = false;

   /// The groups, maps and filter the list was built for.
   std::string built_for_;

   /// What the items of the menu shown last do.
   std::vector<std::function<void()>> menu_actions_;
};

} // namespace jasper::app
