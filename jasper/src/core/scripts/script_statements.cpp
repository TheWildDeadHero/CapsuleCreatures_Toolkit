/// @file
/// The language's own statements: flow, variables, messages, objects and the camera. See script_parser.h.
#include <algorithm>

#include "scripts/script_parser.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr int kChannels = 3;
constexpr int kDefaultScrollSpeed = 2;

} // namespace

json::Array ScriptParser::block()
{
   expect("{");
   json::Array statements;

   while (!accept("}"))
   {
      if (next().kind == ScriptToken::Kind::End)
      {
         refuse("missing '}'");
      }

      statements.add(statement());
   }

   return statements;
}

ScriptNode ScriptParser::statement()
{
   const ScriptToken& start = next();

   if (start.kind == ScriptToken::Kind::Name && ahead(1).text == ":" && !language_.keywords.contains(start.text))
   {
      take();
      take();
      return node("label", start, {{"name", start.text}});
   }

   using Reader = Statement (ScriptParser::*)(const ScriptToken&);
   constexpr Reader kReaders[] = {
      &ScriptParser::flow_statement,   &ScriptParser::variable_statement, &ScriptParser::message_statement,
      &ScriptParser::object_statement, &ScriptParser::place_statement,    &ScriptParser::effect_statement,
      &ScriptParser::game_statement,   &ScriptParser::port_statement};

   for (Reader read : kReaders)
   {
      if (Statement found = (this->*read)(start))
      {
         return *std::move(found);
      }
   }

   refuse("expected a statement, found " + shown(start));
}

ScriptNode ScriptParser::ended(const char* kind, const ScriptToken& start,
                               std::initializer_list<json::Object::Entry> fields)
{
   return ended(node(kind, start, fields));
}

ScriptNode ScriptParser::ended(ScriptNode node)
{
   expect(";");
   return node;
}

// -- flow -------------------------------------------------------------------------------------------------------------

ScriptParser::Statement ScriptParser::flow_statement(const ScriptToken& start)
{
   if (is_at("when"))
   {
      return when(start, &ScriptParser::block);
   }

   if (!is_at_name({"goto", "call", "return", "end", "if", "while", "switch", "delay", "native"}))
   {
      return std::nullopt;
   }

   take();

   if (start.text == "goto")
   {
      return ended("goto", start, {{"label", name("a label")}});
   }

   if (start.text == "call")
   {
      return call(start);
   }

   if (start.text == "if")
   {
      ScriptNode decides = condition();
      json::Array then = block();
      json::Value other;

      if (accept("else"))
      {
         other = is_at("if") ? json::Array{statement()} : block();
      }

      return node("if", start, {{"cond", decides}, {"then", then}, {"other", other}});
   }

   if (start.text == "while")
   {
      ScriptNode decides = condition();
      return node("while", start, {{"cond", decides}, {"body", block()}});
   }

   if (start.text == "switch")
   {
      return switch_statement(start);
   }

   if (start.text == "delay")
   {
      return ended("delay", start, {{"frames", operand()}});
   }

   if (start.text == "native")
   {
      std::string native = name("a native name");
      expect("(");
      json::Array arguments = operands_until(")");
      return ended("native", start, {{"name", native}, {"args", arguments}, {"result", optional_result()}});
   }

   return ended(start.text.c_str(), start);
}

ScriptNode ScriptParser::call(const ScriptToken& start)
{
   const ScriptToken& selector = next();

   if (is_at("var") && ahead(1).text == "(")
   {
      ScriptNode chosen = node("varop", selector, {{"name", variable_name()}});
      expect("of");
      expect("[");
      json::Array targets = names("a script name");
      expect("]");
      return ended("calltable", start, {{"sel", chosen}, {"targets", targets}});
   }

   std::string script = name("a script name");

   // A loose call may call its own script again.
   return ended("call", start, {{"script", script}, {"loose", accept("loose")}});
}

ScriptNode ScriptParser::switch_statement(const ScriptToken& start)
{
   ScriptNode value = operand();
   expect("{");
   json::Array cases;
   json::Value other;

   while (!accept("}"))
   {
      const ScriptToken& part = next();

      if (accept("case"))
      {
         json::Array values = list([this] { return operand(); });
         cases.add(node("case", part, {{"values", values}, {"body", block()}}));
      }
      else if (accept("default"))
      {
         if (!other.is_null())
         {
            refuse("a switch has one default");
         }

         other = block();
      }
      else
      {
         refuse("expected 'case' or 'default'");
      }
   }

   return node("switch", start, {{"value", value}, {"cases", cases}, {"default", other}});
}

