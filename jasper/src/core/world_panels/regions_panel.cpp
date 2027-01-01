/// @file
/// See regions_panel.h.
#include "world_panels/regions_panel.h"

#include <algorithm>
#include <cctype>

#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

/// Widths in characters and heights in lines.
constexpr float kTreeWidth = 42;
constexpr float kMapRulesHeight = 6;

/// What a value nothing gives shows.
constexpr const char* kUnset = "-";

constexpr const char* kValueTip = "true, 2, \"cave\", [\"dark\"] or {\"replace\": []}; a bare word is a name; empty: "
                                  "the level gives no value";
constexpr const char* kMapValueTip = "\"region\", \"white\" or [{\"to\": \"cave\", \"out\": \"white\"}]; a bare word "
                                     "is a name; empty: the map takes the value of its levels";

/// The kind above one, or nothing for a world.
std::optional<LevelKind> above(LevelKind kind)
{
   return kind == LevelKind::World ? std::nullopt
                                   : std::optional(static_cast<LevelKind>(static_cast<int>(kind) - 1));
}

std::string text_of(LevelKind kind)
{
   return std::string(name_of(kind));
}

std::string capitalized(std::string text)
{
   if (!text.empty())
   {
      text.front() = static_cast<char>(std::toupper(static_cast<unsigned char>(text.front())));
   }

   return text;
}

std::vector<std::string> names_of(const json::Object& world, LevelKind kind)
{
   std::vector<std::string> names;

   for (const json::Object* level : world_regions::levels(world, kind))
   {
      names.push_back(level->text_or("name", ""));
   }

   return names;
}

/// Texts as JSON writes them.
template <typename Texts>
std::vector<std::string> quoted(const Texts& texts)
{
   std::vector<std::string> made;

   for (const auto& text : texts)
   {
      made.push_back(json::format_flat(std::string_view(text)));
   }

   return made;
}

std::vector<std::string> texts_in(const json::Object& data, std::string_view key)
{
   const json::Array* array = data.array(key);
   return array != nullptr ? array->texts() : std::vector<std::string>();
}

} // namespace

std::string RegionsPanel::Spot::id() const
{
   return message(kind ? name_of(*kind) : "map", " ", name);
}

Node RegionsPanel::view()
{
   std::vector<LevelNode> tree;

   if (world_regions::has_tree(data()))
   {
      tree = world_regions::tree(data(), world().map_names());
   }

   std::vector<Spot> spots;
   add_spots(tree, spots);
   settle(spots);
   return nodes::split(true, {tree_view(tree, spots).with({.width = kTreeWidth}),
                              rules_view().with({.fills = true})}).with({.fills = true});
}

// -- the tree ---------------------------------------------------------------------------------------------------------

void RegionsPanel::add_spots(const std::vector<LevelNode>& nodes, std::vector<Spot>& spots)
{
   for (const LevelNode& node : nodes)
   {
      spots.push_back({node.kind, node.name});
      add_spots(node.children, spots);
   }
}

std::vector<ListEntry> RegionsPanel::entries_of(const std::vector<LevelNode>& nodes)
{
   std::vector<ListEntry> entries;

   for (const LevelNode& node : nodes)
   {
      ListEntry entry;
      entry.id = Spot{node.kind, node.name}.id();
      entry.text = node.name;
      entry.detail = node.kind ? text_of(*node.kind) : "";
      entry.entries = entries_of(node.children);
      entries.push_back(std::move(entry));
   }

   return entries;
}

void RegionsPanel::settle(const std::vector<Spot>& spots)
{
   if (chosen_ && std::ranges::find(spots, *chosen_) == spots.end())
   {
      chosen_.reset();
   }

   if (!contains(names_of(data(), LevelKind::Subregion), target_))
   {
      target_.clear();
   }
}

void RegionsPanel::choose(std::optional<Spot> spot)
{
   chosen_ = std::move(spot);
   target_.clear();
   refresh();
}

std::optional<LevelRef> RegionsPanel::chosen_level() const
{
   return chosen_ && chosen_->kind ? std::optional(LevelRef{*chosen_->kind, chosen_->name}) : std::nullopt;
}

