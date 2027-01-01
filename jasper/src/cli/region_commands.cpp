/// @file
/// See region_commands.h.
#include "region_commands.h"

#include <cstdio>
#include <algorithm>
#include <functional>
#include <map>
#include <optional>

#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "worlds/game_file.h"
#include "worlds/world.h"
#include "worlds/world_regions.h"

namespace jasper::region_commands
{

const char* const kUsage = R"(jasper regions show FILE                       the worlds tree with its maps
jasper regions explain FILE [MAP]              what every map's rules come to, and what gives each
jasper regions rules FILE KIND NAME            one level's rules, its own and those it inherits
jasper regions add FILE KIND NAME [--in P]     a new world, region (in a world) or subregion (in a region)
jasper regions rename FILE KIND NAME NEW
jasper regions remove FILE KIND NAME           a level that holds no map
jasper regions move FILE MAP SUBREGION         puts a map into another subregion
jasper regions set FILE KIND NAME RULE VALUE   a level's rule (VALUE is JSON, or a name)
jasper regions clear FILE KIND NAME RULE
jasper regions label FILE KIND NAME [TEXT]     the name a player sees (no TEXT: none)
jasper regions from-groups FILE [--name N]     builds the tree from the map groups
jasper regions advanced FILE [--duplicate-display-names on|off]
jasper regions map-set FILE MAP RULE VALUE     a map's own flight_menu, transition or fade_rules
jasper regions map-clear FILE MAP RULE)";

