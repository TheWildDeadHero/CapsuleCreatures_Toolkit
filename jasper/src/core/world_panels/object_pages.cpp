/// @file
/// The event pages of the Objects tab: see objects_panel.h.
#include <algorithm>

#include "compilers/movement_rules.h"
#include "compilers/object_compiler.h"
#include "compilers/route_compiler.h"
#include "json/json_text.h"
#include "text.h"
#include "world_edits/object_checks.h"
#include "world_edits/object_words.h"
#include "world_panels/movement_settings.h"
#include "world_panels/objects_panel.h"
#include "worlds/direction.h"

namespace jasper
{

namespace
{

/// The list's height in lines.
constexpr float kPagesHeight = 6;

/// A page's choice that replaces nothing.
constexpr const char* kKept = "(the object's)";

json::Value name_or_null(const std::string& text)
{
   std::string name = trimmed(text);
   return name.empty() ? json::Value() : json::Value(name);
}

} // namespace

Node ObjectsPanel::pages_view(const Row& row, const std::vector<std::string>& sprites)
{
   json::Array pages = object_edits::pages(row.object);
   int count = static_cast<int>(pages.size());
   page_ = std::clamp(page_, 0, std::max(0, count - 1));
   const json::Object* shown = count > 0 ? pages[static_cast<size_t>(page_)].object() : nullptr;

   ListNode list;
   list.selected = to_text(page_);
   list.select = [this](const std::string& id)
   {
      page_ = static_cast<int>(written_number(id).value_or(0));
      refresh();
   };

   for (int i = 0; i < count; i++)
   {
      const json::Object* page = pages[static_cast<size_t>(i)].object();
      list.entries.push_back(
         {.id = to_text(i), .text = message(i + 1, ". ", page != nullptr ? object_words::describe_page(*page) : "?")});
   }

   return nodes::group("Pages (the last whose conditions all hold applies)", nodes::column({
      Node{std::move(list)}.with({.key = kPages, .height = kPagesHeight}),
      nodes::row({
         nodes::button("Add", [this, row] { add_page(row); })
            .with({.key = kAddPage, .tip = "A page that waits for a flag, or self switch A"}),
         nodes::button("Remove", [this, row] { remove_page(row); })
            .with({.key = kRemovePage, .enabled = shown != nullptr}),
         nodes::button("Up", [this, row] { move_page(row, -1); })
            .with({.tip = "Later pages win over earlier ones", .enabled = page_ > 0}),
         nodes::button("Down", [this, row] { move_page(row, 1); }).with({.enabled = page_ + 1 < count}),
      }),
      shown != nullptr ? std::optional(conditions(row, *shown)) : std::nullopt,
      shown != nullptr ? std::optional(page_form(row, *shown, sprites)) : std::nullopt,
   }));
}

// -- changing ---------------------------------------------------------------------------------------------------------

void ObjectsPanel::add_page(const Row& row)
{
   const std::vector<std::string>& flags = scripts_.names().flags;
   json::Object when = flags.empty() ? json::Object{{"self", "A"}} : json::Object{{"flag", flags.front()}};
   const char* key = row.object.contains("script") ? "script" : "facing";
   int added = 0;

   if (change_map("Add page", [&](json::Object& map)
   {
      added = object_edits::add_page(map, row.index, when, {{key, object_edits::value(row.object, key)}});
   }))
   {
      page_ = added;
      refresh();
   }
}

void ObjectsPanel::remove_page(const Row& row)
{
   change_map("Remove page", [&](json::Object& map) { object_edits::remove_page(map, row.index, page_); });
}

void ObjectsPanel::move_page(const Row& row, int delta)
{
   int place = page_ + delta;

   if (change_map("Move page", [&](json::Object& map) { object_edits::move_page(map, row.index, page_, place); }))
   {
      page_ = place;
      refresh();
   }
}

void ObjectsPanel::set_page_field(const Row& row, const json::Object& page, const std::string& key,
                                  const json::Value& value)
{
   if (page.get(key) != value)
   {
      change_map("Change page", [&](json::Object& map)
      {
         object_edits::set_page(map, row.index, page_, std::nullopt, {{key, value}});
      });
   }
}

// -- conditions -------------------------------------------------------------------------------------------------------

Node ObjectsPanel::conditions(const Row& row, const json::Object& page)
{
   const Names& names = scripts_.names();
   json::Object when = page.child("when") != nullptr ? *page.child("when") : json::Object();
   std::vector<std::string> switches =
      when.text("self") != nullptr ? std::vector{*when.text("self")} : when.texts("self");

   auto set = [this, row, when](const char* key, const json::Value& value)
   {
      if (when.get(key) != value)
      {
         change_map("Change page", [&](json::Object& map)
         {
            object_edits::set_page(map, row.index, page_, json::Object{{key, value}});
         });
      }
   };

   auto name = [&](const std::string& label, const char* key, const std::vector<std::string>& offered)
   {
      return nodes::text_or_pick(label, when.text_or(key, ""), offered, [set, key](const std::string& text)
      {
         set(key, name_or_null(text));
      }).with({.tip = "Empty: none"});
   };

   std::vector<Node> boxes = {nodes::label("While self switches")};

   for (const std::string& letter : object_format::self_switches())
   {
      boxes.push_back(nodes::check(letter, contains(switches, letter), [set, switches, letter](bool is_on)
      {
         std::vector<std::string> changed = switches;
         std::erase(changed, letter);

         if (is_on)
         {
            changed.push_back(letter);
         }

         set("self", json::Array::of(changed));
      }));
   }

   bool has_variable = when.contains("var");

   return nodes::column({
      name("While flag", "flag", names.flags),
      name("While variable", "var", names.variable_names()),
      nodes::row({
         nodes::number("Is at least", when.integer("value", 1), event_format::kLeastValue, event_format::kMostValue,
                       [set](int64_t number) { set("value", number); }).with({.enabled = has_variable}),
         nodes::check("Exactly", when.get("equal") == json::Value(true), [set](bool is_on) { set("equal", is_on); })
            .with({.enabled = has_variable}),
      }),
      nodes::row(std::move(boxes)),
   });
}

// -- the form ---------------------------------------------------------------------------------------------------------

Node ObjectsPanel::page_name(const Row& row, const json::Object& page, const std::string& label, const char* key,
                             const std::vector<std::string>& offered)
{
   return nodes::text_or_pick(label, page.text_or(key, ""), offered, [this, row, page, key](const std::string& text)
   {
      set_page_field(row, page, key, name_or_null(text));
   }).with({.key = kPage + label, .tip = "Empty: the object's"});
}

Node ObjectsPanel::page_choice(const Row& row, const json::Object& page, const std::string& label, const char* key,
                               std::vector<std::string> offered)
{
   offered.insert(offered.begin(), kKept);
   return nodes::choice(label, offered, page.text_or(key, kKept), [this, row, page, key](const std::string& picked)
   {
      set_page_field(row, page, key, picked == kKept ? json::Value() : json::Value(picked));
   }).with({.key = kPage + label});
}

Node ObjectsPanel::page_number(const Row& row, const json::Object& page, const std::string& label, const char* key,
                               int64_t most)
{
   return nodes::number(label + " (0: the object's)", page.integer(key, 0), 0, most,
                        [this, row, page, key](int64_t number)
   {
      set_page_field(row, page, key, number == 0 ? json::Value() : json::Value(number));
   });
}

Node ObjectsPanel::page_form(const Row& row, const json::Object& page, const std::vector<std::string>& sprites)
{
   bool is_hidden = page.get("hidden") == json::Value(true);
   Node hidden = nodes::check("Absent while this page applies", is_hidden, [this, row, page](bool is_on)
   {
      set_page_field(row, page, "hidden", is_on);
   });

   if (is_hidden)
   {
      return hidden;
   }

   return nodes::column({
      hidden,
      page_name(row, page, "Sprite", "sprite", sprites),
      page_choice(row, page, "Facing", "facing", direction::names()),
      page_movement(row, page),
      page_route(row, page),
      page_name(row, page, "Script", "script", scripts_.names().scripts),
      page_choice(row, page, "Trigger", "trigger", object_format::triggers()),
   });
}

Node ObjectsPanel::page_movement(const Row& row, const json::Object& page)
{
   json::Value own = object_edits::value(row.object, "movement");
   std::string movement = json::words(page.get("movement", own));
   bool has_range = page.contains("range");
   const json::Object* options = page.child("options");

   auto set = [this, row, page](const char* key, const json::Value& value) { set_page_field(row, page, key, value); };

   auto set_option = [this, row](const std::string& option, std::optional<bool> is_on)
   {
      change_map("Change page", [&](json::Object& map)
      {
         object_edits::set_option(map, row.index, page_, option, is_on);
      });
   };

   std::vector<Node> fields = {page_choice(row, page, "Movement", "movement", object_checks::movements())};

   if (page.contains("movement"))
   {
      std::vector<Node> settings = movement_settings::view(page, VehicleClass::names(data()),
                                                           [set](const json::Value& value)
      {
         set("movement_args", value);
      });
      fields.insert(fields.end(), settings.begin(), settings.end());
   }

   fields.push_back(nodes::check("Its own range", has_range, [set](bool is_on)
   {
      set("range", is_on ? json::Value(json::Array{1, 1}) : json::Value());
   }).with({.enabled = object_checks::is_ranged(movement)}));

   if (has_range)
   {
      fields.push_back(
         range_fields(page.get("range"), kPage, [set](const json::Value& value) { set("range", value); }));
   }

   fields.push_back(nodes::row({page_number(row, page, "Speed", "speed", route_compiler::kMaxSpeed),
                                page_number(row, page, "Frequency", "frequency", route_compiler::kMaxFrequency)}));
   fields.push_back(nodes::check("Its own options", options != nullptr, [set](bool is_on)
   {
      set("options", is_on ? json::Value(json::Object()) : json::Value());
   }));

   if (options != nullptr)
   {
      fields.push_back(option_boxes(*options, kPage, set_option));
   }

   return nodes::column(std::move(fields));
}

Node ObjectsPanel::page_route(const Row& row, const json::Object& page)
{
   bool has_route = page.contains("route");
   std::string place = message(map_name(), " ", row.name(), " ", page_);

   auto set = [this, row](const char* label, const std::optional<object_edits::Route>& route)
   {
      change_map(label, [&](json::Object& map) { object_edits::set_route(map, row.index, page_, route); });
   };

   auto store = [set](const object_edits::Route& route) { set("Set route", route); };

   return nodes::column({
      nodes::check("Its own move route (movement custom)", has_route, [set](bool is_on)
      {
         set(is_on ? "Set route" : "Remove route",
             is_on ? std::optional(object_edits::Route{object_edits::new_steps()}) : std::nullopt);
      }),
      has_route ? std::optional(page_route_box_.view(page.get("route"), place, route_flags(), store)) : std::nullopt,
   });
}

} // namespace jasper
