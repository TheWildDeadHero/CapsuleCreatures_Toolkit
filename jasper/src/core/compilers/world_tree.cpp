/// @file
/// See world_tree.h.
#include "compilers/world_tree.h"

#include <algorithm>
#include <set>

#include "compilers/display_names.h"
#include "compilers/manifests.h"
#include "compilers/world_rules.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"
#include "worlds/map_format.h"

namespace jasper
{

namespace
{

/// Most levels of one kind (the game stores their numbers in bytes).
constexpr size_t kMaxLevels = 255;


constexpr std::string_view kEventsKey = "events";
constexpr std::string_view kWarpsKey = "warps";
constexpr std::string_view kTransitionKey = "transition";

/// The groups of rules, in the order messages list them.
constexpr std::string_view kGroups = "field, encounters, battle, presentation";

constexpr std::string_view kNameRule = "letters, digits and underscores, a letter first";
constexpr std::string_view kTagNames = "map_tags";
constexpr std::string_view kModuleNames = "rule module names";

const manifests::Keys kReplaceKeys = {std::string(WorldTree::kReplaceKey)};

/// What a level of a kind may hold.
struct LevelForm
{
   std::string_view name;
   std::string_view children;   ///< The key of the levels (or maps) in it.
   manifests::Keys keys;
};

const LevelForm kWorldForm = {"world", "regions", {"name", "label", "rules", "regions"}};
const LevelForm kRegionForm = {"region", "subregions", {"name", "label", "rules", "subregions"}};
const LevelForm kSubregionForm = {"subregion", "maps", {"name", "label", "rules", "maps"}};

void require(bool holds, const std::string& problem)
{
   if (!holds)
   {
      throw ManifestError(problem);
   }
}

bool is_letter(char c)
{
   return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z');
}

bool is_name(std::string_view text)
{
   auto fits = [](char c) { return is_letter(c) || (c >= '0' && c <= '9') || c == '_'; };
   return !text.empty() && is_letter(text.front()) && std::all_of(text.begin(), text.end(), fits);
}

std::vector<std::string> texts_in(const json::Object& world, std::string_view key)
{
   const json::Array* listed = world.array(key);
   return listed != nullptr ? listed->texts() : std::vector<std::string>();
}

/// Whether an array holds a value.
bool holds(const json::Array& values, const json::Value& wanted)
{
   return std::find(values.begin(), values.end(), wanted) != values.end();
}

template <size_t Count>
void check_choice(const json::Value& value, const std::array<std::string_view, Count>& known, const std::string& where)
{
   std::vector<std::string> choices(known.begin(), known.end());
   require(value.text() != nullptr && contains(choices, *value.text()),
           message(where, ": one of ", join(choices, ", ")));
}

void check_known(const json::Value& value, const std::vector<std::string>& known, std::string_view what,
                 const std::string& where)
{
   require(value.text() != nullptr && contains(known, *value.text()),
           message(where, ": ", json::repr(value), " is not one of the world's ", what, " (",
                   manifests::declared(known), ")"));
}

/// Checks a list of names that joins the levels above, or {"replace": names}, which starts over.
/// @param known  the names it may use, or null for any
/// @param what   what messages call the names
void check_names(const json::Value& value, const std::vector<std::string>* known, std::string_view what,
                 const std::string& where)
{
   const json::Value& names = value.object() != nullptr
      ? manifests::check_keys(value, kReplaceKeys, where).get(WorldTree::kReplaceKey) : value;
   const json::Array* listed = names.array();
   std::vector<std::string> texts = listed != nullptr ? listed->texts() : std::vector<std::string>();

   if (listed == nullptr || texts.size() != listed->size() || contains(texts, "") ||
       distinct(texts).size() != texts.size())
   {
      throw ManifestError(message(where, ": a list of ", what, ", each once, or {\"", WorldTree::kReplaceKey,
                                  "\": [...]}"));
   }

   for (const std::string& name : texts)
   {
      if (known != nullptr)
      {
         check_known(name, *known, what, where);
      }
      else
      {
         require(is_name(name), message(where, ": ", json::repr(name), " is not a name (", kNameRule, ")"));
      }
   }
}

/// The names a level or a map gives, and whether they start over; nothing for a value of another form.
struct NameStep
{
   json::Array names;
   bool starts_over = false;
};

std::optional<NameStep> names_given(const json::Value& value)
{
   if (value.array() != nullptr)
   {
      return NameStep{*value.array(), false};
   }

   const json::Object* start_over = value.object();
   const json::Array* names = start_over != nullptr && start_over->size() == 1
      ? start_over->array(WorldTree::kReplaceKey) : nullptr;

   return names != nullptr ? std::optional(NameStep{*names, true}) : std::nullopt;
}

/// A path the world file gives, as the map's file would give it.
std::string relative_to_map(const std::string& path, const std::filesystem::path& map_path,
                            const std::filesystem::path& world_path)
{
   std::filesystem::path file = full_path(world_path.parent_path() / path);

   // A path to a folder ends with an empty name.
   if (!file.has_filename())
   {
      file = file.parent_path();
   }

   return file.lexically_relative(full_path(map_path).parent_path()).generic_string();
}

/// Gives the warps that name no transition a map's.
void give_warps(json::Object& map, const json::Value& transition)
{
   const json::Object* events = map.child(kEventsKey);

   if (events == nullptr || events->array(kWarpsKey) == nullptr)
   {
      return;
   }

   json::Array& warps = *map.edit_child(kEventsKey)->edit_array(kWarpsKey);

   for (size_t i = 0; i < warps.size(); i++)
   {
      const json::Object* warp = warps[i].object();

      if (warp != nullptr && warp->get(kTransitionKey).is_null())
      {
         warps.edit(i).edit_object()->set(kTransitionKey, transition);
      }
   }
}

} // namespace

const TreeRule* tree_rule(std::string_view key)
{
   auto found =
      std::find_if(kTreeRules.begin(), kTreeRules.end(), [&](const TreeRule& rule) { return rule.key == key; });
   return found != kTreeRules.end() ? &*found : nullptr;
}

// -- reading ----------------------------------------------------------------------------------------------------------

/// Reads a tree out of a world manifest.
class WorldTree::Reader
{
public:
   Reader(WorldTree& tree, const std::vector<std::string>& map_names, bool duplicates_allowed) :
      tree_(tree), map_names_(map_names), duplicates_allowed_(duplicates_allowed)
   {
   }

