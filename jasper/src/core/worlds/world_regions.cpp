/// @file
/// See world_regions.h.
#include "worlds/world_regions.h"

#include <algorithm>
#include <functional>
#include <set>

#include "compilers/display_names.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr std::string_view kNameKey = "name";
constexpr std::string_view kLabelKey = "label";
constexpr std::string_view kRulesKey = "rules";
constexpr std::string_view kMapsKey = "maps";
constexpr std::string_view kSubregionsKey = "subregions";
constexpr std::string_view kGroupsKey = "groups";

/// The level that takes the maps no group lists.
constexpr std::string_view kUngrouped = "other";

/// The first number added to a name in use ("park_2").
constexpr int kFirstSuffix = 2;

constexpr std::array<std::string_view, 3> kKindNames = {"world", "region", "subregion"};

/// The key of what is in a level of each kind.
constexpr std::array<std::string_view, 3> kChildren = {"regions", kSubregionsKey, kMapsKey};

size_t index_of(LevelKind kind)
{
   return static_cast<size_t>(kind);
}

LevelKind above(LevelKind kind)
{
   return static_cast<LevelKind>(index_of(kind) - 1);
}

LevelKind below(LevelKind kind)
{
   return static_cast<LevelKind>(index_of(kind) + 1);
}

bool is_letter(char c)
{
   return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z');
}

bool fits_in_name(char c)
{
   return is_letter(c) || (c >= '0' && c <= '9') || c == '_';
}

bool is_name(const std::string& text)
{
   return !text.empty() && is_letter(text.front()) && std::all_of(text.begin(), text.end(), fits_in_name);
}

/// How messages name a level.
std::string title(const LevelRef& level)
{
   return message(name_of(level.kind), " ", json::repr(level.name));
}

std::vector<std::string> maps_of(const json::Object& subregion)
{
   const json::Array* maps = subregion.array(kMapsKey);
   return maps != nullptr ? maps->texts() : std::vector<std::string>();
}

/// Every map in a level and the levels under it.
std::vector<std::string> maps_under(const json::Object& level, LevelKind kind)
{
   if (kind == LevelKind::Subregion)
   {
      return maps_of(level);
   }

   std::vector<std::string> found;
   const json::Array* inside = level.array(kChildren[index_of(kind)]);

   for (const json::Object* child : inside != nullptr ? inside->objects() : std::vector<const json::Object*>())
   {
      std::vector<std::string> maps = maps_under(*child, below(kind));
      found.insert(found.end(), maps.begin(), maps.end());
   }

   return found;
}

/// Calls a function with a list of levels and each list of levels under it, for changing them, until it says to stop.
/// @return whether it said so
bool visit(json::Array* listed, LevelKind kind, const std::function<bool(json::Array&, LevelKind)>& visitor)
{
   if (listed == nullptr)
   {
      return false;
   }

   if (visitor(*listed, kind))
   {
      return true;
   }

   for (size_t i = 0; kind != LevelKind::Subregion && i < listed->size(); i++)
   {
      json::Object* level = listed->edit(i).edit_object();

      if (level != nullptr && visit(level->edit_array(kChildren[index_of(kind)]), below(kind), visitor))
      {
         return true;
      }
   }

   return false;
}

/// A level's place among the levels it is listed with.
struct Position
{
   json::Array* siblings;
   size_t index;

   json::Object& level() const
   {
      return *siblings->edit(index).edit_object();
   }
};

/// Finds a level, for changing it.
Position position_of(json::Object& world, const LevelRef& wanted)
{
   Position found = {nullptr, 0};

   visit(world.edit_array(WorldTree::kKey), LevelKind::World, [&](json::Array& siblings, LevelKind kind)
   {
      for (size_t i = 0; kind == wanted.kind && i < siblings.size(); i++)
      {
         const json::Object* level = siblings[i].object();

         if (level != nullptr && level->get(kNameKey).is(wanted.name))
         {
            found = {&siblings, i};
            return true;
         }
      }

      return false;
   });

   if (found.siblings == nullptr)
   {
      throw DocumentError("no " + title(wanted));
   }

   return found;
}

/// Changes every subregion.
void edit_subregions(json::Object& world, const std::function<void(json::Object&)>& change)
{
   visit(world.edit_array(WorldTree::kKey), LevelKind::World, [&](json::Array& siblings, LevelKind kind)
   {
      for (size_t i = 0; kind == LevelKind::Subregion && i < siblings.size(); i++)
      {
         if (json::Object* subregion = siblings.edit(i).edit_object())
         {
            change(*subregion);
         }
      }

      return false;
   });
}