Node RegionsPanel::tree_view(const std::vector<LevelNode>& tree, const std::vector<Spot>& spots)
{
   ListNode list;
   list.entries = entries_of(tree);
   list.selected = chosen_ ? chosen_->id() : "";
   list.select = [this, spots](const std::string& id)
   {
      auto found = std::ranges::find(spots, id, &Spot::id);
      choose(found != spots.end() ? std::optional(*found) : std::nullopt);
   };

   bool is_level = chosen_level().has_value();
   bool is_map = chosen_ && !chosen_->kind;
   std::string current = is_map ? world_regions::place_of(data(), chosen_->name).subregion : "";
   std::string shown = target_.empty() ? current : target_;

   return nodes::column({
      nodes::label("Every map is in one subregion. A subregion's rules apply to its maps unless a map sets its own, "
                   "then the region's, then the world's.", TextStyle::Muted),
      Node{std::move(list)}.with({.key = kTree, .fills = true}),
      nodes::row({add_button(LevelKind::World), add_button(LevelKind::Region), add_button(LevelKind::Subregion)}),
      nodes::row({
         nodes::button("Rename...", [this] { rename(); }).with({.enabled = is_level}),
         nodes::button("Remove", [this] { remove(); })
            .with({.tip = "Remove the chosen level; it must hold no map", .enabled = is_level}),
         nodes::button("From map groups", [this]
         {
            change("Worlds tree from map groups", [](json::Object& data) { world_regions::build_from_groups(data); });
         }).with({.tip = "One world, with a region for each of the map groups at the top", .enabled = tree.empty()}),
      }),
      nodes::row({
         nodes::choice("Subregion", names_of(data(), LevelKind::Subregion), shown, [this](const std::string& name)
         {
            target_ = name;
            refresh();
         }).with({.enabled = is_map, .fills = true}),
         nodes::button("Move", [this] { move(); })
            .with({.tip = "Put the chosen map into this subregion",
                   .enabled = is_map && !target_.empty() && target_ != current}),
      }),
   });
}

Node RegionsPanel::add_button(LevelKind kind)
{
   std::optional<LevelKind> holder = above(kind);
   std::string tip = holder ? message("Add a ", name_of(kind), " to the chosen ", name_of(*holder))
                            : std::string("Add a world to the tree");
   return nodes::button(message("Add ", name_of(kind), "..."), [this, kind] { add(kind); })
      .with({.tip = tip, .enabled = !holder || !level_above(kind).empty()});
}

std::string RegionsPanel::level_above(LevelKind kind) const
{
   std::optional<LevelKind> wanted = above(kind);

   if (!wanted)
   {
      return "";
   }

   std::vector<std::string> names = names_of(data(), *wanted);

   if (!chosen_)
   {
      return names.empty() ? "" : names.front();
   }

   if (!chosen_->kind)
   {
      MapPlace place = world_regions::place_of(data(), chosen_->name);
      return *wanted == LevelKind::World ? place.world : place.region;
   }

   std::optional<LevelRef> at = chosen_level();

   while (at && at->kind != *wanted && at->kind != LevelKind::World)
   {
      at = world_regions::parent_of(data(), *at);
   }

   if (!at || at->kind == *wanted)
   {
      return at ? at->name : "";
   }

   // With a world chosen, a new subregion goes into its first region.
   auto inside = std::ranges::find_if(names, [&](const std::string& name)
   {
      return world_regions::parent_of(data(), {*wanted, name}) == at;
   });
   return inside != names.end() ? *inside : "";
}

void RegionsPanel::add(LevelKind kind)
{
   std::string parent = level_above(kind);
   std::string title = message("Add ", name_of(kind));

   ask_text(title, message("Name of the new ", name_of(kind)), "", [this, kind, parent, title](const std::string& name)
   {
      if (change(title, [&](json::Object& data) { world_regions::add_level(data, {kind, name}, parent); }))
      {
         choose(Spot{kind, name});
      }
   });
}

void RegionsPanel::rename()
{
   std::optional<LevelRef> level = chosen_level();

   if (!level)
   {
      return;
   }

   ask_text("Rename", "New name of " + chosen_->id(), level->name, [this, level = *level](const std::string& name)
   {
      if (name != level.name && change(message("Rename ", name_of(level.kind)), [&](json::Object& data)
      {
         world_regions::rename_level(data, level, name);
      }))
      {
         choose(Spot{level.kind, name});
      }
   });
}

void RegionsPanel::remove()
{
   if (std::optional<LevelRef> level = chosen_level())
   {
      change(message("Remove ", name_of(level->kind)),
             [&](json::Object& data) { world_regions::remove_level(data, *level); });
   }
}

