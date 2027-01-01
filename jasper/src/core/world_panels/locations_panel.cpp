/// @file
/// See locations_panel.h.
#include "world_panels/locations_panel.h"

#include <algorithm>
#include <utility>

#include "compilers/colors.h"
#include "compilers/world_tree.h"
#include "files.h"
#include "text.h"
#include "world_edits/location_edits.h"

namespace jasper
{

namespace
{

/// @name Sizes, in characters and lines
///@{
constexpr float kStylesWidth = 52;
constexpr float kListHeight = 8;
constexpr float kSequencesHeight = 5;
///@}

constexpr const char* kNone = "";
constexpr const char* kNoPreview = "no preview";

/// A color's field and what its label calls it.
struct ColorField
{
   const char* key;
   const char* label;
};

constexpr std::array<ColorField, location_edits::kColors.size()> kColorFields = {
   {{"ink", "Ink"}, {"shadow", "Shadow"}, {"fill", "Fill"}, {"border", "Border"}}};

/// A field's text as a value; an empty one takes the field away.
json::Value optional_text(const std::string& text)
{
   std::string wanted = trimmed(text);
   return wanted.empty() ? json::Value() : json::Value(wanted);
}

/// A choice of a list that may be none.
std::optional<std::string> chosen_or_none(const std::string& name)
{
   return name == kNone ? std::nullopt : std::optional(name);
}

/// Names with an entry for none before them.
std::vector<std::string> with_none(std::vector<std::string> names)
{
   names.insert(names.begin(), kNone);
   return names;
}

} // namespace

LocationsPanel::LocationsPanel(World& world, EngineFinder engine)
   : WorldPanel(world), engine_(std::move(engine))
{
}

void LocationsPanel::appear(const std::optional<std::string>& map)
{
   if (does_follow_map_ && map)
   {
      map_name_ = *map;
   }
}

void LocationsPanel::update()
{
   std::vector<std::string> maps = world().map_names();
   style_ = location_edits::styles(data()).contains(style_) ? style_ : "";
   key_ = location_edits::locations(data()).contains(key_) ? key_ : "";
   sequence_ = sequence_ < static_cast<int>(location_edits::sequences(data(), key_).size()) ? sequence_ : -1;

   if (!contains(maps, map_name_))
   {
      map_name_ = maps.empty() ? "" : maps.front();
   }

   std::string state = std::to_string(world().file().revision());

   for (const std::string& map : maps)
   {
      state += "|" + location_edits::location_of(world(), map);
   }

   if (state != checked_)
   {
      checked_ = state;
      problems_ = location_edits::problems(world(), [this] { return engine_folder::default_page(engine_()); });
   }
}

Node LocationsPanel::view()
{
   update();

   auto set_transition = [this](const std::string& name)
   {
      change("Set transition", [&](json::Object& data) { location_edits::set_transition(data, name); });
   };

   Node world_box = nodes::group("World", nodes::choice("Warp transition", {kTransitions.begin(), kTransitions.end()},
                                                        location_edits::transition(data()), set_transition)
      .with({.tip = "The transition of warps that name none (the Events tab sets a warp's own)"}));

   Node left = nodes::scroll(nodes::column({std::move(world_box), styles_view()}));
   Node right = nodes::scroll(nodes::column({map_view(), locations_view(), problems_view()}));
   return nodes::split(true, {left.with({.width = kStylesWidth}), right.with({.fills = true})})
      .with({.fills = true});
}

Node LocationsPanel::problems_view() const
{
   std::vector<Node> lines;

   for (const std::string& problem : problems_)
   {
      lines.push_back(nodes::label(problem, problem.starts_with("error") ? TextStyle::Error : TextStyle::Muted));
   }

   if (lines.empty())
   {
      lines.push_back(nodes::label("No location problems.", TextStyle::Muted));
   }

   return nodes::column(std::move(lines));
}

void LocationsPanel::ask_file(const std::string& title, const char* ending,
                              std::function<void(std::string)> then) const
{
   std::filesystem::path folder = world().file().path().parent_path();

   open_file({title, {ending}, folder}, [folder, then = std::move(then)](const std::filesystem::path& path)
   {
      then(relative_path(path, folder));
   });
}

// -- banner styles ----------------------------------------------------------------------------------------------------

Node LocationsPanel::styles_view()
{
   ListNode shown;

   for (const auto& [name, style] : location_edits::styles(data()))
   {
      shown.entries.push_back({name, message(name, ": ", location_edits::describe_style(style))});
   }

   shown.selected = style_;
   shown.select = [this](const std::string& name)
   {
      style_ = name;
      refresh();
   };

   auto remove_chosen = [this]
   {
      change("Remove banner style", [this](json::Object& data) { location_edits::remove_style(data, style_); });
   };

   return nodes::group("Banner styles", nodes::column({
      Node{std::move(shown)}.with({.key = kStyles, .height = kListHeight}),
      nodes::row({
         nodes::button("Add...", [this] { add_style(); }).with({.key = kAddStyle}),
         nodes::button("Remove", remove_chosen)
            .with({.key = kRemoveStyle, .tip = "Only a style no location uses", .enabled = !style_.empty()}),
      }),
      style_form(),
   }));
}

std::optional<Node> LocationsPanel::style_form()
{
   json::Object styles = location_edits::styles(data());
   const json::Object* found = styles.child(style_);

   if (found == nullptr)
   {
      return std::nullopt;
   }

   const json::Object& style = *found;
   const json::Object& defaults = location_edits::style_defaults();

   auto set_text = [this](const char* field)
   {
      return [this, field](const std::string& text) { set_style(field, optional_text(text)); };
   };

   auto number = [&](const char* label, const char* field, int most)
   {
      int64_t value = style.integer(field, defaults.integer(field, 1));
      return nodes::number(label, value, 1, most, [this, field](int64_t given) { set_style(field, given); });
   };

   auto choose_frame = [this]
   {
      ask_file("Banner frame (24x24)", "png", [this](const std::string& path) { set_style("frame", path); });
   };

   std::vector<Node> items = {
      nodes::text("Name", style_, [this](const std::string& text) { rename_style(trimmed(text)); })
         .with({.key = kStyleName}),
      nodes::row({
         nodes::text("Frame", style.text_or("frame", ""), set_text("frame"))
            .with({.tip = "A 24x24 PNG (3x3 tiles: corners, edges, interior), relative to the world file; its pixels "
                          "in the fill color become the text background. Empty: a plain box in the colors",
                   .fills = true}),
         nodes::button("Choose...", choose_frame).with({.tip = "Choose the frame image"}),
      }),
   };

   for (const ColorField& color : kColorFields)
   {
      items.push_back(nodes::row({
         nodes::text(color.label, style.text_or(color.key, ""), set_text(color.key))
            .with({.tip = message("Empty: ", defaults.text_or(color.key, "")), .fills = true}),
         nodes::button("Pick...", [this, field = color.key] { pick_color(field); })
            .with({.key = message("pick ", color.key)}),
      }));
   }

   items.push_back(number("Shown for (frames)", "frames", location_edits::kMaxFrames));
   items.push_back(number("Slides in (frames)", "slide", location_edits::kMaxSlide));
   return nodes::column(std::move(items));
}

void LocationsPanel::set_style(const std::string& field, const json::Value& value)
{
   json::Object styles = location_edits::styles(data());
   const json::Object* style = styles.child(style_);
   const json::Value& standard = location_edits::style_defaults().get(field);

   // A field without a value holds the default already.
   if (style == nullptr || style->get(field, standard) == (value.is_null() ? standard : value))
   {
      refresh();
      return;
   }

   change("Change banner style", [&](json::Object& data)
   {
      location_edits::set_style(data, style_, json::Object{{field, value}});
   });
}

void LocationsPanel::pick_color(const std::string& field)
{
   json::Object styles = location_edits::styles(data());

   if (const json::Object* style = styles.child(style_))
   {
      json::Value now = style->get(field, location_edits::style_defaults().get(field));
      ask_color("Banner " + field, Rgb::parse(now).value_or(Rgb{}), [this, field](Rgb color)
      {
         set_style(field, color.text());
      });
   }
}

void LocationsPanel::add_style()
{
   ask_text("Banner style", "Name:", "", [this](const std::string& name)
   {
      if (!name.empty() &&
          change("Add banner style", [&](json::Object& data) { location_edits::add_style(data, name); }))
      {
         style_ = name;
         refresh();
      }
   });
}

void LocationsPanel::rename_style(const std::string& name)
{
   if (!name.empty() && name != style_ &&
       change("Rename banner style", [&](json::Object& data) { location_edits::rename_style(data, style_, name); }))
   {
      style_ = name;
   }

   refresh();
}

// -- the map ----------------------------------------------------------------------------------------------------------

Node LocationsPanel::map_view()
{
   bool can_open = !map_name_.empty() && !world().map_problem(map_name_);

   auto show_map = [this](const std::string& name)
   {
      does_follow_map_ = false;
      map_name_ = name;
      refresh();
   };

   auto follow = [this](bool does_follow)
   {
      does_follow_map_ = does_follow;
      refresh();
   };

   return nodes::group("Map", nodes::column({
      nodes::row({
         nodes::choice("Map", world().map_names(), map_name_, show_map).with({.fills = true}),
         nodes::check("Follow the Map tab", does_follow_map_, follow),
      }),
      nodes::choice("Location", with_none(location_edits::locations(data()).keys()),
                    location_edits::location_of(world(), map_name_),
                    [this](const std::string& location) { set_map_location(location); })
         .with({.enabled = can_open}),
   }));
}

void LocationsPanel::set_map_location(const std::string& location)
{
   if (location != location_edits::location_of(world(), map_name_))
   {
      change("Set location", world().map(map_name_), [&](json::Object& map)
      {
         location_edits::set_location(map, data(), chosen_or_none(location));
      });
   }
}

// -- locations --------------------------------------------------------------------------------------------------------

Node LocationsPanel::locations_view()
{
   ListNode shown;

   for (const auto& [key, location] : location_edits::locations(data()))
   {
      shown.entries.push_back({key, message(key, ": ", location_edits::describe(location))});
   }

   shown.selected = key_;
   shown.select = [this](const std::string& key)
   {
      key_ = key;
      sequence_ = -1;
      refresh();
   };

   auto remove_chosen = [this]
   {
      edit("Remove location", world().file(), [this] { location_edits::remove(world(), key_); });
   };

   return nodes::group("Locations", nodes::column({
      Node{std::move(shown)}.with({.key = kLocations, .height = kListHeight}),
      nodes::row({
         nodes::button("Add...", [this] { add_location(); }).with({.key = kAddLocation}),
         nodes::button("Remove", remove_chosen)
            .with({.key = kRemoveLocation, .tip = "Its maps are in no location afterwards",
                   .enabled = !key_.empty()}),
      }),
      location_form(),
   }));
}

std::optional<Node> LocationsPanel::location_form()
{
   json::Object locations = location_edits::locations(data());
   const json::Object* location = locations.child(key_);

   if (location == nullptr)
   {
      return std::nullopt;
   }

   std::string name = location->text_or("name", "");
   std::string banner = location->text_or("banner", kNone);
   const json::Object* preview = location->child("preview");
   std::string show = preview != nullptr ? preview->text_or("show", location_edits::kAlways) : kNoPreview;

   auto set_name = [this, name](const std::string& text)
   {
      if (text != name)
      {
         change("Change location", [&](json::Object& data) { location_edits::set_name(data, key_, text); });
      }
   };

   auto set_banner = [this, banner](const std::string& style)
   {
      if (style != banner)
      {
         change("Change location", [&](json::Object& data)
         {
            location_edits::set_banner(data, key_, chosen_or_none(style));
         });
      }
   };

   auto set_preview = [this](const std::string& chosen)
   {
      change("Change preview", [&](json::Object& data)
      {
         location_edits::set_preview(data, key_, chosen == kNoPreview ? std::nullopt : std::optional(chosen));
      });
   };

   return nodes::column({
      nodes::text("Key", key_, [this](const std::string& text) { rename_location(trimmed(text)); })
         .with({.tip = "What maps name; renaming it changes them too"}),
      nodes::text("Banner text", name, set_name),
      nodes::choice("Banner style", with_none(location_edits::styles(data()).keys()), banner, set_banner),
      nodes::choice("Preview", {kNoPreview, location_edits::kAlways, location_edits::kFirst}, show, set_preview)
         .with({.tip = "always: every time the player enters the location; first: on the first visit"}),
      sequences_view(),
   });
}

void LocationsPanel::add_location()
{
   ask_text("Location", "Key (what maps name):", "", [this](const std::string& key)
   {
      if (key.empty())
      {
         return;
      }

      ask_text("Location", "Banner text:", "", [this, key](const std::string& name)
      {
         std::vector<std::string> styles = location_edits::styles(data()).keys();
         std::optional<std::string> banner = styles.empty() ? std::nullopt : std::optional(styles.front());

         if (!name.empty() &&
             change("Add location", [&](json::Object& data) { location_edits::add(data, key, name, banner); }))
         {
            key_ = key;
            sequence_ = -1;
            refresh();
         }
      });
   });
}

void LocationsPanel::rename_location(const std::string& key)
{
   if (!key.empty() && key != key_ &&
       edit("Rename location", world().file(), [&] { location_edits::rename(world(), key_, key); }))
   {
      key_ = key;
   }

   refresh();
}

// -- previews ---------------------------------------------------------------------------------------------------------

Node LocationsPanel::sequences_view()
{
   json::Array entries = location_edits::sequences(data(), key_);
   const json::Object* chosen = sequence_ >= 0 ? entries[static_cast<size_t>(sequence_)].object() : nullptr;
   ListNode shown;

   for (const json::Value& entry : entries)
   {
      shown.entries.push_back({to_text(shown.entries.size()), location_edits::describe_sequence(entry)});
   }

   shown.selected = sequence_ >= 0 ? to_text(sequence_) : "";
   shown.select = [this](const std::string& id)
   {
      sequence_ = id.empty() ? -1 : std::stoi(id);
      refresh();
   };

   auto add_file = [this]
   {
      ask_file("Preview sequence", "json", [this](const std::string& file)
      {
         change("Add preview sequence", [&](json::Object& data) { location_edits::add_sequence(data, key_, file); });
      });
   };

   auto remove_chosen = [this]
   {
      change("Remove preview sequence", [this](json::Object& data)
      {
         location_edits::remove_sequence(data, key_, sequence_);
      });
   };

   return nodes::column({
      nodes::label("Preview sequences (the last whose conditions all hold plays)"),
      Node{std::move(shown)}.with({.key = kSequences, .height = kSequencesHeight}),
      nodes::row({
         nodes::button("Add...", add_file).with({.key = kAddSequence, .tip = "A capsule.sequence/1 file"}),
         nodes::button("Remove", remove_chosen).with({.key = kRemoveSequence, .enabled = sequence_ >= 0}),
      }),
      chosen != nullptr ? std::optional(sequence_form(*chosen)) : std::nullopt,
   });
}

Node LocationsPanel::sequence_form(const json::Object& entry)
{
   std::string file = entry.text_or("sequence", "");
   std::vector<std::string> when = location_edits::conditions(entry.get("when"));

   auto set_file = [this, file](const std::string& text)
   {
      std::string wanted = trimmed(text);

      if (wanted.empty() || wanted == file)
      {
         refresh();
         return;
      }

      change("Change preview sequence", [&](json::Object& data)
      {
         location_edits::set_sequence(data, key_, sequence_, wanted, std::nullopt);
      });
   };

   auto set_when = [this, when](const std::string& text)
   {
      std::vector<std::string> names = split(text, ',');
      std::ranges::transform(names, names.begin(), [](const std::string& name) { return trimmed(name); });
      std::erase(names, "");

      if (names != when)
      {
         change("Change preview sequence", [&](json::Object& data)
         {
            location_edits::set_sequence(data, key_, sequence_, std::nullopt, names);
         });
      }
   };

   return nodes::column({
      nodes::text("Sequence", file, set_file),
      nodes::text("When", join(when, ", "), set_when)
         .with({.tip = "Encounter condition names (the world's), comma separated, such as night. Empty: always"}),
   });
}

} // namespace jasper