   void read(const json::Value& given)
   {
      const json::Array* worlds = given.array();
      require(worlds != nullptr && !worlds->empty(), message("world ", kKey, ": a list of one or more worlds"));

      for (size_t i = 0; i < worlds->size(); i++)
      {
         read_world((*worlds)[i], message("world ", kKey, " ", i));
      }

      check_all("world", worlds_);
      check_all("region", regions_);
      check_all("subregion", subregions_);
      check_every_map_is_placed();
   }

private:
   /// The levels of one kind; their names are unique among themselves.
   struct Levels
   {
      std::vector<const Level*> all;
      std::map<std::string, std::string> places;   ///< Where each name was given.
   };

   void read_world(const json::Value& given, const std::string& where)
   {
      const Level& world = read_level(given, kWorldForm, worlds_, where, nullptr);
      const json::Array& regions = children(given, kWorldForm, world);

      for (size_t i = 0; i < regions.size(); i++)
      {
         read_region(regions[i], message(world.title, " region ", i), world);
      }
   }

   void read_region(const json::Value& given, const std::string& where, const Level& world)
   {
      const Level& region = read_level(given, kRegionForm, regions_, where, &world);
      const json::Array& subregions = children(given, kRegionForm, region);

      for (size_t i = 0; i < subregions.size(); i++)
      {
         const Level& subregion = read_level(subregions[i], kSubregionForm, subregions_,
                                             message(region.title, " subregion ", i), &region);
         place_maps(*subregions[i].object(), subregion);
      }
   }

   static const json::Array& children(const json::Value& given, const LevelForm& kind, const Level& owner)
   {
      const json::Array* listed = given.object()->array(kind.children);
      require(listed != nullptr && !listed->empty(),
              message(owner.title, ": ", kind.children, " lists one or more ", kind.children));
      return *listed;
   }

   /// Reads a level, without what is in it.
   const Level& read_level(const json::Value& raw, const LevelForm& kind, Levels& levels, const std::string& where,
                           const Level* parent)
   {
      const json::Object& given = manifests::check_keys(raw, kind.keys, where);
      const std::string* name = given.text("name");
      require(name != nullptr && is_name(*name), message(where, ": needs a name (", kNameRule, ")"));

      auto [place, is_new] = levels.places.try_emplace(*name, where);
      require(is_new, message(where, ": another ", kind.name, " is named ", json::repr(*name), " (", place->second,
                              ")"));

      auto level = std::make_unique<Level>();
      level->kind = kind.name;
      level->name = *name;
      level->index = static_cast<int>(levels.all.size());
      level->title = message(kind.name, " ", json::repr(*name));
      level->parent = parent;
      const json::Value& label = given.get("label");

      if (!label.is_null())
      {
         require(label.text() != nullptr && !trimmed(*label.text()).empty(),
                 message(level->title, " label: a name to show (text, not empty)"));
         level->shown = *label.text();
      }

      level->rules = read_rules(given.get("rules"), level->title);
      levels.all.push_back(level.get());
      tree_.levels_.push_back(std::move(level));
      return *levels.all.back();
   }