void RegionsPanel::move()
{
   if (chosen_ && !chosen_->kind && !target_.empty())
   {
      std::string map = chosen_->name;
      std::string target = target_;
      change("Move map", [&](json::Object& data) { world_regions::move_map(data, map, target); });
   }
}

// -- the rules --------------------------------------------------------------------------------------------------------

Node RegionsPanel::rules_view()
{
   Node advanced = nodes::check("Advanced configuration", shows_advanced_, [this](bool is_on)
   {
      shows_advanced_ = is_on;
      refresh();
   }).with({.tip = "Settings most games never need"});

   std::vector<Node> items;

   if (std::optional<LevelRef> level = chosen_level())
   {
      items = level_view(*level, advanced);
   }
   else if (chosen_)
   {
      items = map_view(chosen_->name, advanced);
   }
   else
   {
      bool has_tree = world_regions::has_tree(data());
      items = {nodes::label(has_tree ? "Choose a level to see and set its rules, or a map to see the values it gets."
                                     : "This world has no worlds tree. Add a world, or build the tree from the map "
                                       "groups."),
               advanced};

      if (shows_advanced_)
      {
         items.push_back(repeat_check());
      }
   }

   if (std::optional<std::string> found = problem())
   {
      items.push_back(nodes::label(*found, TextStyle::Error));
   }

   return nodes::column(std::move(items));
}

std::vector<Node> RegionsPanel::level_view(const LevelRef& level, const Node& advanced)
{
   const json::Object* found = world_regions::find(data(), level);
   const TreeRule* rule = tree_rule(rule_);
   json::Value own = rule != nullptr && found != nullptr ? world_regions::rule_of(*found, *rule) : json::Value();
   std::string shown = found != nullptr ? world_regions::label_of(*found).value_or("") : "";

   std::vector<Node> items = {
      nodes::label(message(capitalized(text_of(level.kind)), " ", level.name,
                           ": its rules (\"here\") and those it inherits.")),
      rule_table(world_regions::level_rules(data(), level), &RegionsPanel::rule_)
         .with({.key = kRules, .fills = true}),
   };

   for (Node& field : rule_field("Value here", rule_, own, kValueTip,
                                 [this, level](const TreeRule& changed, const json::Value& value)
   {
      change_rules("Rule", world().file(), [&](json::Object& data)
      {
         world_regions::set_rule(data, level, std::string(changed.key), value);
      });
   }))
   {
      items.push_back(std::move(field));
   }

   items.push_back(nodes::text("Shown name", shown, [this, level](const std::string& text)
   {
      change_rules("Shown name", world().file(), [&](json::Object& data)
      {
         world_regions::set_label(data, level, text);
      });
   }).with({.key = "label " + chosen_->id(), .tip = "The name a player sees; empty: none"}));
   items.push_back(advanced);

   if (shows_advanced_)
   {
      items.push_back(repeat_check());
   }

   return items;
}

std::vector<Node> RegionsPanel::map_view(const std::string& name, const Node& advanced)
{
   std::vector<RuleValue> rows;
   std::vector<RuleValue> advanced_rows;

   try
   {
      for (RuleValue& row : world().map_rules(name))
      {
         (row.rule->is_advanced ? advanced_rows : rows).push_back(std::move(row));
      }
   }
   catch (const StudioError&)
   {
      // The line with the problem says why there are none.
   }

   MapPlace place = world_regions::place_of(data(), name);
   std::string where = place.subregion.empty() ? "in no subregion"
                                               : join({place.world, place.region, place.subregion}, " / ");
   std::vector<Node> items = {
      nodes::label(message("Map ", name, " (", where, "): the values it gets and where each comes from. Its own values "
                           "are set on the Field tab, those of the advanced configuration below.")),
      rule_table(rows, &RegionsPanel::rule_).with({.key = kRules, .fills = true}),
      advanced,
   };

   if (!shows_advanced_)
   {
      return items;
   }

   items.push_back(repeat_check());
   items.push_back(rule_table(advanced_rows, &RegionsPanel::map_rule_)
      .with({.key = kMapRules, .height = kMapRulesHeight}));

   if (world().map_problem(name))
   {
      return items;
   }

   Document& map = world().map(name);
   json::Value own = map_rule_.empty() ? json::Value() : map.data().get(map_rule_);

   for (Node& field : rule_field("Map's own value", map_rule_, own, kMapValueTip,
                                 [this, &map](const TreeRule& changed, const json::Value& value)
   {
      change_rules("Map rule", map, [&](json::Object& data)
      {
         world_regions::set_map_rule(data, std::string(changed.key), value);
      });
   }))
   {
      items.push_back(std::move(field));
   }

   return items;
}