// -- variables --------------------------------------------------------------------------------------------------------

ScriptParser::Statement ScriptParser::variable_statement(const ScriptToken& start)
{
   if (is_at("set") || is_at("clear"))
   {
      bool is_on = take().text == "set";

      if (is_at("self"))
      {
         return ended("setself", start, {{"letter", self_switch()}, {"on", is_on}});
      }

      return ended("setflag", start, {{"name", flag_name()}, {"on", is_on}});
   }

   if (!is_at("var") || ahead(1).text != "(")
   {
      return std::nullopt;
   }

   std::string variable = variable_name();

   if (!ScriptLanguage::kAssignments.contains(next().text))
   {
      refuse("expected =, +=, -=, *=, /=, %=, |= or &=");
   }

   std::string operation = take().text;

   if (operation == "=" && accept("random"))
   {
      expect("(");
      ScriptNode bound = operand();
      expect(")");
      return ended("random", start, {{"name", variable}, {"bound", bound}});
   }

   return ended("assign", start, {{"name", variable}, {"op", operation}, {"value", operand()}});
}

// -- messages ---------------------------------------------------------------------------------------------------------

ScriptParser::Statement ScriptParser::message_statement(const ScriptToken& start)
{
   if (!is_at_name({"msg", "msgbox", "wait_button", "close_msg", "yesno", "choice", "input_number", "wait_key",
                    "msg_pos"}))
   {
      return std::nullopt;
   }

   take();

   if (start.text == "msg" || start.text == "msgbox")
   {
      return shown_message(start);
   }

   if (start.text == "yesno" || start.text == "wait_key")
   {
      return ended(start.text.c_str(), start, {{"name", result()}});
   }

   if (start.text == "choice")
   {
      expect("[");
      json::Array options = list([this] { return text(); });
      expect("]");
      json::Value cancel = accept("cancel") ? json::Value(number()) : json::Value();
      return ended("choice", start, {{"options", options}, {"cancel", cancel}, {"name", result()}});
   }

   if (start.text == "input_number")
   {
      int64_t digits = number();
      return ended("input_number", start, {{"digits", digits}, {"name", result()}});
   }

   if (start.text == "msg_pos")
   {
      return ended("msg_pos", start, {{"pos", word(ScriptLanguage::kMessagePositions)}});
   }

   return ended(start.text.c_str(), start);
}

ScriptNode ScriptParser::shown_message(const ScriptToken& start)
{
   bool is_box = start.text == "msgbox";
   json::Value kind;

   if (is_box && contains(ScriptLanguage::kMessageBoxes, next().text) && is_text(1))
   {
      kind = take().text;
   }

   ScriptNode shown_text = text();
   int flags = is_box ? 0 : message_flags();
   json::Value answer = kind.is("yesno") ? result("msgbox yesno", start) : json::Value();
   return ended("msg", start, {{"text", shown_text}, {"box", is_box}, {"kind", kind}, {"flags", flags},
                               {"result", answer}});
}

int ScriptParser::message_flags()
{
   int flags = 0;

   while (next().kind == ScriptToken::Kind::Name)
   {
      auto flag = language_.message_flags.find(next().text);

      if (flag == language_.message_flags.end())
      {
         break;
      }

      take();
      flags |= flag->second;
   }

   return flags;
}

// -- objects ----------------------------------------------------------------------------------------------------------

ScriptParser::Statement ScriptParser::object_statement(const ScriptToken& start)
{
   if (!is_at_name({"move", "face", "hide", "show", "route", "wait_moves"}))
   {
      return std::nullopt;
   }

   take();

   if (start.text == "wait_moves")
   {
      // One object, or the last one that got a route.
      return ended("wait_moves", start, {{"obj", is_at(";") ? json::Value() : json::Value(object_operand())}});
   }

   ScriptNode object = object_operand();

   if (start.text == "move")
   {
      std::string direction = word(ScriptLanguage::kDirections);
      bool has_steps = !is_at(";") && !is_at("checked");
      ScriptNode steps = has_steps ? operand() : node("num", next(), {{"value", 1}});

      // A checked walk follows the field's rules or does not start.
      bool is_checked = accept("checked");
      return ended("move", start, {{"obj", object}, {"dir", direction}, {"steps", steps}, {"checked", is_checked},
                                   {"result", is_checked ? optional_result() : json::Value()}});
   }

   if (start.text == "face")
   {
      Words directions = ScriptLanguage::kDirections;
      directions.insert(directions.end(), ScriptLanguage::kFaces.begin(), ScriptLanguage::kFaces.end());
      return ended("face", start, {{"obj", object}, {"dir", word(directions)}});
   }

   if (start.text == "route")
   {
      return route(start, object);
   }

   return ended("showobj", start, {{"obj", object}, {"on", start.text == "show"}});
}