/// Takes a map out of every subregion.
void drop_map(json::Object& world, const std::string& map_name)
{
   edit_subregions(world, [&](json::Object& subregion)
   {
      json::Array* maps = subregion.edit_array(kMapsKey);
      int position = maps != nullptr ? maps->index_of(map_name) : -1;

      if (position >= 0)
      {
         maps->remove_at(static_cast<size_t>(position));
      }
   });
}

/// Refuses a name no level can have, or one that another level of the kind has.
/// @param own  the name of the level that is renamed (it may keep it), or empty
void check_new_name(const json::Object& world, LevelKind kind, const std::string& name, const std::string& own = "")
{
   if (!is_name(name))
   {
      throw DocumentError(message("a ", name_of(kind), " name is letters, digits and underscores, starting with a "
                                  "letter: ", json::repr(name)));
   }

   if (name != own && world_regions::find(world, {kind, name}) != nullptr)
   {
      throw DocumentError(message("there is already a ", name_of(kind), " named ", json::repr(name)));
   }
}

/// Makes a level's name from any text, with a number when it is taken.
std::string unique_name(const std::string& text, std::set<std::string>& taken)
{
   std::string base;

   // One underscore for a character that does not fit, however many bytes it has.
   for (char c : trimmed(text))
   {
      constexpr uint8_t kContinuationMask = 0xC0;
      constexpr uint8_t kContinuation = 0x80;

      if (fits_in_name(c))
      {
         base += c;
      }
      else if ((static_cast<uint8_t>(c) & kContinuationMask) != kContinuation)
      {
         base += '_';
      }
   }

   if (base.empty())
   {
      base = "level";
   }

   if (!is_letter(base.front()))
   {
      base = "level_" + base;
   }

   std::string name = base;

   for (int number = kFirstSuffix; !taken.insert(name).second; number++)
   {
      name = message(base, "_", number);
   }

   return name;
}

/// Builds the levels of the maps in the map groups.
class GroupConverter
{
public:
   explicit GroupConverter(const json::Object& world) : world_(world), maps_(world.child(kMapsKey)->keys())
   {
   }

   json::Array regions()
   {
      json::Array regions;
      const json::Array* groups = world_.array("map_groups");

      for (const json::Object* group : groups != nullptr ? groups->objects() : std::vector<const json::Object*>())
      {
         std::string name = group->text_or(kNameKey, "None");
         std::string region = unique_name(name, taken_regions_);
         json::Array subregions;
         std::vector<std::string> own = unplaced(maps_of(*group));

         if (!own.empty())
         {
            add_subregion(subregions, name, own);
         }

         const json::Array* inside = group->array(kGroupsKey);

         for (const json::Object* sub : inside != nullptr ? inside->objects() : std::vector<const json::Object*>())
         {
            // Its maps are placed before the name is taken, as the Python editor does.
            std::vector<std::string> maps = maps_in(*sub);
            add_subregion(subregions, sub->text_or(kNameKey, "None"), maps);
         }

         if (!subregions.empty())
         {
            add_region(regions, region, std::move(subregions));
         }
      }

      std::vector<std::string> rest = unplaced(maps_);

      if (!rest.empty() || regions.empty())
      {
         std::string region = unique_name(std::string(kUngrouped), taken_regions_);
         json::Array subregions;
         add_subregion(subregions, std::string(kUngrouped), rest);
         add_region(regions, region, std::move(subregions));
      }

      return regions;
   }

private:
   static void add_region(json::Array& regions, const std::string& name, json::Array subregions)
   {
      regions.add(json::Object{{std::string(kNameKey), name}, {std::string(kSubregionsKey), std::move(subregions)}});
   }

   void add_subregion(json::Array& subregions, const std::string& name, const std::vector<std::string>& maps)
   {
      subregions.add(json::Object{{std::string(kNameKey), unique_name(name, taken_subregions_)},
                                  {std::string(kMapsKey), json::Array::of(maps)}});
   }

   /// The world's maps among some that have no place yet; they have one now.
   std::vector<std::string> unplaced(const std::vector<std::string>& listed)
   {
      std::vector<std::string> found;

      for (const std::string& map : listed)
      {
         if (contains(maps_, map) && placed_.insert(map).second)
         {
            found.push_back(map);
         }
      }

      return found;
   }