Node RegionsPanel::rule_table(const std::vector<RuleValue>& rows, std::string RegionsPanel::* chosen)
{
   TableNode table;
   table.columns = {{"Group"}, {"Rule"}, {"Value"}, {"From"}};
   std::vector<std::string> keys;

   for (const RuleValue& row : rows)
   {
      std::string value = row.value.is_null() ? kUnset : world_regions::shown_value(*row.rule, row.value);
      keys.emplace_back(row.rule->key);
      table.rows.push_back({{std::string(row.rule->group)}, {keys.back()}, {value}, {row.source}});
   }

   table.selected = index_of(keys, this->*chosen);
   table.select = [this, keys, chosen](int row)
   {
      this->*chosen = keys.at(static_cast<size_t>(row));
      refresh();
   };
   return {std::move(table)};
}

std::vector<Node> RegionsPanel::rule_field(const std::string& label, const std::string& key, const json::Value& value,
                                           const std::string& tip, const SetRule& set)
{
   const TreeRule* rule = tree_rule(key);
   std::string shown = value.is_null() ? "" : json::format_flat(value);
   std::vector<std::string> names = rule != nullptr ? offered(*rule) : std::vector<std::string>();

   return {
      nodes::text_or_pick(label, shown, names, [rule, set](const std::string& text)
      {
         if (rule != nullptr)
         {
            set(*rule, trimmed(text).empty() ? json::Value() : world_regions::typed_value(text));
         }
      }).with({.key = message(label, " ", chosen_->id(), " ", key), .tip = tip, .enabled = rule != nullptr}),
      nodes::label(rule != nullptr ? std::string(rule->help) : "Choose a rule in the table to set it.",
                   TextStyle::Muted),
   };
}

std::vector<std::string> RegionsPanel::offered(const TreeRule& rule) const
{
   if (rule.key == "can_run" || rule.key == "escape_point")
   {
      return {"true", "false"};
   }

   if (rule.key == "darkness")
   {
      const json::Array* stated = data().array("darkness_levels");
      int count = stated != nullptr ? static_cast<int>(stated->size()) : kDefaultDarknessLevels;
      std::vector<std::string> levels;

      for (int level = 0; level <= count; level++)
      {
         levels.push_back(std::to_string(level));
      }

      return levels;
   }

   if (rule.key == "flight_menu")
   {
      return quoted(kFlightMenus);
   }

   if (rule.key == "transition")
   {
      return quoted(kTransitions);
   }

   if (rule.key == "location")
   {
      const json::Object* locations = data().child("locations");
      return locations != nullptr ? quoted(locations->keys()) : std::vector<std::string>();
   }

   if (rule.key == "kind")
   {
      return quoted(texts_in(data(), "map_kinds"));
   }

   std::vector<std::string> tags;

   if (rule.key == "tags")
   {
      for (const std::string& tag : texts_in(data(), "map_tags"))
      {
         tags.push_back(json::format_flat(json::Array{tag}));
      }
   }

   return tags;
}

Node RegionsPanel::repeat_check()
{
   return nodes::check("Shown names may repeat", world_regions::duplicates_allowed(data()), [this](bool is_on)
   {
      change_rules("Advanced configuration", world().file(), [&](json::Object& data)
      {
         world_regions::allow_duplicates(data, is_on);
      });
   }).with({.tip = "Two locations, or two levels of a kind, may show the same name; internal names always stay "
                   "unique"});
}

// -- checking ---------------------------------------------------------------------------------------------------------

std::optional<std::string> RegionsPanel::problem()
{
   std::string state = std::to_string(world().file().revision());

   for (const std::string& name : world().map_names())
   {
      state += world().map_problem(name) ? ",-" : message(",", world().map(name).revision());
   }

   if (state != checked_)
   {
      checked_ = state;
      known_problem_ = world().problem();
   }

   return known_problem_;
}

void RegionsPanel::change_rules(const std::string& label, Document& document, const Change& work)
{
   checked_change(label, document, work, [this] { return problem(); });
}

} // namespace jasper