namespace
{

constexpr std::string_view kIndent = "  ";
constexpr std::string_view kOn = "on";
constexpr std::string_view kOff = "off";
constexpr std::string_view kParentOption = "--in";
constexpr std::string_view kNameOption = "--name";
constexpr std::string_view kDuplicatesOption = "--duplicate-display-names";

using Words = std::vector<std::string>;
using Change = std::function<void(json::Object& manifest)>;

/// Where a level command's words are, counted from the file.
enum LevelWord : size_t
{
   kKind,
   kName,
   kRule,
   kRuleValue,
};

/// Where a map command's words are.
enum MapWord : size_t
{
   kMap,
   kMapRule,
   kMapValue,
};

void print_line(const std::string& line)
{
   std::puts(line.c_str());
}

LevelRef level_of(const Words& words)
{
   std::optional<LevelKind> kind = level_kind(words[kKind]);

   if (!kind)
   {
      throw DocumentError(message("the kinds of level are world, region and subregion, not ", words[kKind]));
   }

   return {*kind, words[kName]};
}

/// Takes an option and its value out of the words.
std::optional<std::string> take_option(Words& words, std::string_view option)
{
   int position = index_of(words, option);

   if (position < 0 || static_cast<size_t>(position) + 1 >= words.size())
   {
      return std::nullopt;
   }

   auto first = words.begin() + position;
   std::string value = *(first + 1);
   words.erase(first, first + 1 + 1);
   return value;
}

/// Saves the world and says which field actions followed a rename.
void save(World& world)
{
   std::ranges::for_each(world.save_all(), print_line);
}

/// Changes a file of the world and saves it, unless the world does not compile then.
void change_checked(World& world, Document& document, const std::string& label, const Change& change)
{
   document.edit(label, [&] { change(document.edit_data()); });

   if (std::optional<std::string> problem = world.problem())
   {
      throw ManifestError(*problem);
   }

   save(world);
}

void change_world(World& world, const std::string& label, const Change& change)
{
   change_checked(world, world.file(), label, change);
}

void change_map(World& world, const std::string& map, const std::string& label, const Change& change)
{
   if (!contains(world.map_names(), map))
   {
      throw DocumentError("the world has no map " + json::repr(map));
   }

   change_checked(world, world.map(map), label, change);
}

void print_rules(const std::vector<RuleValue>& rules)
{
   for (const auto& [rule, value, source] : rules)
   {
      if (!value.is_null())
      {
         print_line(message(kIndent, rule->group, ".", rule->key, " = ", world_regions::shown_value(*rule, value),
                            "   (", source, ")"));
      }
   }
}

void print_tree(const json::Object& world, const std::vector<LevelNode>& nodes, const std::string& indent)
{
   for (const LevelNode& node : nodes)
   {
      if (!node.kind)
      {
         print_line(indent + node.name);
         continue;
      }

      const json::Object* level = world_regions::find(world, {*node.kind, node.name});
      std::optional<std::string> label = level != nullptr ? world_regions::label_of(*level) : std::nullopt;
      print_line(message(indent, name_of(*node.kind), " ", node.name,
                         label ? message(" (", json::repr(*label), ")") : ""));
      print_tree(world, node.children, indent + std::string(kIndent));
   }
}

// -- commands ---------------------------------------------------------------------------------------------------------

void show(World& world, const Words&)
{
   const json::Object& data = world.file().data();

   if (!world_regions::has_tree(data))
   {
      print_line("no worlds tree (`regions from-groups` builds one from the map groups, `regions add` starts one)");
      return;
   }

   print_tree(data, world_regions::tree(data, world.map_names()), "");
}

void explain(World& world, const Words& words)
{
   std::vector<std::string> maps = world.map_names();

   if (!words.empty() && !contains(maps, words[kMap]))
   {
      throw DocumentError("the world has no map " + json::repr(words[kMap]));
   }

   if (world.tree() == nullptr)
   {
      throw DocumentError("the world has no worlds tree");
   }

   for (const std::string& map : words.empty() ? maps : words)
   {
      MapPlace place = world_regions::place_of(world.file().data(), map);
      std::vector<RuleValue> rules = world.map_rules(map);
      print_line(message(map, ": ", place.world, " / ", place.region, " / ", place.subregion));
      print_rules(rules);
   }
}

void rules(World& world, const Words& words)
{
   LevelRef level = level_of(words);
   std::vector<RuleValue> found = world_regions::level_rules(world.file().data(), level);
   print_line(message(name_of(level.kind), " ", level.name, ":"));

   for (const auto& [rule, value, source] : found)
   {
      if (!value.is_null())
      {
         print_line(message(kIndent, rule->group, ".", rule->key, " = ", json::format_flat(value), "   (", source,
                            ")"));
      }
   }
}

void add(World& world, const Words& given)
{
   Words words = given;
   std::optional<std::string> parent = take_option(words, kParentOption);

   if (words.size() != kRule)
   {
      throw DocumentError("add takes a kind, a name and --in PARENT");
   }

   LevelRef level = level_of(words);

   if (level.kind != LevelKind::World && !parent)
   {
      throw DocumentError(message("a ", name_of(level.kind), " needs --in (its ",
                                  level.kind == LevelKind::Region ? "world" : "region", ")"));
   }

   world.file().edit(message("Add ", name_of(level.kind)), [&]
   {
      world_regions::add_level(world.file().edit_data(), level, parent.value_or(""));
   });

   // A new level holds no map yet, so the world may not compile until one moves in: it is saved without the check.
   save(world);
   print_line(message("added ", name_of(level.kind), " ", level.name));
}

void rename(World& world, const Words& words)
{
   change_world(world, "Rename level", [&](json::Object& data)
   {
      world_regions::rename_level(data, level_of(words), words[kRule]);
   });
}

void remove(World& world, const Words& words)
{
   change_world(world, "Remove level", [&](json::Object& data) { world_regions::remove_level(data, level_of(words)); });
}

void move(World& world, const Words& words)
{
   change_world(world, "Move map", [&](json::Object& data)
   {
      world_regions::move_map(data, words[kMap], words[kMapRule]);
   });
}

void set(World& world, const Words& words)
{
   change_world(world, "Set rule", [&](json::Object& data)
   {
      world_regions::set_rule(data, level_of(words), words[kRule], world_regions::typed_value(words[kRuleValue]));
   });
}

void clear(World& world, const Words& words)
{
   change_world(world, "Clear rule", [&](json::Object& data)
   {
      world_regions::set_rule(data, level_of(words), words[kRule], nullptr);
   });
}

void label(World& world, const Words& words)
{
   change_world(world, "Set label", [&](json::Object& data)
   {
      world_regions::set_label(data, level_of(words), words.size() > kRule ? words[kRule] : "");
   });
}

void from_groups(World& world, const Words& given)
{
   Words words = given;
   std::optional<std::string> name = take_option(words, kNameOption);

   if (!words.empty())
   {
      throw DocumentError("from-groups takes only --name NAME");
   }

   change_world(world, "Worlds tree from map groups", [&](json::Object& data)
   {
      world_regions::build_from_groups(data, name.value_or(""));
   });
   print_line("built the worlds tree of " + world.file().path().string());
}

void advanced(World& world, const Words& given)
{
   Words words = given;
   std::optional<std::string> wanted = take_option(words, kDuplicatesOption);

   if (!words.empty() || (wanted && *wanted != kOn && *wanted != kOff))
   {
      throw DocumentError(message("advanced takes only ", kDuplicatesOption, " on or off"));
   }

   if (wanted)
   {
      change_world(world, "Advanced configuration", [&](json::Object& data)
      {
         world_regions::allow_duplicates(data, *wanted == kOn);
      });
   }

   bool are_allowed = world_regions::duplicates_allowed(world.file().data());
   print_line(message("duplicate_display_names: ", are_allowed ? kOn : kOff));
}

void map_set(World& world, const Words& words)
{
   change_map(world, words[kMap], "Set map rule", [&](json::Object& data)
   {
      world_regions::set_map_rule(data, words[kMapRule], world_regions::typed_value(words[kMapValue]));
   });
}

void map_clear(World& world, const Words& words)
{
   change_map(world, words[kMap], "Clear map rule", [&](json::Object& data)
   {
      world_regions::set_map_rule(data, words[kMapRule], nullptr);
   });
}

/// A command, with how many words may follow the file.
struct Command
{
   void (*run)(World& world, const Words& words);
   size_t fewest;
   size_t most;
};

/// An option and its value.
constexpr size_t kOptionWords = 2;

const std::map<std::string, Command> kCommands = {
   {"show", {show, 0, 0}},
   {"explain", {explain, 0, kMap + 1}},
   {"rules", {rules, kName + 1, kName + 1}},
   {"add", {add, kName + 1, kName + 1 + kOptionWords}},
   {"rename", {rename, kRule + 1, kRule + 1}},
   {"remove", {remove, kName + 1, kName + 1}},
   {"move", {move, kMapRule + 1, kMapRule + 1}},
   {"set", {set, kRuleValue + 1, kRuleValue + 1}},
   {"clear", {clear, kRule + 1, kRule + 1}},
   {"label", {label, kName + 1, kRule + 1}},
   {"from-groups", {from_groups, 0, kOptionWords}},
   {"advanced", {advanced, 0, kOptionWords}},
   {"map-set", {map_set, kMapValue + 1, kMapValue + 1}},
   {"map-clear", {map_clear, kMapRule + 1, kMapRule + 1}},
};

} // namespace

bool run(const std::vector<std::string>& arguments)
{
   /// The words before a command's own: its name and the file.
   constexpr size_t kLeading = 2;

   if (arguments.size() < kLeading)
   {
      return false;
   }

   auto command = kCommands.find(arguments[0]);
   Words words(arguments.begin() + kLeading, arguments.end());

   if (command == kCommands.end() || words.size() < command->second.fewest || words.size() > command->second.most)
   {
      return false;
   }

   World world(game_file::world_path(arguments[1]));
   command->second.run(world, words);
   return true;
}

} // namespace jasper::region_commands