   /// A level's rules out of their groups, checked.
   json::Object read_rules(const json::Value& raw, const std::string& where) const
   {
      json::Object rules;

      if (raw.is_null())
      {
         return rules;
      }

      require(raw.object() != nullptr, message(where, " rules: expected an object of groups (", kGroups, ")"));

      for (const auto& [group, body] : *raw.object())
      {
         std::string at = message(where, " rules ", group);
         std::vector<std::string> known;

         for (const TreeRule& rule : kTreeRules)
         {
            if (rule.group == group)
            {
               known.emplace_back(rule.key);
            }
         }

         require(!known.empty(), message(where, " rules: unknown group ", json::repr(group), " (the groups: ", kGroups,
                                         ")"));
         require(body.object() != nullptr, at + ": expected an object");

         for (const auto& [key, value] : *body.object())
         {
            require(contains(known, key), message(at, ": unknown rule ", json::repr(key), " (the ", group, " rules: ",
                                                  join(known, ", "), ")"));
            tree_.check_rule(*tree_rule(key), value, message(at, " ", key));
            rules.set(key, value);
         }
      }

      return rules;
   }

   void place_maps(const json::Object& given, const Level& subregion)
   {
      json::Value raw = given.get("maps", json::Array());
      const json::Array* listed = raw.array();
      require(listed != nullptr && listed->texts().size() == listed->size(),
              subregion.title + ": maps lists map names");

      for (const std::string& map : listed->texts())
      {
         require(contains(map_names_, map), message(subregion.title, ": unknown map ", json::repr(map)));
         auto [place, is_new] = tree_.subregion_of_.try_emplace(map, &subregion);
         require(is_new, message(subregion.title, ": map ", json::repr(map), " is already in ", place->second->title,
                                 " (a map is in exactly one subregion)"));
      }
   }

   /// Checks what the levels of a kind must meet together.
   void check_all(std::string_view kind, const Levels& levels) const
   {
      require(levels.all.size() <= kMaxLevels,
              message("world ", kKey, ": ", levels.all.size(), " ", kind, "s; at most ", kMaxLevels));

      if (duplicates_allowed_)
      {
         return;
      }

      std::vector<display_names::Shown> shown;

      for (const Level* level : levels.all)
      {
         if (level->shown)
         {
            shown.emplace_back(level->title, *level->shown);
         }
      }

      if (std::optional<std::string> repeat = display_names::repeated(shown))
      {
         throw ManifestError(message("world ", kKey, ": ", *repeat));
      }
   }

   void check_every_map_is_placed() const
   {
      std::vector<std::string> missing;

      for (const std::string& map : map_names_)
      {
         if (!tree_.subregion_of_.contains(map))
         {
            missing.push_back(json::repr(map));
         }
      }

      require(missing.empty(), message("world ", kKey, ": map(s) ", join(missing, ", "),
                                       " are in no subregion (with a tree, every map is in exactly one)"));
   }

