/// @file
/// Statements that imported event scripts need: locks, doors, weather, props, menus, names and sounds. Their first
/// words are no keywords; before a ":" or "(" they are names. See script_parser.h.
#include <algorithm>
#include <array>
#include <cstdint>
#include <limits>

#include "scripts/script_parser.h"
#include "text.h"

namespace jasper
{

namespace
{

using Kind = ScriptToken::Kind;

constexpr int64_t kHighestByte = std::numeric_limits<uint8_t>::max();

/// The most operands a "set_template" has.
constexpr size_t kTemplateOperands = 2;

/// How many operands the statements about several metatiles have.
constexpr int kSetMetatilesOperands = 3;
constexpr int kFlickerOperands = 7;

/// The menu's words that a number follows, with their fields.
constexpr std::array<std::pair<const char*, const char*>, 5> kMenuNumbers = {{
   {"default", "cursor"}, {"columns", "columns"}, {"rows", "rows"}, {"delay", "delay"}, {"cancel", "cancel"},
}};

} // namespace

ScriptParser::Statement ScriptParser::port_statement(const ScriptToken& start)
{
   bool is_name = ahead(1).text == ":" || ahead(1).text == "(";

   if (start.kind != Kind::Name || !contains(ScriptLanguage::kFieldStatements, start.text) || is_name)
   {
      return std::nullopt;
   }

   take();

   if (Statement found = object_field_statement(start))
   {
      return found;
   }

   if (Statement found = metatile_statement(start))
   {
      return found;
   }

   const ScriptMachine& machine = language_.machine;

   if (start.text == "door")
   {
      std::string kind = word(machine.words("DoorOp"));
      bool has_cell = kind != "wait";
      return ended("door", start, {{"kind", kind}, {"x", has_cell ? json::Value(operand()) : json::Value()},
                                   {"y", has_cell ? json::Value(operand()) : json::Value()}});
   }

   if (start.text == "weather")
   {
      std::string kind = word(machine.words("WeatherOp"));
      return ended("weather", start, {{"kind", kind}, {"value", kind == "set" ? json::Value(operand())
                                                                              : json::Value()}});
   }

   if (start.text == "respawn")
   {
      return ended("respawn", start, {{"value", operand()}});
   }

   if (start.text == "override")
   {
      std::string kind = word({"clear", "apply"});
      return ended("override", start, {{"kind", kind}, {"set", name("an override set's name")}});
   }

   if (start.text == "set_warp")
   {
      std::string kind = word(language_.warp_slots);
      std::string map = name("a map name");
      return ended("set_warp", start, {{"kind", kind}, {"map", map}, {"x", operand()}, {"y", operand()}});
   }

   if (start.text == "wait_sound")
   {
      return ended("wait_sound", start, {{"kind", word(machine.words("SoundWait"))}});
   }

   if (start.text == "mart")
   {
      std::string mart = name("a mart name");
      return ended("mart_open", start, {{"name", mart}, {"kind", next().kind == Kind::Number ? number() : 0}});
   }

   using Reader = ScriptNode (ScriptParser::*)(const ScriptToken&);
   constexpr std::array<std::pair<const char*, Reader>, 7> kReaders = {{
      {"fade", &ScriptParser::fade}, {"prop", &ScriptParser::prop}, {"counter", &ScriptParser::counter},
      {"stat", &ScriptParser::stat}, {"name", &ScriptParser::name_slot}, {"menu", &ScriptParser::menu},
      {"sound", &ScriptParser::sound},
   }};

   for (const auto& [first, read] : kReaders)
   {
      if (start.text == first)
      {
         return (this->*read)(start);
      }
   }

   // "wait_msg" and "wait_state" have nothing more to say.
   return ended(start.text.c_str(), start);
}

ScriptParser::Statement ScriptParser::object_field_statement(const ScriptToken& start)
{
   if (start.text == "lock" || start.text == "release")
   {
      return ended(start.text.c_str(), start, {{"all", accept("all")}});
   }

   if (start.text == "remove")
   {
      return ended("remove", start, {{"obj", object_operand()}});
   }

   if (start.text == "visible")
   {
      ScriptNode object = object_operand();
      return ended("visible", start, {{"obj", object}, {"on", word({"on", "off"}) == "on"}});
   }

   if (start.text == "set_template")
   {
      ScriptNode object = object_operand();
      std::string kind = word(language_.machine.words("TemplateOp"));
      size_t count = kind == "pos" ? kTemplateOperands : kind == "movement" ? 1 : 0;
      json::Value a = count > 0 ? json::Value(operand()) : json::Value();
      json::Value b = count == kTemplateOperands ? json::Value(operand()) : json::Value();
      return ended("set_template", start, {{"obj", object}, {"kind", kind}, {"a", a}, {"b", b}});
   }

   if (start.text == "order")
   {
      ScriptNode object = object_operand();
      json::Value order = accept("reset") ? json::Value()
                                          : json::Value(number_up_to(kHighestByte, "order: the order must be",
                                                                     " or reset"));
      return ended("order", start, {{"obj", object}, {"order", order}});
   }

   return std::nullopt;
}

ScriptParser::Statement ScriptParser::metatile_statement(const ScriptToken& start)
{
   if (start.text == "set_metatile")
   {
      return ended("set_metatile", start, {{"x", operand()}, {"y", operand()}, {"id", operand()},
                                           {"solid", operand()}});
   }

   bool sets = start.text == "set_metatiles";

   if (!sets && start.text != "flicker_metatile")
   {
      return std::nullopt;
   }

   json::Array values;

   for (int i = 0; i < (sets ? kSetMetatilesOperands : kFlickerOperands); i++)
   {
      values.add(operand());
   }

   return ended(start.text.c_str(), start, {{"args", values}});
}

int64_t ScriptParser::number_up_to(int64_t most, const std::string& what, std::string_view other)
{
   const ScriptToken& token = next();
   int64_t value = number();

   if (value < 0 || value > most)
   {
      refuse(message(what, " 0-", most, other, ", not ", token.text));
   }

   return value;
}

json::Array ScriptParser::cell_up_to(int64_t most, const std::string& what)
{
   const ScriptToken& first = next();
   int64_t x = number();
   const ScriptToken& second = next();
   int64_t y = number();

   if (std::min(x, y) < 0 || std::max(x, y) > most)
   {
      refuse(message(what, " cells 0-", most, ", not ", first.text, " ", second.text));
   }

   return {x, y};
}

std::string ScriptParser::asset(const std::string& what, const std::string& kind)
{
   const ScriptToken& token = take();

   if (token.kind != Kind::Reference || !token.text.starts_with(kind + ":"))
   {
      refuse(message(what, " ", kind, ":NAME, found ", shown(token)));
   }

   return token.text;
}

ScriptNode ScriptParser::fade(const ScriptToken& start)
{
   std::string kind = word(language_.machine.words("FadeOp"));
   int64_t speed = 0;
   bool swaps = false;

   while (std::optional<std::string> part = optional_word({"speed", "swap"}))
   {
      if (*part == "speed")
      {
         speed = number();
      }
      else
      {
         swaps = true;
      }
   }

   return ended("fade", start, {{"kind", kind}, {"speed", speed}, {"swap", swaps}});
}

ScriptNode ScriptParser::sound(const ScriptToken& start)
{
   Words kinds;

   for (const auto& [word, operands] : language_.sounds)
   {
      kinds.push_back(word);
   }

   std::string kind = word(kinds);
   auto most = static_cast<size_t>(language_.sounds[static_cast<size_t>(index_of(kinds, kind))].second);
   json::Array values;

   while (values.size() < most && !is_at(";"))
   {
      values.add(operand());
   }

   return ended("sound", start, {{"kind", kind}, {"args", values}});
}

ScriptNode ScriptParser::prop(const ScriptToken& start)
{
   std::string kind = word(language_.machine.words("PropOp"));
   int64_t prop = number_up_to(kHighestByte, "prop: its number must be");

   if (kind == "place")
   {
      std::string sprite = asset("prop place: expected a", "sprite");
      return ended("prop", start, {{"kind", kind}, {"id", prop}, {"sprite", sprite}, {"x", operand()}, {"y", operand()},
                                   {"elevation", number_up_to(kHighestByte, "prop place: its level must be")},
                                   {"facing", word(ScriptLanguage::kDirections)}});
   }

   return ended("prop", start, {{"kind", kind}, {"id", prop},
                                {"facing", kind == "face" ? json::Value(word(ScriptLanguage::kDirections))
                                                          : json::Value()}});
}

ScriptNode ScriptParser::counter(const ScriptToken& start)
{
   std::string kind = word(language_.machine.words("CounterOp"));
   std::string box = name("a counter box's name");
   json::Value place;

   if (kind == "show")
   {
      expect("at");
      place = cell_up_to(kHighestByte, "counter show:");
   }

   return ended("counter", start, {{"kind", kind}, {"box", box}, {"at", place}});
}

ScriptNode ScriptParser::stat(const ScriptToken& start)
{
   if (language_.machine.has("StatGet") && accept("get"))
   {
      const ScriptToken& read = take();

      if (read.kind != Kind::Name)
      {
         refuse("stat get: expected a game statistic's name, found " + shown(read));
      }

      return ended("stat_get", start, {{"stat", read.text}, {"result", result()}});
   }

   expect("add");

   // A statistic may have the name of a word of the language.
   const ScriptToken& stat = take();

   if (stat.kind != Kind::Name)
   {
      refuse("stat add: expected a game statistic's name, found " + shown(stat));
   }

   json::Value amount = is_at(";") ? json::Value() : json::Value(operand());
   return ended("stat", start, {{"stat", stat.text}, {"amount", amount}});
}

ScriptNode ScriptParser::name_slot(const ScriptToken& start)
{
   const ScriptToken& slot = take();

   if (slot.kind != Kind::Reference && slot.kind != Kind::Name)
   {
      refuse("name: expected a name placeholder, found " + shown(slot));
   }

   expect("=");
   const ScriptToken& source = next();

   if (is_text())
   {
      return ended("name_set", start, {{"slot", slot.text}, {"source", "text"}, {"text", text()}});
   }

   if (source.kind == Kind::Reference && source.text.starts_with("list:"))
   {
      take();
      return ended("name_set", start, {{"slot", slot.text}, {"source", "list"}, {"list", source.text},
                                       {"index", operand()}});
   }

   if (accept("number"))
   {
      return ended("name_set", start, {{"slot", slot.text}, {"source", "number"}, {"value", operand()}});
   }

   // A kind may be a word of the language, too.
   const ScriptToken& kind = take();

   if (kind.kind != Kind::Name)
   {
      refuse("name: expected a name kind, number, text:KEY or list:NAME, found " + shown(kind));
   }

   ScriptNode id = operand();
   return ended("name_set", start, {{"slot", slot.text}, {"source", "kind"}, {"kind", kind.text}, {"id", id},
                                    {"count", accept("count") ? json::Value(operand()) : json::Value()}});
}

// -- menus ------------------------------------------------------------------------------------------------------------

ScriptNode ScriptParser::menu(const ScriptToken& start)
{
   int style_delay = language_.machine.constant("kMenuStyleDelay");
   std::string list = asset("menu: expected a", "list");
   ScriptNode menu = node("menu", start, {{"cursor", 0}, {"columns", 1}, {"rows", 0}, {"delay", style_delay},
                                          {"cancel", nullptr}, {"at", nullptr}, {"flags", 0}, {"back", true},
                                          {"style", nullptr}, {"show", nullptr}});

   while (!is_at("->"))
   {
      menu_field(menu, style_delay - 1);
   }

   menu.set("list", list);
   menu.set("name", result());
   expect(";");

   if (menu.integer("columns", 0) == 0)
   {
      refuse("menu: columns must be 1 or more");
   }

   bool ends_there = (menu.integer("flags", 0) & language_.machine.constant("kMenuAnchorEnd")) != 0;

   if (ends_there && menu.array("at") == nullptr)
   {
      refuse("menu: anchor end needs at x y (the bottom-right cell)");
   }

   return menu;
}

void ScriptParser::menu_field(ScriptNode& menu, int64_t longest_delay)
{
   const ScriptToken& start = next();
   auto numbered = std::ranges::find_if(kMenuNumbers, [&](const auto& one) { return start.text == one.first; });

   auto add_flag = [&](const char* constant)
   {
      menu.set("flags", menu.integer("flags", 0) | language_.machine.constant(constant));
   };

   if (accept("at"))
   {
      menu.set("at", cell_up_to(kHighestByte - 1, "menu: at needs"));
   }
   else if (start.kind == Kind::Name && numbered != kMenuNumbers.end())
   {
      take();
      menu.set(numbered->second, number_up_to(start.text == "delay" ? longest_delay : kHighestByte,
                                              message("menu: ", start.text, " must be")));
   }
   else if (accept("fadewait"))
   {
      add_flag("kMenuFadeWait");
   }
   else if (accept("wide"))
   {
      add_flag("kMenuWidthAll");
   }
   else if (accept("noback"))
   {
      menu.set("back", false);
   }
   else if (accept("show"))
   {
      menu.set("show", operand());
   }
   else if (accept("anchor"))
   {
      expect("end");
      add_flag("kMenuAnchorEnd");
   }
   else if (accept("style"))
   {
      menu.set("style", asset("menu: style needs a", "text_box"));
   }
   else
   {
      refuse("menu: unknown field " + shown(next()));
   }
}

} // namespace jasper
