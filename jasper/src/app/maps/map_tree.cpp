/// @file
/// See map_tree.h.
#include "maps/map_tree.h"

#include <algorithm>

#include <LayoutBuilder.h>
#include <MenuItem.h>
#include <PopUpMenu.h>
#include <ScrollView.h>
#include <SeparatorItem.h>
#include <StringView.h>
#include <Window.h>

#include "dialogs.h"
#include "icons.h"
#include "json/json_text.h"
#include "panels/icon_names.h"
#include "text.h"

namespace jasper::app
{

namespace
{

constexpr uint32 kFilterChanged = 'jFil';
constexpr uint32 kMapChosen = 'jCho';
constexpr uint32 kNewMap = 'jNMp';
constexpr uint32 kNewGroup = 'jNGr';
constexpr uint32 kMenuAction = 'jAct';
constexpr uint32 kDraggedMap = 'jDrg';

constexpr const char* kMapField = "map";

/// Characters of the list shown at least.
constexpr float kSmallestWidth = 18;

/// How the set of closed levels names one.
std::string key_of(const LevelRef& level)
{
   return message(name_of(level.kind), " ", level.name);
}

/// A text in lower case, for a filter that ignores it.
std::string lower(const std::string& text)
{
   BString lowered(text.c_str());
   lowered.ToLower();
   return lowered.String();
}

} // namespace

// -- items ------------------------------------------------------------------------------------------------------------

MapItem::MapItem(Kind kind, const std::string& name, MapListPlace place, uint32 depth, bool is_expanded) :
   BStringItem(kind == Kind::Level ? message(name, " (", name_of(place.level->kind), ")").c_str() : name.c_str(), depth,
               is_expanded),
   kind_(kind), name_(name), place_(std::move(place))
{
}

MapItem::Kind MapItem::kind() const
{
   return kind_;
}

const std::string& MapItem::name() const
{
   return name_;
}

const MapListPlace& MapItem::place() const
{
   return place_;
}

void MapItem::DrawItem(BView* owner, BRect frame, bool complete)
{
   if (kind_ == Kind::Map)
   {
      BStringItem::DrawItem(owner, frame, complete);
      return;
   }

   // Groups and levels are bold: an empty one has no arrow that would tell it from a map.
   owner->PushState();
   BFont font;
   owner->GetFont(&font);
   font.SetFace(B_BOLD_FACE);
   owner->SetFont(&font, B_FONT_FACE);
   BStringItem::DrawItem(owner, frame, complete);
   owner->PopState();
}

// -- list -------------------------------------------------------------------------------------------------------------

MapOutline::MapOutline() : BOutlineListView("maps")
{
}

MapItem* MapOutline::item_at(BPoint where) const
{
   return static_cast<MapItem*>(ItemAt(IndexOf(where)));
}

void MapOutline::MouseDown(BPoint where)
{
   int32 buttons = Window()->CurrentMessage()->GetInt32("buttons", 0);

   if ((buttons & B_SECONDARY_MOUSE_BUTTON) == 0)
   {
      BOutlineListView::MouseDown(where);
   }
   else if (menu_wanted)
   {
      menu_wanted(item_at(where), ConvertToScreen(where));
   }
}

bool MapOutline::InitiateDrag(BPoint, int32 index, bool)
{
   auto* item = static_cast<MapItem*>(ItemAt(index));

   if (item == nullptr || item->kind() != MapItem::Kind::Map)
   {
      return false;
   }

   BMessage dragged(kDraggedMap);
   dragged.AddString(kMapField, item->name().c_str());
   DragMessage(&dragged, ItemFrame(index), this);
   return true;
}

void MapOutline::MessageReceived(BMessage* message)
{
   // Only this list's own maps can be dropped here.
   if (message->what != kDraggedMap || !message->WasDropped() || message->IsSourceRemote())
   {
      BOutlineListView::MessageReceived(message);
   }
   else if (dropped)
   {
      dropped(message->GetString(kMapField, ""), item_at(ConvertFromScreen(message->DropPoint())));
   }
}

void MapOutline::ExpandOrCollapse(BListItem* item, bool expand)
{
   BOutlineListView::ExpandOrCollapse(item, expand);

   if (toggled)
   {
      toggled(*static_cast<MapItem*>(item), expand);
   }
}

// -- tree -------------------------------------------------------------------------------------------------------------

MapTree::MapTree() :
   BGroupView(B_VERTICAL, B_USE_SMALL_SPACING),
   filter_(new BTextControl("filter", "Filter:", "", new BMessage(kFilterChanged))), list_(new MapOutline()),
   new_group_(new BButton("new group", "New group" B_UTF8_ELLIPSIS, new BMessage(kNewGroup)))
{
   filter_->SetModificationMessage(new BMessage(kFilterChanged));
   list_->SetSelectionMessage(new BMessage(kMapChosen));
   auto* new_map = new BButton("new map", "New map" B_UTF8_ELLIPSIS, new BMessage(kNewMap));
   new_map->SetToolTip("A blank map, in the group chosen in the list");
   show_icon(*new_map, icon_of_button(new_map->Label()));
   show_icon(*new_group_, icon_of_button(new_group_->Label()));
   new_group_->SetToolTip("A map group, inside the group chosen in the list");

   auto* scroller = new BScrollView("map scroller", list_, 0, false, true);
   scroller->SetExplicitMinSize(BSize(be_plain_font->StringWidth("m") * kSmallestWidth, B_SIZE_UNSET));

   BLayoutBuilder::Group<>(this)
      .Add(filter_)
      .Add(scroller)
      .Add(new_map)
      .Add(new_group_);

   list_->menu_wanted = [this](MapItem* clicked, BPoint where) { show_menu(clicked, where); };

   list_->toggled = [this](const MapItem& item, bool is_expanded)
   {
      // While filtering every group left is open, whatever the user chose before.
      if (is_filling_ || !trimmed(filter_->Text()).empty())
      {
         return;
      }

      const auto& [group, level] = item.place();

      if (is_expanded)
      {
         collapsed_groups_.erase(group);
         collapsed_levels_.erase(level ? key_of(*level) : "");
      }
      else if (level)
      {
         collapsed_levels_.insert(key_of(*level));
      }
      else
      {
         collapsed_groups_.insert(group);
      }
   };

   list_->dropped = [this](const std::string& map, MapItem* item)
   {
      MapListPlace place = item != nullptr ? item->place() : MapListPlace();

      if (session_ == nullptr || !world_regions::has_tree(session_->world().file().data()))
      {
         move_map(map, place.group);
      }
      else if (place.level && place.level->kind == LevelKind::Subregion)
      {
         // Only subregions hold maps.
         move_to_subregion(map, place.level->name);
      }
   };
}

void MapTree::AttachedToWindow()
{
   BGroupView::AttachedToWindow();
   filter_->SetTarget(this);
   list_->SetTarget(this);
   static_cast<BButton*>(FindView("new map"))->SetTarget(this);
   new_group_->SetTarget(this);
}

void MapTree::show(MapSession* session)
{
   session_ = session;
   fill();
}

void MapTree::MessageReceived(BMessage* message)
{
   switch (message->what)
   {
   case kFilterChanged:
      fill();
      break;

   case kMapChosen:
      choose();
      break;

   case kNewMap:
      add_map(chosen_group());
      break;

   case kNewGroup:
      add_group(chosen_group());
      break;

   case kMenuAction:
   {
      size_t index = static_cast<size_t>(message->GetInt32("action", -1));

      if (index < menu_actions_.size() && session_ != nullptr)
      {
         menu_actions_[index]();
      }

      break;
   }

   default:
      BGroupView::MessageReceived(message);
      break;
   }
}

void MapTree::fill()
{
   std::string wanted;

   if (session_ != nullptr)
   {
      const World& world = session_->world();
      const json::Object& data = world.file().data();
      wanted = message(filter_->Text(), "|", json::format_flat(data.get("map_groups")), "|",
                       json::format_flat(data.get(WorldTree::kKey)), "|",
                       join(world.map_names(), "|"));
   }

   // A list by the worlds tree shows no groups.
   new_group_->SetEnabled(session_ == nullptr || !world_regions::has_tree(session_->world().file().data()));
   is_filling_ = true;

   // The list is built again only when it differs: every edit comes through here.
   if (wanted != built_for_)
   {
      built_for_ = wanted;
      build();
   }

   auto current = std::find_if(items_.begin(), items_.end(), [this](const auto& item)
   {
      return session_ != nullptr && item->kind() == MapItem::Kind::Map && item->name() == session_->map_name();
   });
   int32 index = current != items_.end() ? list_->IndexOf(current->get()) : -1;

   if (index < 0)
   {
      list_->DeselectAll();
   }
   else if (!list_->IsItemSelected(index))
   {
      list_->Select(index);
      list_->ScrollToSelection();
   }

   is_filling_ = false;
}

void MapTree::build()
{
   // The list does not own its items, so they can go once it is empty.
   list_->MakeEmpty();
   items_.clear();

   if (session_ == nullptr)
   {
      return;
   }

   const World& world = session_->world();
   const json::Object& data = world.file().data();

   if (world_regions::has_tree(data))
   {
      for (const LevelNode& node : world_regions::tree(data, world.map_names()))
      {
         add_node(node, std::nullopt, 0);
      }

      return;
   }

   for (const MapNode& node : map_groups::tree(data, world.map_names()))
   {
      add_node(node, {}, 0);
   }
}

bool MapTree::is_expanded(const MapListPlace& place) const
{
   // While filtering every branch left is open.
   if (!trimmed(filter_->Text()).empty())
   {
      return true;
   }

   return place.level ? !collapsed_levels_.contains(key_of(*place.level)) : !collapsed_groups_.contains(place.group);
}

bool MapTree::add_map_item(const std::string& name, MapListPlace place, uint32 depth)
{
   if (lower(name).find(lower(trimmed(filter_->Text()))) == std::string::npos)
   {
      return false;
   }

   constexpr bool kExpanded = true;
   items_.push_back(std::make_unique<MapItem>(MapItem::Kind::Map, name, std::move(place), depth, kExpanded));
   list_->AddItem(items_.back().get());
   return true;
}

template <typename Children>
bool MapTree::add_branch(std::unique_ptr<MapItem> item, const Children& add_children)
{
   MapItem* added = item.get();
   items_.push_back(std::move(item));
   list_->AddItem(added);

   // A branch without a match goes again; nothing was added after it.
   if (!add_children() && !trimmed(filter_->Text()).empty())
   {
      list_->RemoveItem(added);
      items_.pop_back();
      return false;
   }

   return true;
}

bool MapTree::add_node(const MapNode& node, const GroupPath& group, uint32 depth)
{
   if (!node.is_group())
   {
      return add_map_item(node.name, {group, std::nullopt}, depth);
   }

   MapListPlace place = {*node.path, std::nullopt};
   bool is_open = is_expanded(place);

   return add_branch(std::make_unique<MapItem>(MapItem::Kind::Group, node.name, std::move(place), depth, is_open), [&]
   {
      bool has_content = false;

      for (const MapNode& child : node.children)
      {
         has_content = add_node(child, *node.path, depth + 1) || has_content;
      }

      return has_content;
   });
}

bool MapTree::add_node(const LevelNode& node, const std::optional<LevelRef>& level, uint32 depth)
{
   if (!node.kind)
   {
      return add_map_item(node.name, {{}, level}, depth);
   }

   MapListPlace place = {{}, LevelRef{*node.kind, node.name}};
   std::optional<LevelRef> own = place.level;
   bool is_open = is_expanded(place);

   return add_branch(std::make_unique<MapItem>(MapItem::Kind::Level, node.name, std::move(place), depth, is_open), [&]
   {
      bool has_content = false;

      for (const LevelNode& child : node.children)
      {
         has_content = add_node(child, own, depth + 1) || has_content;
      }

      return has_content;
   });
}

void MapTree::choose()
{
   auto* item = static_cast<MapItem*>(list_->ItemAt(list_->CurrentSelection()));

   if (session_ != nullptr && item != nullptr && item->kind() == MapItem::Kind::Map &&
       item->name() != session_->map_name())
   {
      session_->select_map(item->name());

      // A map that cannot be opened is not shown, so the list goes back to the one that is.
      fill();
   }
}

GroupPath MapTree::chosen_group() const
{
   auto* item = static_cast<MapItem*>(list_->ItemAt(list_->CurrentSelection()));
   return item != nullptr ? item->place().group : GroupPath();
}

// -- menu -------------------------------------------------------------------------------------------------------------

void MapTree::show_menu(MapItem* clicked, BPoint where)
{
   if (session_ == nullptr)
   {
      return;
   }

   MapListPlace place = clicked != nullptr ? clicked->place() : MapListPlace();
   GroupPath group = place.group;
   std::string where_to = group.empty() ? "" : " in " + group.back();
   auto* menu = new BPopUpMenu("maps", false, false);
   menu_actions_.clear();
   add_action(*menu, message("New map", where_to, B_UTF8_ELLIPSIS), [this, group] { add_map(group); });

   if (!world_regions::has_tree(session_->world().file().data()))
   {
      add_action(*menu, message("New group", where_to, B_UTF8_ELLIPSIS), [this, group] { add_group(group); });
   }

   if (clicked != nullptr && clicked->kind() == MapItem::Kind::Group)
   {
      menu->AddItem(new BSeparatorItem());
      add_action(*menu, "Rename group" B_UTF8_ELLIPSIS, [this, group] { rename_group(group); });
      add_action(*menu, "Remove group (keeps its maps)", [this, group]
      {
         session_->edit_groups("Remove group", [&](json::Object& world) { map_groups::remove(world, group); });
      });
   }
   else if (clicked != nullptr && clicked->kind() == MapItem::Kind::Map)
   {
      menu->AddItem(new BSeparatorItem());
      add_moves(*menu, *clicked);
   }

   menu->SetTargetForItems(this);
   menu->SetAsyncAutoDestruct(true);
   menu->Go(where, true, true, true);
}

void MapTree::add_action(BMenu& menu, const std::string& label, std::function<void()> action)
{
   auto* chosen = new BMessage(kMenuAction);
   chosen->AddInt32("action", static_cast<int32>(menu_actions_.size()));
   menu_actions_.push_back(std::move(action));
   menu.AddItem(new BMenuItem(label.c_str(), chosen));
}

void MapTree::add_moves(BMenu& menu, const MapItem& clicked)
{
   auto* moves = new BMenu("Move to");
   std::string map = clicked.name();
   const auto& [group, level] = clicked.place();
   std::vector<GroupPath> groups = {{}};

   for (const auto& item : items_)
   {
      const MapListPlace& target = item->place();

      if (item->kind() == MapItem::Kind::Group)
      {
         groups.push_back(target.group);
      }
      else if (item->kind() == MapItem::Kind::Level && target.level->kind == LevelKind::Subregion &&
               target.level != level)
      {
         add_action(*moves, item->name(), [this, map, name = item->name()] { move_to_subregion(map, name); });
      }
   }

   std::sort(groups.begin(), groups.end());

   for (const GroupPath& target : groups)
   {
      if (target != group && !level)
      {
         add_action(*moves, target.empty() ? "No group" : join(target, " / "),
                    [this, map, target] { move_map(map, target); });
      }
   }

   moves->SetTargetForItems(this);
   moves->SetEnabled(moves->CountItems() > 0);
   menu.AddItem(moves);
}

void MapTree::move_to_subregion(const std::string& map, const std::string& subregion)
{
   if (session_ != nullptr)
   {
      session_->edit_groups("Move map", [&](json::Object& world) { world_regions::move_map(world, map, subregion); });
   }
}

void MapTree::move_map(const std::string& map, const GroupPath& target)
{
   if (session_ != nullptr)
   {
      session_->edit_groups("Move map", [&](json::Object& world) { map_groups::move_map(world, map, target); });
   }
}

void MapTree::add_map(const GroupPath& group)
{
   if (session_ == nullptr)
   {
      return;
   }

   dialogs::ask_name(*Window(), "New map", "Name", "", [this, group](const std::string& name)
   {
      if (session_ == nullptr)
      {
         return;
      }

      std::vector<std::string> offered = session_->world().tileset_names();

      if (offered.empty())
      {
         session_->add_map(name, {}, group);
         return;
      }

      dialogs::ask_names(*Window(), "New map", "Tilesets this map draws from:", offered, {offered.front()},
                         [this, name, group](const std::vector<std::string>& tilesets)
      {
         if (session_ != nullptr)
         {
            session_->add_map(name, tilesets, group);
         }
      });
   });
}

void MapTree::add_group(const GroupPath& parent)
{
   if (session_ == nullptr)
   {
      return;
   }

   dialogs::ask_name(*Window(), "New group", "Group name", "", [this, parent](const std::string& name)
   {
      if (session_ != nullptr)
      {
         session_->edit_groups("New group", [&](json::Object& world) { map_groups::add(world, parent, name); });
      }
   });
}

void MapTree::rename_group(const GroupPath& path)
{
   dialogs::ask_name(*Window(), "Rename group", "Group name", path.back(), [this, path](const std::string& name)
   {
      if (session_ != nullptr && name != path.back())
      {
         session_->edit_groups("Rename group", [&](json::Object& world) { map_groups::rename(world, path, name); });
      }
   });
}

} // namespace jasper::app