   WorldTree& tree_;
   const std::vector<std::string>& map_names_;
   bool duplicates_allowed_;
   Levels worlds_;
   Levels regions_;
   Levels subregions_;
};

std::shared_ptr<const WorldTree> WorldTree::read(const json::Object& world, const std::vector<std::string>& map_names)
{
   json::Object stripped = *manifests::strip(world).object();
   bool duplicates_allowed = display_names::duplicates_allowed(stripped);
   const json::Value& given = stripped.get(kKey);

   if (given.is_null())
   {
      return nullptr;
   }

   std::shared_ptr<WorldTree> tree(new WorldTree());
   const json::Object* locations = stripped.child("locations");
   const json::Array* levels = stripped.array("darkness_levels");
   tree->lists_ = {texts_in(stripped, "map_tags"), texts_in(stripped, "map_kinds"),
                   locations != nullptr ? locations->keys() : std::vector<std::string>(),
                   levels != nullptr ? static_cast<int64_t>(levels->size()) : kDefaultDarknessLevels,
                   {{"map_kinds", stripped.get("map_kinds", json::Array())}}};

   Reader(*tree, map_names, duplicates_allowed).read(given);
   return tree;
}

// -- rules ------------------------------------------------------------------------------------------------------------

void WorldTree::check_rule(const TreeRule& rule, const json::Value& value, const std::string& where) const
{
   if (rule.key == "can_run" || rule.key == "escape_point")
   {
      require(value.flag() != nullptr, where + ": true or false");
   }
   else if (rule.key == "darkness")
   {
      const int64_t* level = value.integer();
      require(level != nullptr && *level >= 0 && *level <= lists_.darkest,
              message(where, ": a level from 0 to the world's darkest, ", lists_.darkest));
   }
   else if (rule.key == "tags")
   {
      check_names(value, &lists_.tags, kTagNames, where);
   }
   else if (rule.key == "rule_modules")
   {
      check_names(value, nullptr, kModuleNames, where);
   }
   else if (rule.key == "flight_menu")
   {
      check_choice(value, kFlightMenus, where);
   }
   else if (rule.key == kTransitionKey)
   {
      check_choice(value, kTransitions, where);
   }
   else if (rule.key == "encounters")
   {
      const std::string* path = value.text();
      require(path != nullptr && !path->empty() && !manifests::is_absolute(*path),
              where + ": a capsule.encounters/1 file, relative to the world file");
   }
   else if (rule.key == "location")
   {
      check_known(value, lists_.locations, "locations", where);
   }
   else if (rule.key == "kind")
   {
      check_known(value, lists_.kinds, "map_kinds", where);
   }
   else
   {
      check_fades(value, where);
   }
}

void WorldTree::check_fades(const json::Value& value, const std::string& where) const
{
   std::vector<std::string> kinds;

   try
   {
      kinds = world_rules::map_kinds(lists_.kinds_source);
   }
   catch (const ManifestError& e)
   {
      throw ManifestError(message(where, ": ", e.what()));
   }

   const json::Array* rules = value.array();
   require(rules != nullptr && rules->size() <= static_cast<size_t>(FadeRule::kMaxRules),
           message(where, ": world: fade_rules must be a list of at most ", FadeRule::kMaxRules, " rules"));

   world_rules::read_fades(value, kinds, where + ": rule");
}

// -- resolving --------------------------------------------------------------------------------------------------------

std::vector<const WorldTree::Level*> WorldTree::levels_of(const std::string& name) const
{
   std::vector<const Level*> levels;

   for (const Level* level = subregion_of_.at(name); level != nullptr; level = level->parent)
   {
      levels.push_back(level);
   }

   return levels;
}

WorldTree::Place WorldTree::placed(const Level& level)
{
   Place made = {.kind = level.kind, .name = level.name, .index = level.index};

   for (const Level* above = &level; above != nullptr; above = above->parent)
   {
      if (above->kind == kRegion)
      {
         made.region = above->index;
      }
      else if (above->kind == kWorld)
      {
         made.world = above->index;
      }
   }

   return made;
}

std::vector<WorldTree::Place> WorldTree::places() const
{
   std::vector<Place> found;

   for (const char* kind : {kWorld, kRegion, kSubregion})
   {
      for (const std::unique_ptr<const Level>& level : levels_)
      {
         if (level->kind == kind)
         {
            found.push_back(placed(*level));
         }
      }
   }

   return found;
}

std::optional<WorldTree::Place> WorldTree::find(const std::string& kind, const std::string& name) const
{
   for (const std::unique_ptr<const Level>& level : levels_)
   {
      if (level->kind == kind && level->name == name)
      {
         return placed(*level);
      }
   }

   return std::nullopt;
}

std::optional<WorldTree::Place> WorldTree::place_of(const std::vector<std::string>& maps,
                                                    const std::string& where) const
{
   std::vector<std::vector<const Level*>> chains;

   for (const std::string& map : maps)
   {
      if (subregion_of_.contains(map))
      {
         chains.push_back(levels_of(map));
      }
   }

   if (chains.empty())
   {
      return std::nullopt;
   }

   for (size_t depth = 0; depth < chains.front().size(); depth++)
   {
      const Level* level = chains.front()[depth];

      if (std::ranges::all_of(chains, [&](const auto& chain) { return chain[depth] == level; }))
      {
         return placed(*level);
      }
   }

   std::set<std::string> worlds;

   for (const std::vector<const Level*>& chain : chains)
   {
      worlds.insert(chain.back()->name);
   }

   throw ManifestError(message(where, ": its maps span the worlds ", join({worlds.begin(), worlds.end()}, ", "),
                               " (an area stays in one world)"));
}

std::string WorldTree::Place::label() const
{
   return message(kind, " ", json::repr(name));
}

bool WorldTree::Place::is_in(const Place& other) const
{
   if (other.kind == kWorld)
   {
      return world == other.index;
   }

   return other.kind == kRegion ? region == other.index : kind == kSubregion && index == other.index;
}

std::string WorldTree::location_of(const std::string& name) const
{
   for (const Level* level : levels_of(name))
   {
      if (const std::string* location = level->rules.text("location"))
      {
         return *location;
      }
   }

   return "";
}

std::vector<RuleValue> WorldTree::rules_of(const std::string& name, const json::Object& map) const
{
   /// A value and what gave it.
   using Step = std::pair<json::Value, std::string>;

   std::string where = "map " + json::repr(name);

   // The map compiler never sees these keys, so they are checked here; the engine checks the modules first.
   const TreeRule& modules = *tree_rule("rule_modules");
   json::Value own_modules = manifests::strip(map.get(modules.key));

   if (!own_modules.is_null())
   {
      check_rule(modules, own_modules, message(where, " ", modules.key));
   }

   std::vector<const Level*> levels = levels_of(name);
   std::vector<RuleValue> resolved;

   for (const TreeRule& rule : kTreeRules)
   {
      json::Value own = manifests::strip(map.get(rule.key));

      if (!own.is_null() && rule.is_tree_only)
      {
         check_rule(rule, own, message(where, " ", rule.key));
      }

      // The values given, nearest first.
      std::vector<Step> steps;

      if (!own.is_null())
      {
         steps.emplace_back(own, kMapSource);
      }

      for (const Level* level : levels)
      {
         if (const json::Value* value = level->rules.find(rule.key))
         {
            steps.emplace_back(*value, level->title);
         }
      }

      RuleValue result = {&rule, {}, {}};

      if (steps.empty())
      {
         resolved.push_back(std::move(result));
         continue;
      }

      std::vector<std::string> sources;

      if (rule.combine == RuleCombine::Nearest)
      {
         result.value = steps.front().first;
         sources = {steps.front().second};
      }
      else if (rule.combine == RuleCombine::Fades)
      {
         json::Array rules;

         for (const auto& [value, source] : steps)
         {
            for (const json::Value& fade : *value.array())
            {
               rules.add(fade);
               sources.push_back(source);
            }
         }

         result.value = rules.empty() ? json::Value() : json::Value(std::move(rules));
      }
      else
      {
         json::Array joined;
         bool are_names = true;

         for (auto step = steps.rbegin(); step != steps.rend(); ++step)
         {
            std::optional<NameStep> given = names_given(step->first);

            if (!given)
            {
               // Not a form a map's tags may have: the map compiler says so.
               are_names = false;
               break;
            }

            if (given->starts_over)
            {
               joined = {};
               sources.clear();
            }

            for (const json::Value& added : given->names)
            {
               if (!holds(joined, added))
               {
                  joined.add(added);
                  sources.push_back(step->second);
               }
            }
         }

         if (are_names)
         {
            result.value = std::move(joined);
         }

         // An empty list came from the last one to say something.
         if (are_names && sources.empty())
         {
            sources = {steps.front().second};
         }
      }

      result.source = result.value.is_null() ? "" : join(distinct(sources), ", ");
      resolved.push_back(std::move(result));
   }

   return resolved;
}

json::Object WorldTree::resolved_map(const std::string& name, const json::Object& map,
                                     const std::filesystem::path& map_path,
                                     const std::filesystem::path& world_path) const
{
   json::Object filled = map;
   json::Value transition;

   for (const RuleValue& resolved : rules_of(name, map))
   {
      const TreeRule& rule = *resolved.rule;

      if (rule.key == kTransitionKey)
      {
         transition = resolved.value;
      }

      if (rule.is_tree_only)
      {
         // The game's tree tables (or the warps below) hold it, not the map.
         filled.remove(rule.key);
      }
      else if (rule.combine == RuleCombine::Names)
      {
         if (resolved.value.array() != nullptr && (!resolved.value.array()->empty() || filled.contains(rule.key)))
         {
            filled.set(rule.key, resolved.value);
         }
      }
      else if (!resolved.value.is_null() && resolved.source != kMapSource)
      {
         filled.set(rule.key, rule.key == "encounters"
                                 ? json::Value(relative_to_map(*resolved.value.text(), map_path, world_path))
                                 : resolved.value);
      }
   }

   if (!transition.is_null())
   {
      give_warps(filled, transition);
   }

   return filled;
}

} // namespace jasper
