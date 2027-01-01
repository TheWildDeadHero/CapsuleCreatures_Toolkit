/// @file
/// See script_compiler.h. This part writes the statements of imported event scripts: locks, doors, weather, props,
/// menus, names and sounds.
#include <algorithm>
#include <cstdint>

#include "json/json_text.h"
#include "scripts/script_compiler.h"
#include "text.h"

namespace jasper
{

using namespace script_nodes;

namespace
{

constexpr int kMaxFadeSpeed = 255;
constexpr int kMaxMartKind = 255;

const std::map<std::string, std::string> kObjectCommands = {{"remove", "ObjectRemove"},
                                                            {"visible", "ObjectVisible"},
                                                            {"set_template", "ObjectTemplate"}};
const std::vector<std::string> kOverrides = {"clear", "apply"};

/// The place of the thing with a name, or -1.
template <typename Things>
int place_of_name(const Things& things, const std::string& name)
{
   return index_of(names_of(things), name);
}

} // namespace

const ScriptCompiler::Writers& ScriptCompiler::field_writers()
{
   static const Writers kWriters = {
      {"lock", &ScriptCompiler::write_lock},
      {"release", &ScriptCompiler::write_lock},
      {"wait_msg", &ScriptCompiler::write_wait},
      {"wait_state", &ScriptCompiler::write_wait},
      {"remove", &ScriptCompiler::write_object_change},
      {"visible", &ScriptCompiler::write_object_change},
      {"set_template", &ScriptCompiler::write_object_change},
      {"order", &ScriptCompiler::write_order},
      {"door", &ScriptCompiler::write_door},
      {"weather", &ScriptCompiler::write_weather},
      {"fade", &ScriptCompiler::write_fade},
      {"set_metatile", &ScriptCompiler::write_metatile},
      {"set_metatiles", &ScriptCompiler::write_metatiles},
      {"flicker_metatile", &ScriptCompiler::write_metatiles},
      {"respawn", &ScriptCompiler::write_respawn},
      {"override", &ScriptCompiler::write_override},
      {"set_warp", &ScriptCompiler::write_set_warp},
      {"sound", &ScriptCompiler::write_sound},
      {"wait_sound", &ScriptCompiler::write_wait_sound},
      {"mart_open", &ScriptCompiler::write_mart},
      {"menu", &ScriptCompiler::write_menu},
      {"prop", &ScriptCompiler::write_prop},
      {"counter", &ScriptCompiler::write_counter},
      {"stat", &ScriptCompiler::write_stat},
      {"stat_get", &ScriptCompiler::write_stat_get},
      {"name_set", &ScriptCompiler::write_name},
   };
   return kWriters;
}

void ScriptCompiler::write_lock(Body& body, const ScriptNode& node)
{
   body.code.operation(kind_of(node) == "lock" ? "Lock" : "Release");
   body.code.byte(constant(is_set(node, "all") ? "kLockAll" : "kLockSelf"));
}

void ScriptCompiler::write_wait(Body& body, const ScriptNode& node)
{
   body.code.operation(kind_of(node) == "wait_msg" ? "WaitMessage" : "WaitState");
   body.waits = true;
}

void ScriptCompiler::write_object_change(Body& body, const ScriptNode& node)
{
   std::string kind = kind_of(node);
   const ScriptNode& object = operand(node, "obj");
   std::string word = object.text_or("obj", "");
   bool allows_player = kind == "visible";
   check_object(object, node);

   if (word == "camera" || (word == "player" && !allows_player))
   {
      error(message(kind, " takes a map object", allows_player ? " or the player" : ""), node);
   }

   body.code.operation(kObjectCommands.at(kind));
   write_operand(body, object);

   if (kind == "visible")
   {
      body.code.byte(is_set(node, "on"));
   }
   else if (kind == "set_template")
   {
      body.code.byte(index(node, "kind", "TemplateOp"));
      write_operands(body, node, {"a", "b"});
   }
}

void ScriptCompiler::write_order(Body& body, const ScriptNode& node)
{
   const int64_t* order = node.get("order").integer();
   body.code.operation("ObjectOrder");
   write_operands(body, node, {"obj"});
   body.code.byte(order != nullptr);
   body.code.byte(order != nullptr ? *order : 0);
}

void ScriptCompiler::write_door(Body& body, const ScriptNode& node)
{
   body.code.operation("Door");
   body.code.byte(index(node, "kind", "DoorOp"));

   if (node.get("kind").is("wait"))
   {
      body.waits = true;
   }
   else
   {
      write_operands(body, node, {"x", "y"});
   }
}

void ScriptCompiler::write_weather(Body& body, const ScriptNode& node)
{
   body.code.operation("Weather");
   body.code.byte(index(node, "kind", "WeatherOp"));
   write_operands(body, node, {"value"});
}

void ScriptCompiler::write_fade(Body& body, const ScriptNode& node)
{
   int64_t speed = node.integer("speed", 0);

   if (speed < 0 || speed > kMaxFadeSpeed)
   {
      error(message("fade speed is 0-", kMaxFadeSpeed, " (frames per step; 0: the default)"), node);
   }

   body.code.operation("Fade");
   body.code.byte(index(node, "kind", "FadeOp"));
   body.code.byte(speed);
   body.code.byte(is_set(node, "swap") ? constant("kFadeSwap") : 0);
   body.waits = true;
}

void ScriptCompiler::write_metatile(Body& body, const ScriptNode& node)
{
   body.code.operation("SetMetatile");
   write_operands(body, node, {"x", "y", "id", "solid"});
}

void ScriptCompiler::write_metatiles(Body& body, const ScriptNode& node)
{
   body.code.operation(kind_of(node) == "set_metatiles" ? "SetMetatiles" : "FlickerMetatile");
   write_operand_list(body, node, "args");
}

void ScriptCompiler::write_respawn(Body& body, const ScriptNode& node)
{
   body.code.operation("Respawn");
   write_operands(body, node, {"value"});
}

void ScriptCompiler::write_override(Body& body, const ScriptNode& node)
{
   std::string name = node.text_or("set", "");
   std::vector<std::string> sets = inputs_.world ? inputs_.world->override_sets : std::vector<std::string>();
   int found = index_of(sets, name);

   if (found < 0)
   {
      error(message("override: ", json::repr(name), " is not an override set of the manifest's world (", listed(sets),
                    ")"), node);
      return;
   }

   body.code.operation("Override");
   body.code.byte(std::max(index_of(kOverrides, node.text_or("kind", "")), 0));
   body.code.word(found);
}

void ScriptCompiler::write_set_warp(Body& body, const ScriptNode& node)
{
   body.code.operation("SetWarp");
   body.code.byte(index(node, "kind", "WarpSlot"));
   write_map(body, node);
}

void ScriptCompiler::write_sound(Body& body, const ScriptNode& node)
{
   std::string kind = node.text_or("kind", "");
   auto sound = std::find_if(language_.sounds.begin(), language_.sounds.end(),
                             [&](const auto& known) { return known.first == kind; });
   bool is_known = sound != language_.sounds.end();
   int count = is_known ? sound->second : 0;
   int given = static_cast<int>(node.objects("args").size());

   if (given > count)
   {
      error(message("sound ", kind, " takes ", count, " operand(s)"), node);
   }

   body.code.operation("Sound");
   body.code.byte(is_known ? sound - language_.sounds.begin() : 0);
   body.code.byte(std::max(count, given));
   write_operand_list(body, node, "args");

   // What is left out is 0.
   for (int i = given; i < count; i++)
   {
      write_operand(body, number(0, node));
   }
}

void ScriptCompiler::write_wait_sound(Body& body, const ScriptNode& node)
{
   body.code.operation("WaitSound");
   body.code.byte(index(node, "kind", "SoundWait"));
   body.waits = true;
}

void ScriptCompiler::write_mart(Body& body, const ScriptNode& node)
{
   std::string name = node.text_or("name", "");
   int64_t kind = node.integer("kind", 0);
   const ScriptNode* mart = marts_.find(name);
   std::vector<int64_t> items;

   if (mart == nullptr)
   {
      error("unknown mart " + json::repr(name), node);
   }

   for (const ScriptNode* item : mart != nullptr ? mart->objects("items") : Statements())
   {
      std::optional<int64_t> value = value_of(*item);

      if (!value || *value < 0 || *value > kMaxWord)
      {
         error(message("a mart's items are constants 0-", kMaxWord), *item);
         value = 0;
      }

      items.push_back(*value);
   }

   if (kind < 0 || kind > kMaxMartKind)
   {
      error(message("a mart kind is 0-", kMaxMartKind), node);
   }

   body.code.operation("Mart");
   body.code.byte(kind);
   body.code.word(static_cast<int64_t>(items.size()));

   for (int64_t item : items)
   {
      body.code.word(item);
   }

   body.waits = true;
}

void ScriptCompiler::write_menu(Body& body, const ScriptNode& node)
{
   uint32_t list = 0;
   uint32_t style = 0;

   if (const std::string* reference = node.text("list"))
   {
      list = key_of_kind(*reference, "menu list", "list", node, "menu");
   }

   if (const std::string* reference = node.text("style"))
   {
      style = key_of_kind(*reference, "menu text_box", "text_box", node, "menu");
   }

   const int64_t* cancel = node.get("cancel").integer();
   std::vector<int64_t> place = {0, 0};
   int64_t flags = node.integer("flags", 0);

   if (cancel != nullptr && is_set(node, "back"))
   {
      flags |= constant("kMenuBack");
   }

   if (node.array("at") != nullptr)
   {
      place = numbers(node, "at");
      flags |= constant("kMenuAt");
   }

   if (node.child("show") != nullptr)
   {
      flags |= constant("kMenuShow");
   }

   body.code.operation("Menu");
   write_variable(body, node, "name");
   body.code.byte(flags);

   for (int64_t coordinate : place)
   {
      body.code.byte(coordinate);
   }

   for (const char* key : {"cursor", "columns", "rows", "delay"})
   {
      body.code.byte(node.integer(key, 0));
   }

   body.code.byte(cancel != nullptr ? *cancel : constant("kNoCancel"));
   body.code.long_word(list);
   body.code.long_word(style);
   write_operands(body, node, {"show"});
   body.waits = true;
}

void ScriptCompiler::write_prop(Body& body, const ScriptNode& node)
{
   std::string kind = node.text_or("kind", "");
   const std::string* sprite = node.text("sprite");
   body.code.operation("Prop");
   body.code.byte(index(node, "kind", "PropOp"));
   body.code.byte(node.integer("id", 0));

   if (sprite != nullptr && kind == "place")
   {
      body.code.long_word(key_of_kind(*sprite, "prop sprite", "sprite", node, "prop place"));
      write_operands(body, node, {"x", "y"});
      body.code.byte(node.integer("elevation", 0));
   }

   if (kind == "place" || kind == "face")
   {
      body.code.byte(direction_index(node));
   }
}

void ScriptCompiler::write_counter(Body& body, const ScriptNode& node)
{
   std::string name = node.text_or("box", "");
   int found = place_of_name(settings_->counters, name);

   if (found < 0)
   {
      error(message("counter: ", json::repr(name), " is no counter of the manifest's counters"), node);
      return;
   }

   const ScriptSettings::Counter& counter = settings_->counters[static_cast<size_t>(found)];
   body.code.operation("Counter");
   body.code.byte(index(node, "kind", "CounterOp"));
   body.code.byte(found);
   body.code.word(variable_id(counter.variable, node));

   if (!node.get("kind").is("show"))
   {
      return;
   }

   for (int64_t coordinate : numbers(node, "at"))
   {
      body.code.byte(coordinate);
   }

   ScriptNode label = number(0, node);
   label.set("k", "inline");
   label.set("file", node.get("file"));
   label.set("text", counter.label);
   write_text(body, label);
}

int ScriptCompiler::place_of_stat(const ScriptNode& node)
{
   std::string name = node.text_or("stat", "");
   int found = place_of_name(settings_->stats, name);

   if (found < 0)
   {
      error(message("stat: ", json::repr(name), " is no statistic of the manifest's stats"), node);
   }

   return found;
}

void ScriptCompiler::write_stat_get(Body& body, const ScriptNode& node)
{
   int found = place_of_stat(node);

   if (found < 0)
   {
      return;
   }

   // A statistic with a variable is a copy of it; the engine counts the others.
   if (const std::optional<std::string>& variable = settings_->stats[static_cast<size_t>(found)].variable)
   {
      ScriptNode source = number(0, node);
      source.set("k", "varop");
      source.set("name", *variable);
      body.code.operation("SetVar");
      write_variable(body, node);
      write_operand(body, source);
      return;
   }

   body.code.operation("StatGet");
   body.code.byte(found);
   write_variable(body, node);
}

void ScriptCompiler::write_stat(Body& body, const ScriptNode& node)
{
   int found = place_of_stat(node);

   if (found < 0)
   {
      return;
   }

   if (const std::optional<std::string>& variable = settings_->stats[static_cast<size_t>(found)].variable)
   {
      body.code.operation("AddVar");
      body.code.word(variable_id(*variable, node));
   }
   else
   {
      body.code.operation("Stat");
      body.code.byte(found);
   }

   const ScriptNode* amount = node.child("amount");
   write_operand(body, amount != nullptr ? *amount : number(1, node));
}

void ScriptCompiler::write_name(Body& body, const ScriptNode& node)
{
   std::string slot = node.text_or("slot", "");
   std::string source = node.text_or("source", "");
   const std::vector<ScriptPlaceholders::Binding>& bindings = placeholders_->bindings();
   auto binding = std::find_if(bindings.begin(), bindings.end(), [&](const ScriptPlaceholders::Binding& known)
   {
      return known.name == slot && known.kind == ScriptPlaceholders::Kind::Name;
   });

   if (binding == bindings.end())
   {
      error(message("name: ", slot, " is no name placeholder of the manifest"), node);
      return;
   }

   body.code.operation("Name");
   body.code.byte(binding - bindings.begin());
   body.code.byte(index(node, "source", "NameSource"));

   if (source == "text")
   {
      write_text(body, operand(node, "text"));
   }
   else if (source == "list")
   {
      body.code.long_word(key_of_kind(node.text_or("list", ""), "name list", "list", node, "name"));
      write_operands(body, node, {"index"});
   }
   else if (source == "number")
   {
      write_operands(body, node, {"value"});
   }
   else
   {
      std::vector<std::string> own = language_.machine.words("NameKind");
      std::vector<std::string> kinds = own;
      kinds.insert(kinds.end(), settings_->name_kinds.begin(), settings_->name_kinds.end());
      std::string kind = node.text_or("kind", "");
      int number = index_of(kinds, kind);

      if (number < 0)
      {
         error(message("name: unknown name kind ", json::repr(kind), " (the engine's ", join(own, ", "),
                       ", or the manifest's name_kinds)"), node);
         return;
      }

      body.code.byte(number);
      write_operands(body, node, {"id"});
      body.code.byte(node.child("count") != nullptr);
      write_operands(body, node, {"count"});
   }
}

} // namespace jasper