ScriptNode ScriptParser::route(const ScriptToken& start, const ScriptNode& object)
{
   std::set<std::string> flags = route_flags();
   json::Value movement;
   json::Array steps;

   if (next().kind == ScriptToken::Kind::Name)
   {
      movement = name("a movement name");
      flags.merge(route_flags());
      expect(";");
   }
   else
   {
      steps = route_steps();
      accept(";");
   }

   bool repeats = flags.contains("repeat");
   return node("route", start, {{"obj", object}, {"steps", steps}, {"movement", movement}, {"repeat", repeats},
                                {"skip", flags.contains("skip")}, {"nowait", repeats || flags.contains("nowait")}});
}

std::set<std::string> ScriptParser::route_flags()
{
   std::set<std::string> flags;

   while (std::optional<std::string> flag = optional_word({"repeat", "skip", "nowait"}))
   {
      flags.insert(*flag);
   }

   return flags;
}

// -- places -----------------------------------------------------------------------------------------------------------

ScriptParser::Statement ScriptParser::place_statement(const ScriptToken& start)
{
   if (accept("warp"))
   {
      return warp(start);
   }

   if (accept("place"))
   {
      ScriptNode object = object_operand();
      return ended("place", start, {{"obj", object}, {"x", operand()}, {"y", operand()},
                                    {"facing", word_or_null(ScriptLanguage::kDirections)}});
   }

   if (!accept("scroll"))
   {
      return std::nullopt;
   }

   Words directions = ScriptLanguage::kDirections;
   directions.emplace_back("back");
   std::string direction = word(directions);
   ScriptNode cells = direction == "back" ? node("num", start, {{"value", 0}}) : operand();
   int64_t speed = optional_word({"speed"}) ? number() : kDefaultScrollSpeed;
   return ended("scroll", start, {{"dir", direction}, {"cells", cells}, {"speed", speed}});
}

ScriptNode ScriptParser::warp(const ScriptToken& start)
{
   if (is_at("to") && contains(language_.warp_slots, ahead(1).text))
   {
      take();
      return ended("warp_to", start, {{"kind", word(language_.warp_slots)}, {"transition", transition()}});
   }

   std::string map = name("a map name");

   // The script may go on while the warp starts.
   return ended("warp", start, {{"map", map}, {"x", operand()}, {"y", operand()},
                                {"facing", word_or_null(ScriptLanguage::kDirections)}, {"transition", transition()},
                                {"nowait", accept("nowait")}});
}

std::string ScriptParser::transition()
{
   return optional_word(language_.transitions).value_or(ScriptLanguage::kDefaultTransition);
}

// -- effects ----------------------------------------------------------------------------------------------------------

ScriptParser::Statement ScriptParser::effect_statement(const ScriptToken& start)
{
   if (!is_at_name({"tint", "flash", "shake", "timer", "encounters"}))
   {
      return std::nullopt;
   }

   take();

   if (start.text == "tint")
   {
      bool is_off = optional_word({"off"}).has_value();
      json::Array color = is_off ? json::Array::repeat(0, kChannels) : numbers(kChannels);
      int64_t strength = is_off ? 0 : number();
      int64_t frames = next().kind == ScriptToken::Kind::Number ? number() : 0;
      return ended("tint", start, {{"rgb", color}, {"strength", strength}, {"frames", frames}});
   }

   if (start.text == "flash")
   {
      return ended("flash", start, {{"rgb", numbers(kChannels)}, {"frames", number()}});
   }

   if (start.text == "shake")
   {
      return ended("shake", start, {{"power", number()}, {"frames", number()}});
   }

   if (start.text == "timer")
   {
      bool starts = word({"start", "stop"}) == "start";
      return ended("timer", start, {{"start", starts}, {"seconds", starts ? json::Value(operand()) : json::Value()}});
   }

   if (accept("roll"))
   {
      return ended("encounters", start, {{"on", false}, {"method", operand()}, {"result", result()}});
   }

   return ended("encounters", start, {{"on", word({"on", "off"}) == "on"}, {"method", nullptr}, {"result", nullptr}});
}

json::Array ScriptParser::numbers(int count)
{
   json::Array found;

   for (int i = 0; i < count; i++)
   {
      found.add(number());
   }

   return found;
}

} // namespace jasper
