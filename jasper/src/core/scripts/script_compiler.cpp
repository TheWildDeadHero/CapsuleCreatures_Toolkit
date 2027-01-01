/// @file
/// See script_compiler.h. This part runs a compile and reads the declarations.
#include "scripts/script_compiler.h"

#include <algorithm>
#include <cstdint>

#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"
#include "worlds/map_format.h"

namespace jasper
{

using namespace script_nodes;

namespace script_nodes
{

std::string kind_of(const ScriptNode& node)
{
   return node.text_or("k", "");
}

bool is_set(const ScriptNode& node, const char* key)
{
   return node.get(key).is_truthy();
}

std::vector<int64_t> numbers(const ScriptNode& node, const char* key)
{
   std::vector<int64_t> found;

   if (const json::Array* listed = node.array(key))
   {
      for (const json::Value& value : *listed)
      {
         if (value.integer() != nullptr)
         {
            found.push_back(*value.integer());
         }
      }
   }

   return found;
}

std::string listed(const std::vector<std::string>& names, const std::string& none)
{
   return names.empty() ? none : join(names, ", ");
}

} // namespace script_nodes

namespace
{

constexpr int kMaxMartItems = 0xFFFF;
constexpr int kMaxRouteSteps = 256;

/// The highest outcome of a step effect: nothing, hurt, survived, fainted.
constexpr int kLastOutcome = 3;

/// The variables that keep where to escape to.
constexpr const char* kEscape[] = {"escape_map_hi", "escape_map_lo", "escape_x", "escape_y", "escape_facing"};

/// Notes the source in every node, for the messages.
void stamp(json::Value& value, const std::string& file)
{
   if (json::Array* listed = value.edit_array())
   {
      for (json::Value& entry : listed->edit_all())
      {
         stamp(entry, file);
      }
   }
   else if (json::Object* node = value.edit_object())
   {
      for (const std::string& key : node->keys())
      {
         stamp(*node->edit(key), file);
      }

      node->set("file", file);
   }
}

/// Whether a part of a source changes the darkness somewhere.
bool has_darkness(const json::Value& value)
{
   if (const json::Array* listed = value.array())
   {
      return std::any_of(listed->begin(), listed->end(), has_darkness);
   }

   const json::Object* node = value.object();
   return node != nullptr && (node->get("k").is("darkness") ||
                              std::any_of(node->begin(), node->end(), [](const json::Object::Entry& entry)
                              {
                                 return has_darkness(entry.second);
                              }));
}

/// A text as a source writes it.
std::string quoted(const std::string& text)
{
   std::string made = "\"";

   for (char letter : text)
   {
      switch (letter)
      {
      case '\\':
      case '"':
         made += '\\';
         made += letter;
         break;

      case '\n':
         made += "\\n";
         break;

      default:
         made += letter;
      }
   }

   return made + "\"";
}

ScriptPlace place_of_node(const ScriptNode& node)
{
   return {node.text_or("file", ""), static_cast<int>(node.integer("line", 0)),
           static_cast<int>(node.integer("col", 0))};
}

} // namespace

ScriptCompiler::ScriptCompiler(const json::Object& manifest, const ScriptLanguage& language, Inputs inputs)
   : language_(language), inputs_(std::move(inputs)), manifest_(manifest)
{
   try
   {
      run();
   }
   catch (const ScriptError& problem)
   {
      diagnostics_.push_back({true, problem.reason(), problem.place()});
   }
   catch (const StudioError& problem)
   {
      error(problem.what());
   }
}

// -- what others read -------------------------------------------------------------------------------------------------

const std::vector<ScriptDiagnostic>& ScriptCompiler::diagnostics() const
{
   return diagnostics_;
}

bool ScriptCompiler::has_errors() const
{
   return std::any_of(diagnostics_.begin(), diagnostics_.end(), [](const ScriptDiagnostic& d) { return d.is_error; });
}

const std::optional<ScriptBank>& ScriptCompiler::bank() const
{
   return bank_;
}

const std::map<std::string, int>& ScriptCompiler::operation_counts() const
{
   return operation_counts_;
}

const ScriptCompiler::Declarations& ScriptCompiler::flags() const
{
   return flags_;
}

const ScriptCompiler::Declarations& ScriptCompiler::variables() const
{
   return variables_;
}

const ScriptCompiler::Declarations& ScriptCompiler::constants() const
{
   return constants_;
}

const ScriptCompiler::Declarations& ScriptCompiler::natives() const
{
   return natives_;
}

const ScriptCompiler::Declarations& ScriptCompiler::scripts() const
{
   return scripts_;
}

const ScriptCompiler::Declarations& ScriptCompiler::maps() const
{
   return maps_;
}

const ScriptCompiler::Declarations& ScriptCompiler::movements() const
{
   return movements_;
}

const ScriptCompiler::Declarations& ScriptCompiler::marts() const
{
   return marts_;
}

const ScriptCompiler::Declarations& ScriptCompiler::route_steps() const
{
   return route_steps_;
}

// -- diagnostics ------------------------------------------------------------------------------------------------------

void ScriptCompiler::error(const std::string& reason)
{
   diagnostics_.push_back({true, reason, {}});
}

void ScriptCompiler::error(const std::string& reason, const ScriptNode& node)
{
   diagnostics_.push_back({true, reason, place_of_node(node)});
}

void ScriptCompiler::warn(const std::string& reason, const ScriptNode& node)
{
   diagnostics_.push_back({false, reason, place_of_node(node)});
}

// -- the run ----------------------------------------------------------------------------------------------------------

void ScriptCompiler::run()
{
   settings_ = ScriptSettings::read(manifest_, language_.machine);

   if (!manifest_.get("battle").is_null())
   {
      if (manifest_.text("battle") == nullptr)
      {
         throw ScriptError("battle must name the game's battle manifest");
      }

      if (!manifest_.get(ScriptBattle::kLayoutKey).is_null())
      {
         throw ScriptError("a record layout is for a game without battle data: this manifest names \"battle\"");
      }

      battle_ = inputs_.battle();
   }

   if (!manifest_.get("bestiary").is_null() && manifest_.text("bestiary") == nullptr)
   {
      throw ScriptError("bestiary must name the game's bestiary manifest");
   }

   bestiary_ = inputs_.bestiary();

   if (const json::Value& layout = manifest_.get(ScriptBattle::kLayoutKey); !layout.is_null())
   {
      if (layout.text() == nullptr)
      {
         throw ScriptError("record_layout must name the game's record layout file");
      }

      battle_ = inputs_.battle();
   }

   placeholders_.emplace(manifest_, inputs_.page, battle_);
   inputs_.save_history();
   std::vector<std::vector<ScriptNode>> files;
   bool uses_darkness = false;

   for (const std::string& path : settings_->sources)
   {
      if (std::optional<std::vector<ScriptNode>> items = parse(path))
      {
         uses_darkness = uses_darkness || std::any_of(items->begin(), items->end(), has_darkness);
         files.push_back(std::move(*items));
      }
   }

   std::vector<std::vector<ScriptNode>> implied = implicit_declarations(uses_darkness);
   files.insert(files.end(), implied.begin(), implied.end());

   for (const std::vector<ScriptNode>& items : files)
   {
      Statements listed;
      std::transform(items.begin(), items.end(), std::back_inserter(listed), [](const ScriptNode& n) { return &n; });
      declare(listed);
   }

   number_declarations();
   build_bank();
}

std::optional<std::vector<ScriptNode>> ScriptCompiler::parse(const std::string& path)
{
   std::string source;

   try
   {
      source = inputs_.source(path);
   }
   catch (const StudioError& problem)
   {
      diagnostics_.push_back({true, problem.what(), {path}});
      return std::nullopt;
   }

   try
   {
      return declarations(source, path);
   }
   catch (const ScriptError& problem)
   {
      diagnostics_.push_back({true, problem.reason(), problem.place()});
      return std::nullopt;
   }
}

std::vector<ScriptNode> ScriptCompiler::declarations(const std::string& source, const std::string& file) const
{
   std::vector<ScriptNode> items = ScriptParser(source, file, language_).declarations();

   for (ScriptNode& item : items)
   {
      json::Value value = std::move(item);
      stamp(value, file);
      item = *value.object();
   }

   return items;
}

// -- what the battle and world manifests declare ----------------------------------------------------------------------

std::vector<std::vector<ScriptNode>> ScriptCompiler::implicit_declarations(bool uses_darkness)
{
   const std::string battle_file = manifest_.text_or("battle", "");
   const std::string names_file = split_once(battle_file, ':').first;
   const std::string& permanent = language_.lifetimes[0];
   std::vector<std::vector<ScriptNode>> files;

   auto add = [&](const std::string& file, const std::vector<std::string>& lines)
   {
      files.push_back(declarations(join(lines, "\n") + "\n", file));

      for (const ScriptNode& item : files.back())
      {
         for (ScriptName::Kind kind : {ScriptName::Kind::Flag, ScriptName::Kind::Variable, ScriptName::Kind::Native})
         {
            if (kind_of(item) == ScriptName::word_of(kind))
            {
               used_.insert({kind, item.text_or("name", "")});
            }
         }
      }
   };

   if (!battle_.field_effects.empty())
   {
      std::vector<std::string> lines;

      for (const ScriptBattle::FieldEffect& effect : battle_.field_effects)
      {
         lines.push_back(message("var ", effect.variable(), " : u16 ", permanent, ";"));

         if (effect.expiry)
         {
            lines.push_back(message("script ", effect.end_script(), " { msgbox ", quoted(*effect.expiry),
                                    "; close_msg; }"));
         }
      }

      add(battle_file + ": field_effects", lines);
   }

   const ScriptWorld* world = inputs_.world ? &*inputs_.world : nullptr;
   bool is_dark = uses_darkness || (world != nullptr && world->is_dark);

   if (!battle_.field_actions.empty() || is_dark ||
       (world != nullptr && (!world->flight_points.empty() || world->has_escape)))
   {
      add(field_action_file(), field_declarations(is_dark));
   }

   for (const ScriptName& name : requirements())
   {
      used_.insert(name);
   }

   if (!battle_.step_effects.empty())
   {
      std::vector<std::string> lines;

      for (const ScriptBattle::StepEffect& effect : battle_.step_effects)
      {
         lines.push_back(message("var ", effect.variable(), " : u16 ", permanent, " 0..", effect.every - 1, ";"));
      }

      if (std::any_of(battle_.step_effects.begin(), battle_.step_effects.end(),
                      [](const ScriptBattle::StepEffect& effect) { return effect.script.has_value(); }))
      {
         lines.push_back(message("var ", kStepMember, " : u8 map;"));
         lines.push_back(message("var ", kStepOutcome, " : u8 map 0..", kLastOutcome, ";"));
      }

      add(battle_file + ": step_effects", lines);
   }

   if (battle_.eggs.has_eggs)
   {
      add(names_file + ": eggs", {message("var ", ScriptBattle::Eggs::kMember, " : u8 map;")});
   }

   if (!battle_.calls.lists.empty())
   {
      add(names_file + ": calls", {message("var ", ScriptBattle::Calls::kMethod, " : u8 map;"),
                                   message("var ", ScriptBattle::Calls::kContact, " : u8 map;")});
   }

   if (world != nullptr)
   {
      used_.insert(world->uses.begin(), world->uses.end());
   }

   return files;
}

std::vector<std::string> ScriptCompiler::field_declarations(bool is_dark) const
{
   const std::string& permanent = language_.lifetimes[0];
   std::vector<std::string> lines;
   std::vector<std::string> asking;

   for (const ScriptBattle::FieldAction& action : battle_.field_actions)
   {
      if (action.question)
      {
         asking.push_back(message("script ", action.asking_script(), " { msg ", quoted(*action.question),
                                  "; yesno -> var(", kActionAnswer, "); close_msg; if var(", kActionAnswer,
                                  ") == 1 { call ", action.script, "; } }"));
      }
   }

   if (!battle_.field_actions.empty())
   {
      lines.push_back(message("var ", kActionMember, " : u8 map;"));
   }

   if (!asking.empty())
   {
      lines.push_back(message("var ", kActionAnswer, " : u8 map 0..1;"));
   }

   lines.insert(lines.end(), asking.begin(), asking.end());

   if (inputs_.world)
   {
      for (const FlightPoint& point : inputs_.world->flight_points)
      {
         lines.push_back(message("flag ", kFlightFlag, point.name, " : ", permanent, ";"));
      }

      if (inputs_.world->has_escape)
      {
         for (const char* name : kEscape)
         {
            lines.push_back(message("var ", name, " : u16 ", permanent, ";"));
         }
      }
   }

   if (is_dark)
   {
      // One more than the level, so 0 is the map's own; it lasts until the next map, also over a save.
      lines.push_back(message("var ", kDarkness, " : u8 map 0..", kMaxDarkness + 1, ";"));
   }

   return lines;
}

std::string ScriptCompiler::field_action_file() const
{
   const std::string* name = manifest_.text("battle");

   if (name == nullptr || name->empty())
   {
      name = manifest_.text("world");
   }

   return (name != nullptr ? *name : "None") + ": field_actions / flight_points";
}

std::string ScriptCompiler::manifest_name(const char* key) const
{
   return manifest_.text_or(key, "None");
}

std::vector<ScriptName> ScriptCompiler::requirements() const
{
   std::vector<std::string> expressions;

   for (const ScriptBattle::FieldAction& action : battle_.field_actions)
   {
      expressions.push_back(action.requirement);
   }

   expressions.insert(expressions.end(), battle_.expressions.begin(), battle_.expressions.end());
   return ScriptBattle::references(expressions);
}

// -- declarations -----------------------------------------------------------------------------------------------------

ScriptCompiler::Statements ScriptCompiler::chosen(const ScriptNode& node)
{
   return node.objects(is_chosen(node) ? "body" : "other");
}

bool ScriptCompiler::is_chosen(const ScriptNode& node)
{
   bool is_negated = is_set(node, "negate");

   if (const std::string* glitch = node.text("glitch"))
   {
      auto is_on = settings_->glitches.find(*glitch);

      if (is_on == settings_->glitches.end())
      {
         error(message("unknown glitch ", json::repr(*glitch),
                       " (the manifest's glitches list each glitch the sources name)"), node);
         return !is_negated;
      }

      return is_on->second != is_negated;
   }

   const json::Array* named = node.array("games");
   bool is_named = false;

   for (const json::Value& game : named != nullptr ? *named : json::Array())
   {
      is_named = is_named || game == settings_->game;

      if (settings_->games && std::find(settings_->games->begin(), settings_->games->end(), game) ==
                                 settings_->games->end())
      {
         std::vector<std::string> games;
         std::transform(settings_->games->begin(), settings_->games->end(), std::back_inserter(games), json::words);
         error(message("unknown game ", json::repr(game), " (games: ", join(games, ", "), ")"), node);
      }
   }

   return is_named != is_negated;
}

void ScriptCompiler::declare(const Statements& items)
{
   for (const ScriptNode* item : items)
   {
      std::string kind = kind_of(*item);

      if (kind == "when")
      {
         declare(chosen(*item));
      }
      else if (kind == "map_scripts")
      {
         declare_map(*item);
      }
      else
      {
         declare_name(*item);
      }
   }
}

void ScriptCompiler::declare_map(const ScriptNode& item)
{
   std::string name = item.text_or("name", "");

   if (!maps_.add(name, item))
   {
      error(message("map_scripts ", json::repr(name), " appears twice"), item);
   }
   else if (inputs_.world && !contains(inputs_.world->maps, name))
   {
      error(message("map ", json::repr(name), " is not in the world"), item);
   }
}

void ScriptCompiler::declare_name(const ScriptNode& item)
{
   std::string name = item.text_or("name", "");
   std::string place = message(item.text_or("file", ""), ":", item.integer("line", 0));

   if (auto other = places_.find(name); other != places_.end())
   {
      error(message(json::repr(name), " is already declared at ", other->second), item);
      return;
   }

   std::string in_capitals = capitals(name);

   if (auto other = capital_names_.find(in_capitals); other != capital_names_.end())
   {
      const auto& [other_name, other_place] = other->second;
      error(message(json::repr(name), " differs from ", json::repr(other_name), " (", other_place,
                    ") only in case; the IDs header names both ", in_capitals), item);
      return;
   }

   capital_names_[in_capitals] = {name, place};
   places_[name] = place;
   std::string kind = kind_of(item);

   if (kind == "flag")
   {
      flags_.add(name, item);
   }
   else if (kind == "var")
   {
      declare_variable(name, item);
   }
   else if (kind == "const")
   {
      int64_t value = item.integer("value", 0);

      if (value < INT32_MIN || value > INT32_MAX)
      {
         error("constants must fit 32 bits", item);
      }

      constants_.add(name, item);
   }
   else if (kind == "native")
   {
      int most = constant("kMaxNativeArgs");

      if (item.texts("params").size() > static_cast<size_t>(most))
      {
         error(message("a native takes at most ", most, " arguments"), item);
      }

      natives_.add(name, item);
   }
   else if (kind == "script")
   {
      scripts_.add(name, item);
   }
   else if (kind == "movement")
   {
      movements_.add(name, item);
   }
   else if (kind == "mart")
   {
      if (item.objects("items").size() > static_cast<size_t>(kMaxMartItems))
      {
         error(message("a mart lists at most ", kMaxMartItems, " items"), item);
      }

      marts_.add(name, item);
   }
   else
   {
      if (route_steps_.size() == static_cast<size_t>(kMaxRouteSteps))
      {
         error(message("at most ", kMaxRouteSteps, " game route steps"), item);
      }

      route_steps_.add(name, item);
   }
}

void ScriptCompiler::declare_variable(const std::string& name, ScriptNode item)
{
   std::string type = item.text_or("type", "");
   auto found = ScriptLanguage::kTypes.find(type);
   auto [bytes, highest] = found != ScriptLanguage::kTypes.end() ? found->second : ScriptLanguage::Type{};
   std::vector<int64_t> range = {0, highest};

   if (item.array("range") != nullptr)
   {
      range = numbers(item, "range");

      if (range[0] < 0 || range[0] > range[1] || range[1] > highest)
      {
         error(message("range ", range[0], "..", range[1], " does not fit ", type, " (0..", highest, ")"), item);
      }
   }

   item.set("width", bytes);
   item.set("lo", range[0]);
   item.set("hi", range[1]);
   variables_.add(name, std::move(item));
}

void ScriptCompiler::number_declarations()
{
   auto number = [](Ids& ids, const std::vector<std::string>& names)
   {
      for (const std::string& name : names)
      {
         ids.emplace(name, static_cast<int>(ids.size()));
      }
   };

   for (const std::string& lifetime : language_.lifetimes)
   {
      number(flag_ids_, flags_lasting(lifetime));
   }

   number(variable_ids_, variables_.names());
   number(native_ids_, natives_.names());
   number(script_ids_, scripts_.names());

   if (std::max(flags_.size(), variables_.size()) > static_cast<size_t>(kVariableMark))
   {
      error("too many flags or variables (32,768 of each at most)");
   }
}

std::vector<std::string> ScriptCompiler::flags_lasting(const std::string& lifetime) const
{
   std::vector<std::string> names;

   for (const auto& [name, node] : flags_)
   {
      if (node.get("lifetime").is(lifetime))
      {
         names.push_back(name);
      }
   }

   return names;
}

} // namespace jasper