   /// A group's maps and its subgroups'.
   std::vector<std::string> maps_in(const json::Object& group)
   {
      std::vector<std::string> found = unplaced(maps_of(group));
      const json::Array* inside = group.array(kGroupsKey);

      for (const json::Object* sub : inside != nullptr ? inside->objects() : std::vector<const json::Object*>())
      {
         std::vector<std::string> maps = maps_in(*sub);
         found.insert(found.end(), maps.begin(), maps.end());
      }

      return found;
   }

   const json::Object& world_;
   std::vector<std::string> maps_;
   std::set<std::string> placed_;
   std::set<std::string> taken_regions_;
   std::set<std::string> taken_subregions_;
};

} // namespace

std::string_view name_of(LevelKind kind)
{
   return kKindNames[index_of(kind)];
}

std::optional<LevelKind> level_kind(std::string_view name)
{
   auto found = std::find(kKindNames.begin(), kKindNames.end(), name);
   return found != kKindNames.end() ? std::optional(kLevelKinds[static_cast<size_t>(found - kKindNames.begin())])
                                    : std::nullopt;
}

namespace world_regions
{

// -- reading ----------------------------------------------------------------------------------------------------------

bool has_tree(const json::Object& world)
{
   const json::Array* worlds = world.array(WorldTree::kKey);
   return worlds != nullptr && !worlds->empty();
}

std::vector<const json::Object*> levels(const json::Object& world, LevelKind kind)
{
   const json::Array* listed = world.array(WorldTree::kKey);
   std::vector<const json::Object*> found = listed != nullptr ? listed->objects() : std::vector<const json::Object*>();

   for (size_t depth = 0; depth < index_of(kind); depth++)
   {
      std::vector<const json::Object*> inside;

      for (const json::Object* level : found)
      {
         if (const json::Array* children = level->array(kChildren[depth]))
         {
            std::vector<const json::Object*> next = children->objects();
            inside.insert(inside.end(), next.begin(), next.end());
         }
      }

      found = std::move(inside);
   }

   return found;
}

const json::Object* find(const json::Object& world, const LevelRef& level)
{
   for (const json::Object* found : levels(world, level.kind))
   {
      if (found->get(kNameKey).is(level.name))
      {
         return found;
      }
   }

   return nullptr;
}

std::optional<LevelRef> parent_of(const json::Object& world, const LevelRef& level)
{
   if (level.kind == LevelKind::World)
   {
      return std::nullopt;
   }

   LevelKind kind = above(level.kind);

   for (const json::Object* parent : levels(world, kind))
   {
      const json::Array* children = parent->array(kChildren[index_of(kind)]);

      for (const json::Object* child : children != nullptr ? children->objects() : std::vector<const json::Object*>())
      {
         if (child->get(kNameKey).is(level.name))
         {
            return LevelRef{kind, parent->text_or(kNameKey, "")};
         }
      }
   }

   return std::nullopt;
}

MapPlace place_of(const json::Object& world, const std::string& map_name)
{
   for (const json::Object* subregion : levels(world, LevelKind::Subregion))
   {
      if (contains(maps_of(*subregion), map_name))
      {
         LevelRef own = {LevelKind::Subregion, subregion->text_or(kNameKey, "")};
         LevelRef region = parent_of(world, own).value_or(LevelRef{});
         LevelRef top = parent_of(world, {LevelKind::Region, region.name}).value_or(LevelRef{});
         return {top.name, region.name, own.name};
      }
   }

   return {};
}

std::vector<LevelNode> tree(const json::Object& world, const std::vector<std::string>& map_names)
{
   std::set<std::string> listed;

   std::function<std::vector<LevelNode>(const json::Array*, LevelKind)> nodes_of =
      [&](const json::Array* levels_here, LevelKind kind)
   {
      std::vector<LevelNode> nodes;

      for (const json::Object* level : levels_here != nullptr ? levels_here->objects()
                                                              : std::vector<const json::Object*>())
      {
         LevelNode node = {level->text_or(kNameKey, "?"), kind, {}};

         if (kind != LevelKind::Subregion)
         {
            node.children = nodes_of(level->array(kChildren[index_of(kind)]), below(kind));
         }
         else
         {
            for (const std::string& map : maps_of(*level))
            {
               // A map listed twice shows once.
               if (contains(map_names, map) && listed.insert(map).second)
               {
                  node.children.push_back({map, std::nullopt, {}});
               }
            }
         }

         nodes.push_back(std::move(node));
      }

      return nodes;
   };

   std::vector<LevelNode> nodes = nodes_of(world.array(WorldTree::kKey), LevelKind::World);

   for (const std::string& map : map_names)
   {
      if (!listed.contains(map))
      {
         nodes.push_back({map, std::nullopt, {}});
      }
   }

   return nodes;
}

std::optional<std::string> label_of(const json::Object& level)
{
   const std::string* label = level.text(kLabelKey);
   return label != nullptr ? std::optional(*label) : std::nullopt;
}

json::Value rule_of(const json::Object& level, const TreeRule& rule)
{
   const json::Object* groups = level.child(kRulesKey);
   const json::Object* group = groups != nullptr ? groups->child(rule.group) : nullptr;
   return group != nullptr ? group->get(rule.key) : json::Value();
}

std::vector<RuleValue> level_rules(const json::Object& world, const LevelRef& level)
{
   /// A level and what its rules' source is called.
   using Source = std::pair<const json::Object*, std::string>;

   std::vector<Source> path;

   for (std::optional<LevelRef> at = level; at; at = parent_of(world, *at))
   {
      const json::Object* found = find(world, *at);

      if (found == nullptr)
      {
         throw DocumentError("no " + title(*at));
      }

      path.emplace_back(found, path.empty() ? std::string(kHere) : title(*at));
   }

   std::vector<RuleValue> rules;

   for (const TreeRule& rule : kTreeRules)
   {
      RuleValue row = {&rule, {}, {}};
      json::Array joined;
      std::vector<std::string> sources;

      // Names join from the top down; of the other rules the nearest wins, which comes last.
      for (auto step = path.rbegin(); step != path.rend(); ++step)
      {
         json::Value value = rule_of(*step->first, rule);

         if (value.is_null())
         {
            continue;
         }

         if (rule.combine != RuleCombine::Names)
         {
            row.value = value;
            sources = {step->second};
            continue;
         }

         sources.push_back(step->second);
         const json::Array* names = value.array();

         if (const json::Object* start_over = value.object())
         {
            joined = {};
            names = start_over->array(WorldTree::kReplaceKey);
         }

         const json::Array above = joined;

         for (size_t i = 0; names != nullptr && i < names->size(); i++)
         {
            // What is no name stays too, and a name given twice: the row shows what the file has.
            const json::Value& name = (*names)[i];

            if (std::ranges::find(above, name) == above.end())
            {
               joined.add(name);
            }
         }

         row.value = joined;
      }

      row.source = join(sources, ", ");
      rules.push_back(std::move(row));
   }

   return rules;
}

bool duplicates_allowed(const json::Object& world)
{
   const json::Object* settings = world.child(display_names::kAdvancedKey);
   return settings != nullptr && settings->get(display_names::kDuplicatesKey) == json::Value(true);
}

// -- changing the tree ------------------------------------------------------------------------------------------------

void add_level(json::Object& world, const LevelRef& level, const std::string& parent)
{
   check_new_name(world, level.kind, level.name);
   json::Object added = {{std::string(kNameKey), level.name}};

   if (level.kind == LevelKind::World)
   {
      world.array_or_new(WorldTree::kKey).add(std::move(added));
      return;
   }

   LevelKind kind = above(level.kind);

   if (find(world, {kind, parent}) == nullptr)
   {
      throw DocumentError(message("no ", title({kind, parent}), " to put the ", name_of(level.kind), " in"));
   }

   position_of(world, {kind, parent}).level().array_or_new(kChildren[index_of(kind)]).add(std::move(added));
}

void rename_level(json::Object& world, const LevelRef& level, const std::string& name)
{
   if (find(world, level) == nullptr)
   {
      throw DocumentError("no " + title(level));
   }

   check_new_name(world, level.kind, name, level.name);
   position_of(world, level).level().set(kNameKey, name);
}

void remove_level(json::Object& world, const LevelRef& level)
{
   const json::Object* found = find(world, level);

   if (found == nullptr)
   {
      throw DocumentError("no " + title(level));
   }

   std::vector<std::string> held = maps_under(*found, level.kind);

   if (!held.empty())
   {
      throw DocumentError(message(title(level), " still holds ", join(held, ", "),
                                  ": move them to another subregion first"));
   }

   Position position = position_of(world, level);
   position.siblings->remove_at(position.index);

   if (!has_tree(world))
   {
      world.remove(WorldTree::kKey);
   }
}

void move_map(json::Object& world, const std::string& map_name, const std::string& subregion)
{
   const json::Object* maps = world.child(kMapsKey);

   if (maps == nullptr || !maps->contains(map_name))
   {
      throw DocumentError("the world has no map " + json::repr(map_name));
   }

   LevelRef target = {LevelKind::Subregion, subregion};

   if (find(world, target) == nullptr)
   {
      throw DocumentError("no " + title(target));
   }

   drop_map(world, map_name);
   position_of(world, target).level().array_or_new(kMapsKey).add(map_name);
}

void place_new_map(json::Object& world, const std::string& map_name, const std::string& subregion)
{
   // The tree may still list a map of this name that the world lost.
   drop_map(world, map_name);
   std::vector<const json::Object*> subregions = levels(world, LevelKind::Subregion);

   if (subregions.empty() && subregion.empty())
   {
      return;
   }

   const json::Object* start = world.child("start");
   std::string target = !subregion.empty() ? subregion
                        : start != nullptr ? place_of(world, start->text_or("map", "")).subregion
                                           : "";

   if (target.empty())
   {
      target = subregions.front()->text_or(kNameKey, "");
   }

   move_map(world, map_name, target);
}

void build_from_groups(json::Object& world, const std::string& world_name)
{
   if (has_tree(world))
   {
      throw DocumentError("the world has a worlds tree already");
   }

   const json::Object* maps = world.child(kMapsKey);

   if (maps == nullptr || maps->empty())
   {
      throw DocumentError("the world has no maps to place");
   }

   std::string wanted = !world_name.empty() ? world_name : world.text_or("id", "");
   std::set<std::string> taken;
   json::Object top = {
      {std::string(kNameKey), unique_name(wanted.empty() ? "world" : wanted, taken)},
      {std::string(kChildren[index_of(LevelKind::World)]), GroupConverter(world).regions()},
   };
   world.set(WorldTree::kKey, json::Array{std::move(top)});
}

// -- changing a level -------------------------------------------------------------------------------------------------

void set_label(json::Object& world, const LevelRef& level, const std::string& label)
{
   json::Object& found = position_of(world, level).level();

   if (trimmed(label).empty())
   {
      found.remove(kLabelKey);
   }
   else
   {
      found.set(kLabelKey, label);
   }
}

void set_rule(json::Object& world, const LevelRef& level, const std::string& rule, const json::Value& value)
{
   json::Object& found = position_of(world, level).level();
   const TreeRule* known = tree_rule(rule);

   if (known == nullptr)
   {
      std::vector<std::string> keys;
      std::transform(kTreeRules.begin(), kTreeRules.end(), std::back_inserter(keys),
                     [](const TreeRule& each) { return std::string(each.key); });
      throw DocumentError(message("unknown rule ", json::repr(rule), " (the rules: ", join(keys, ", "), ")"));
   }

   if (!value.is_null())
   {
      found.child_or_new(kRulesKey).child_or_new(known->group).set(rule, value);
      return;
   }

   json::Object* groups = found.edit_child(kRulesKey);
   json::Object* group = groups != nullptr ? groups->edit_child(known->group) : nullptr;

   if (group != nullptr)
   {
      group->remove(rule);
   }

   // Nothing empty is left behind.
   if (group != nullptr && group->empty())
   {
      groups->remove(known->group);
   }

   if (groups != nullptr && groups->empty())
   {
      found.remove(kRulesKey);
   }
}

void allow_duplicates(json::Object& world, bool allowed)
{
   if (allowed)
   {
      world.child_or_new(display_names::kAdvancedKey).set(display_names::kDuplicatesKey, true);
      return;
   }

   json::Object* settings = world.edit_child(display_names::kAdvancedKey);

   if (settings != nullptr)
   {
      settings->remove(display_names::kDuplicatesKey);
   }

   if (settings != nullptr && settings->empty())
   {
      world.remove(display_names::kAdvancedKey);
   }
}

void set_map_rule(json::Object& map, const std::string& rule, const json::Value& value)
{
   const TreeRule* known = tree_rule(rule);

   if (known == nullptr || !known->is_advanced)
   {
      std::vector<std::string> keys;

      for (const TreeRule& each : kTreeRules)
      {
         if (each.is_advanced)
         {
            keys.emplace_back(each.key);
         }
      }

      throw DocumentError(message("a map gives itself ", json::repr(rule), " on its own tabs; the advanced rules here "
                                  "are ", join(keys, ", ")));
   }

   if (value.is_null())
   {
      map.remove(rule);
   }
   else
   {
      map.set(rule, value);
   }
}

// -- text -------------------------------------------------------------------------------------------------------------

std::string shown_value(const TreeRule& rule, const json::Value& value)
{
   if (rule.combine != RuleCombine::Fades || value.array() == nullptr)
   {
      return json::format_flat(value);
   }

   std::vector<std::string> fades;

   for (const json::Object* fade : value.array()->objects())
   {
      auto side = [&](std::string_view key)
      {
         json::Value kind = fade->get(key, "any");
         return kind.text() != nullptr ? *kind.text() : json::repr(kind);
      };

      std::string text = message(side("from"), " -> ", side("to"));
      text += fade->get("out").is("white") ? " (white out)" : "";
      text += fade->get("in").is("white") ? " (white in)" : "";
      fades.push_back(std::move(text));
   }

   return join(fades, ", ");
}

json::Value typed_value(const std::string& text)
{
   try
   {
      return json::parse(text);
   }
   catch (const JsonError&)
   {
      return trimmed(text);
   }
}

// -- names that rules use --------------------------------------------------------------------------------------------

namespace
{

constexpr std::string_view kFadesKey = "fade_rules";

/// The sides of a fade rule that name map kinds.
constexpr std::array<std::string_view, 2> kFadeSides = {"from", "to"};

/// Whether a rule's value uses a name.
bool does_name(const json::Value& value, std::string_view key, std::string_view name)
{
   if (key == kFadesKey)
   {
      return do_fades_name(value, name);
   }

   const json::Object* replaced = value.object();
   const json::Array* listed = replaced != nullptr ? replaced->array(WorldTree::kReplaceKey) : value.array();
   return listed != nullptr ? listed->contains(name) : value.is(name);
}

/// Renames a name in a rule's value.
void rename_in(json::Value& value, std::string_view key, std::string_view old_name, const std::string& name)
{
   if (key == kFadesKey)
   {
      rename_in_fades(value, old_name, name);
      return;
   }

   json::Object* replaced = value.edit_object();
   json::Array* listed = replaced != nullptr ? replaced->edit_array(WorldTree::kReplaceKey) : value.edit_array();
   int position = listed != nullptr ? listed->index_of(old_name) : -1;

   if (position >= 0)
   {
      listed->edit(static_cast<size_t>(position)) = name;
   }
   else if (value.is(old_name))
   {
      value = name;
   }
}

} // namespace

bool do_fades_name(const json::Value& fades, std::string_view kind)
{
   if (fades.array() == nullptr)
   {
      return false;
   }

   return std::ranges::any_of(fades.array()->objects(), [&](const json::Object* rule)
   {
      return std::ranges::any_of(kFadeSides, [&](std::string_view side) { return rule->get(side).is(kind); });
   });
}

std::vector<std::string> users_of(const json::Object& world, const std::vector<std::string>& keys,
                                  const std::string& name)
{
   std::vector<std::string> users;

   for (LevelKind kind : kLevelKinds)
   {
      for (const json::Object* level : levels(world, kind))
      {
         for (const std::string& key : keys)
         {
            if (does_name(rule_of(*level, *tree_rule(key)), key, name))
            {
               users.push_back(message(name_of(kind), " ", json::repr(level->get(kNameKey)), " ", key));
            }
         }
      }
   }

   return users;
}

void rename_in_fades(json::Value& fades, std::string_view old_name, const std::string& name)
{
   json::Array* rules = fades.edit_array();

   for (size_t i = 0; rules != nullptr && i < rules->size(); i++)
   {
      json::Object* rule = rules->edit(i).edit_object();

      for (std::string_view side : kFadeSides)
      {
         if (rule != nullptr && rule->get(side).is(old_name))
         {
            rule->set(side, name);
         }
      }
   }
}

void rename_in_rules(json::Object& world, const std::vector<std::string>& keys, const std::string& old_name,
                     const std::string& name)
{
   visit(world.edit_array(WorldTree::kKey), LevelKind::World, [&](json::Array& siblings, LevelKind)
   {
      for (size_t i = 0; i < siblings.size(); i++)
      {
         json::Object* level = siblings.edit(i).edit_object();
         json::Object* groups = level != nullptr ? level->edit_child(kRulesKey) : nullptr;

         for (const std::string& key : keys)
         {
            json::Object* group = groups != nullptr ? groups->edit_child(tree_rule(key)->group) : nullptr;

            if (json::Value* value = group != nullptr ? group->edit(key) : nullptr)
            {
               rename_in(*value, key, old_name, name);
            }
         }
      }

      return false;
   });
}

} // namespace world_regions

} // namespace jasper
