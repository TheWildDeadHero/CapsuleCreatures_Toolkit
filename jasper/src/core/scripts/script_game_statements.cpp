/// @file
/// Statements about what a game is made of: the bag, the boxes, the party, encounters, battles, the dex. Most of their
/// first words are no keywords, so they only count where what follows fits. See script_parser.h.
#include <algorithm>
#include <map>

#include "json/json_text.h"
#include "scripts/script_parser.h"
#include "text.h"

namespace jasper
{

namespace
{

using Kind = ScriptToken::Kind;
using Words = std::vector<std::string>;
using Numbers = std::map<std::string, int>;   ///< Words, each with how many operands follow it.

/// What an item statement takes and gives.
struct ItemRule
{
   bool is_counted;
   bool needs_result;
};

const std::map<std::string, ItemRule> kItemStatements = {
   {"give_item", {true, false}}, {"take_item", {true, false}},   {"count_item", {false, true}},
   {"item_room", {true, true}},  {"item_pocket", {false, true}}, {"item_pc", {true, true}}};
const Words kBoxMoves = {"deposit_box", "withdraw_box"};
const Words kBoxQueries = {"count_boxed", "open_boxes"};
const Words kFieldQueries = {"open_bag", "time_of_day"};

/// The first word of a search of the boxes.
constexpr const char* kFind = "find";

/// How many operands follow a role in "role_get" and "role_set", at most.
constexpr size_t kRoleGetTail = 1;
constexpr size_t kRoleSetTail = 2;

constexpr int kCameraShakeOperands = 4;
constexpr int kPictureOperands = 3;

/// Where the end of a statement with one named operand stands.
constexpr size_t kOperandEndAhead = 2;

/// Tokens of "var(name)".
constexpr size_t kVariableTokens = 4;

const Words kNurseryOperand = {"deposit", "withdraw", "levels", "fee", "name"};
const Words kNurseryWaiting = {"pick", "name"};
const Words kContactMethods = {"status", "odds", "fee", "call", "ringing", "answer", "ignore"};
const Numbers kContactOperands = {{"add", 1},    {"meet", 2},   {"drop", 1}, {"species", 1},
                                                     {"calls", 1},  {"role", 1},   {"status", 1}, {"odds", 1},
                                                     {"fee", 1},    {"call", 1}};
const Words kCombineChoosing = {"run", "fee", "option"};
const Words kPartyAnswers = {"count", "find", "give", "give egg", "lead", "count alive", "has type", "find species"};
const Numbers kDexOperands = {{"param", 2}, {"area", 2}, {"number", 2}, {"tier", 3}, {"shown", 2}};

const Words kOneStatement = {";"};

/// Whether a word is the first of one of some kinds, such as "count" of "count alive".
bool begins_one(const Words& kinds, const std::string& word)
{
   return std::ranges::any_of(kinds, [&](const std::string& kind) { return split_once(kind, ' ').first == word; });
}

Words words_of(const ScriptLanguage::Numbered& numbered)
{
   Words words;

   for (const auto& [word, number] : numbered)
   {
      words.push_back(word);
   }

   return words;
}

} // namespace

ScriptParser::Statement ScriptParser::game_statement(const ScriptToken& start)
{
   using Reader = Statement (ScriptParser::*)(const ScriptToken&);
   constexpr Reader kReaders[] = {&ScriptParser::item_statement,     &ScriptParser::scene_statement,
                                  &ScriptParser::world_statement,    &ScriptParser::creature_statement,
                                  &ScriptParser::named_statement,    &ScriptParser::role_statement};

   for (Reader read : kReaders)
   {
      if (Statement found = (this->*read)(start))
      {
         return found;
      }
   }

   return std::nullopt;
}

bool ScriptParser::is_at_kind(std::string_view word, const std::string& kind) const
{
   return is_at(word) && contains(language_.machine.words(kind), ahead(1).text);
}

bool ScriptParser::starts_kind(const std::string& kind, std::string_view word) const
{
   return std::ranges::any_of(language_.machine.words(kind), [&](const std::string& words)
   {
      return split(words, ' ').front() == word;
   });
}

bool ScriptParser::is_at_value(std::string_view word, const Words& ends) const
{
   const ScriptToken& value = ahead(1);
   return is_at(word) && (value.kind == Kind::Number || value.text == "var" ||
                          (value.kind == Kind::Name && contains(ends, ahead(kOperandEndAhead).text)));
}

// -- the bag and the boxes --------------------------------------------------------------------------------------------

ScriptParser::Statement ScriptParser::item_statement(const ScriptToken& start)
{
   if (start.kind != Kind::Name)
   {
      return std::nullopt;
   }

   const std::string& kind = start.text;
   bool is_called = ahead(1).text == "(";
   bool is_query = ahead(1).text == "->";
   auto rule = kItemStatements.find(kind);

   if (is_called && rule != kItemStatements.end())
   {
      take();
      expect("(");
      ScriptNode what = item();
      ScriptNode count = rule->second.is_counted && accept(",") ? operand() : node("num", start, {{"value", 1}});
      expect(")");
      json::Value answer = rule->second.needs_result ? result(kind, start) : optional_result();
      return ended("item_op", start, {{"kind", kind}, {"item", what}, {"count", count}, {"result", answer}});
   }

   if (is_called && contains(kBoxMoves, kind))
   {
      take();
      expect("(");
      ScriptNode place = operand();
      expect(")");
      return ended("box_op", start, {{"kind", kind}, {"at", place}, {"result", optional_result()}});
   }

   if (is_called && kind == "transform")
   {
      take();
      expect("(");
      ScriptNode member = operand();
      expect(")");
      return ended("transform", start, {{"member", member}, {"name", result("transform", start)}});
   }

   if (is_query && contains(kBoxQueries, kind))
   {
      take();
      return ended("box_query", start, {{"kind", kind}, {"name", result()}});
   }

   if (is_query && contains(kFieldQueries, kind))
   {
      take();
      return ended(kind.c_str(), start, {{"name", result()}});
   }

   if (kind != "shop" || ahead(1).kind != Kind::Text)
   {
      return std::nullopt;
   }

   take();
   std::string shop = take().text;

   if (!accept("money"))
   {
      refuse("shop \"Name\" money var(v); names the variable it is paid from", start);
   }

   return ended("shop", start, {{"shop", shop}, {"name", variable_name()}});
}

ScriptNode ScriptParser::item()
{
   const ScriptToken& start = next();
   return start.kind == Kind::Text ? node("item_name", start, {{"name", take().text}}) : operand();
}

// -- the scene --------------------------------------------------------------------------------------------------------

ScriptParser::Statement ScriptParser::scene_statement(const ScriptToken& start)
{
   if (is_at_kind("field_effect", "FieldEffectOp"))
   {
      take();
      std::string kind = take().text;
      std::string effect = name("a field effect name");
      bool starts = kind == "start";
      json::Value amount = starts ? json::Value(operand()) : json::Value();
      json::Value answer = starts ? optional_result() : result("field_effect " + kind, start);
      return ended("field_effect", start, {{"kind", kind}, {"name", effect}, {"amount", amount}, {"result", answer}});
   }

   if (is_at_value("darkness", kOneStatement))
   {
      take();
      return ended("darkness", start, {{"level", operand()}, {"fade", accept("fade")}});
   }

   if (is_at_kind("map", "MapViewOp"))
   {
      take();
      std::string kind = take().text;
      return ended("map_view", start, {{"kind", kind},
                                       {"n", kind == "layout" ? json::Value(operand()) : json::Value()}});
   }

   if (is_at_kind("animation", "AnimationOp"))
   {
      take();
      std::string kind = take().text;
      return ended("animation", start, {{"kind", kind}, {"first", operand()},
                                        {"value", kind == "arg" ? json::Value(operand()) : json::Value()}});
   }

   if (!is_at_kind("camera", "CameraOp"))
   {
      return std::nullopt;
   }

   take();
   std::string kind = take().text;
   json::Array shake;

   for (int i = 0; kind == "shake" && i < kCameraShakeOperands; i++)
   {
      shake.add(operand());
   }

   if (!shake.empty() && accept("silent"))
   {
      kind = "shake silent";
   }

   return ended("camera", start, {{"kind", kind}, {"shake", shake}});
}

// -- the world --------------------------------------------------------------------------------------------------------

ScriptParser::Statement ScriptParser::world_statement(const ScriptToken& start)
{
   if (is_at_kind("clock", "ClockOp"))
   {
      take();
      std::string kind = take().text;
      json::Value hours = kind == "wait" ? json::Value(operand()) : json::Value();
      bool has_result = kind != "reset" && (kind != "events" || is_at("->"));
      return ended("clock", start, {{"kind", kind}, {"hours", hours},
                                    {"result", has_result ? result() : json::Value()}});
   }

   if (is_at("dex") && begins_one(language_.dex_kinds, ahead(1).text))
   {
      return dex(start);
   }

   if (is_at("save") && ahead(1).text == "->")
   {
      take();
      return ended("save", start, {{"result", result()}});
   }

   if (is_at("boxes") && starts_kind("BoxesOp", ahead(1).text))
   {
      take();
      std::string kind = take().text;
      json::Value move;

      if (kind == kFind)
      {
         expect("move");
         kind += " move";
         move = operand();
      }

      return ended("boxes", start, {{"kind", kind}, {"move", move}, {"result", result()}});
   }

   if (Statement found = plot(start))
   {
      return found;
   }

   if (is_at_kind("picture", "PictureOp"))
   {
      take();
      std::string kind = take().text;
      json::Array values;

      for (int i = 0; kind == "show" && i < kPictureOperands; i++)
      {
         values.add(operand());
      }

      return ended("picture", start, {{"kind", kind}, {"show", values}});
   }

   if (is_at_value("screen", kOneStatement))
   {
      take();
      return ended("screen", start, {{"screen", operand()}});
   }

   return travel(start);
}

ScriptParser::Statement ScriptParser::plot(const ScriptToken& start)
{
   if (!is_at("plot"))
   {
      return std::nullopt;
   }

   if (ahead(1).text == "at")
   {
      take();
      take();
      ScriptNode object = object_operand();
      return ended("plot", start, {{"kind", "at"}, {"plot", object}, {"crop", nullptr}, {"result", result()}});
   }

   const std::string& kind = ahead(1 + (ahead(1).text == "var" ? kVariableTokens : 1)).text;

   if (kind == "at" || !contains(language_.plot_kinds, kind))
   {
      return std::nullopt;
   }

   take();
   ScriptNode plot = operand();
   take();
   json::Value crop = kind == "plant" ? json::Value(operand()) : json::Value();
   json::Value answer = language_.plot_answers.contains(kind) ? result() : json::Value();
   return ended("plot", start, {{"kind", kind}, {"plot", plot}, {"crop", crop}, {"result", answer}});
}

ScriptParser::Statement ScriptParser::travel(const ScriptToken& start)
{
   if (is_at_kind("flight", "FlightOp"))
   {
      take();
      std::string kind = take().text;

      if (kind == "menu")
      {
         return ended("flight", start, {{"kind", kind}, {"point", nullptr},
                                        {"transition", ScriptLanguage::kDefaultTransition},
                                        {"result", result("flight menu", start)}});
      }

      std::string point = name("a flight point name");
      std::string change = kind == "visit" ? transition() : ScriptLanguage::kDefaultTransition;
      return ended("flight", start, {{"kind", kind}, {"point", point}, {"transition", change}, {"result", nullptr}});
   }

   const std::string& after = ahead(1).text;

   if (is_at("escape") && (after == ";" || after == "->" || contains(language_.transitions, after)))
   {
      take();
      std::string change = transition();
      return ended("escape", start, {{"transition", change}, {"result", optional_result()}});
   }

   if (!is_at_kind("field_action", "FieldActionOp"))
   {
      return std::nullopt;
   }

   take();
   std::string kind = take().text;
   std::string action = name("a field action name");
   return ended("field_action", start, {{"kind", kind}, {"name", action},
                                        {"result", result("field_action " + kind, start)}});
}

// -- creatures --------------------------------------------------------------------------------------------------------

ScriptParser::Statement ScriptParser::creature_statement(const ScriptToken& start)
{
   if (is_at_kind("encounter", "EncounterOp"))
   {
      return encounter(start);
   }

   if (is_at("party") && begins_one(language_.party_kinds, ahead(1).text))
   {
      return party(start);
   }

   if (is_at_value("member", language_.member_fields))
   {
      take();
      ScriptNode slot = operand();
      const ScriptToken& field = take();

      if (!contains(language_.member_fields, field.text))
      {
         refuse(message("member reads ", join(language_.member_fields, ", "), ", found ", json::repr(field.text)),
                field);
      }

      json::Value which = field.text == "data" ? json::Value(operand()) : json::Value();
      return ended("member", start, {{"slot", slot}, {"field", field.text}, {"result", result()}, {"data", which}});
   }

   return is_at("battle") ? battle(start) : std::nullopt;
}

ScriptParser::Statement ScriptParser::battle(const ScriptToken& start)
{
   std::string kind = ahead(1).text;
   const std::string& second = ahead(1 + 1).text;
   bool is_query = kind == "rematch" && (second == "due" || second == "ready");

   if (is_query || kind == "prepare" || kind == "outcome")
   {
      take();
      take();

      if (is_query)
      {
         kind += " " + take().text;
      }

      return battle_setup(start, kind);
   }

   if (!contains(language_.machine.words("BattleKind"), kind))
   {
      return std::nullopt;
   }

   take();
   take();
   json::Array values;

   if (kind == "unowned" || kind == "scripted")
   {
      values.add(operand());
   }

   if (kind == "unowned")
   {
      values.add(operand());

      if (!is_at("->") && !is_at(";"))
      {
         values.add(operand());
      }
   }

   return ended("battle", start, {{"kind", kind}, {"args", values}, {"result", optional_result()}});
}

ScriptNode ScriptParser::battle_setup(const ScriptToken& start, const std::string& kind)
{
   json::Array values;
   json::Value answer;
   int flags = 0;

   if (kind == "prepare")
   {
      values.add(operand());
      values.add(operand());

      if (accept("item"))
      {
         values.add(operand());
      }

      if (accept("event"))
      {
         flags |= language_.machine.constant("kPrepareEvent");
      }
   }
   else
   {
      answer = result();
   }

   return ended("battle_setup", start, {{"kind", kind}, {"args", values}, {"result", answer}, {"flags", flags}});
}

ScriptNode ScriptParser::party(const ScriptToken& start)
{
   take();
   std::string kind = take().text;

   if (kind == "count" && accept("alive"))
   {
      kind = "count alive";
   }
   else if (kind == "has")
   {
      expect("type");
      kind = "has type";
   }
   else if (!contains(language_.party_kinds, kind))
   {
      refuse(message("party takes ", join(language_.party_kinds, ", "), ", found ", json::repr(kind)), start);
   }

   json::Value move;
   json::Value species;
   json::Value answer;
   json::Value given;
   json::Value level;
   json::Value held;
   bool leaves_eggs = kind == "count" && accept("hatched");

   if (kind == "count alive" && accept("except"))
   {
      given = operand();
   }
   else if (kind == "has type")
   {
      given = operand();
   }
   else if (kind == "find" && accept("species"))
   {
      kind = "find species";
      given = operand();
   }
   else if (kind == "find")
   {
      expect("move");
      move = operand();
   }
   else if (kind == "give" && accept("egg"))
   {
      kind = "give egg";
      given = operand();
   }
   else if (kind == "give")
   {
      given = operand();
      level = operand();
      held = accept("item") ? json::Value(operand()) : json::Value();
   }
   else if (kind == "forget")
   {
      given = operand();
      move = operand();
   }

   if (contains(kPartyAnswers, kind))
   {
      answer = result();

      if (kind == "find" && accept("species"))
      {
         species = variable_name();
      }
   }

   return ended("party", start, {{"kind", kind}, {"hatched", leaves_eggs}, {"move", move}, {"result", answer},
                                 {"species", species}, {"given", given}, {"level", level}, {"item", held}});
}

ScriptNode ScriptParser::encounter(const ScriptToken& start)
{
   take();
   std::string kind = take().text;
   ScriptNode statement = node("encounter", start, {{"kind", kind}});

   if (kind == "set")
   {
      encounter_side(statement);
   }
   else if (kind == "select")
   {
      const ScriptToken& side = next();
      auto known =
         std::ranges::find(language_.encounter_sides, side.text, &ScriptLanguage::Numbered::value_type::first);

      if (known != language_.encounter_sides.end() && side.text != "current")
      {
         take();
         statement.set("side", node("num", side, {{"value", known->second}}));
      }
      else
      {
         statement.set("side", operand());
      }
   }
   else if (kind == "get")
   {
      std::string field = word(language_.encounter_fields);
      statement.set("field", field);
      statement.set("result", result("encounter get " + field, start));
   }
   else if (kind == "text")
   {
      statement.set("which", word(words_of(language_.encounter_texts)));
      statement.set("flags", message_flags());
   }
   else if (kind == "next")
   {
      statement.set("result", optional_result());
   }

   return ended(std::move(statement));
}

void ScriptParser::encounter_side(ScriptNode& statement)
{
   statement.set("side", word(words_of(language_.encounter_sides)));
   statement.set("party", operand());
   statement.set("obj", object_operand());
   statement.set("beaten", nullptr);
   statement.set("texts", json::Object());
   statement.set("after", nullptr);
   statement.set("then", nullptr);
   statement.set("mode", 0);

   Words bits = words_of(language_.encounter_bits);
   Words text_words = words_of(language_.encounter_texts);
   json::Object texts;
   std::set<std::string> chosen;

   while (!is_at(";"))
   {
      const ScriptToken& part = next();

      if (accept("beaten"))
      {
         statement.set("beaten", flag_name());
      }
      else if (contains(text_words, part.text))
      {
         take();
         texts.set(part.text, text());
      }
      else if (accept("after"))
      {
         statement.set("after", name("a script name"));
      }
      else if (accept("then"))
      {
         statement.set("then", name("a script name"));
      }
      else if (accept("mode"))
      {
         statement.set("mode", number());
      }
      else if (contains(bits, part.text))
      {
         chosen.insert(take().text);
      }
      else
      {
         refuse(message("encounter set: expected beaten, ", join(text_words, ", "), ", after, then, mode, ",
                        join(bits, ", "), ", found ", json::repr(part.text)), part);
      }
   }

   statement.set("texts", texts);
   statement.set("bits", json::Array::of({chosen.begin(), chosen.end()}));
}

// -- the dex ----------------------------------------------------------------------------------------------------------

ScriptNode ScriptParser::dex(const ScriptToken& start)
{
   take();
   const std::string first = take().text;
   std::string kind = first;
   json::Value species;
   json::Value values;
   bool is_regional = false;

   if (auto known = kDexOperands.find(first); known != kDexOperands.end())
   {
      json::Array operands;

      for (int i = 0; i < known->second; i++)
      {
         operands.add(dex_operand());
      }

      values = operands;
   }
   else if (first == "held")
   {
      kind += " " + dex_part(first, {"item", "chance"}, " or ");
      values = json::Array{dex_operand(), operand()};
   }
   else if (first == "in")
   {
      kind += " " + dex_part(first, {"world", "region", "subregion"}, ", ");
      values = json::Array{dex_operand(), operand()};
   }
   else if (first == "research")
   {
      kind += " " + dex_part(first, {"points", "level"}, " or ");
      values = json::Array{dex_operand()};
   }
   else if (first == "raise")
   {
      json::Array operands = {dex_operand(), dex_operand()};
      bool has_amount = !is_at("->") && !is_at(";");
      operands.add(has_amount ? operand() : node("num", start, {{"value", 1}}));
      return ended("dex", start, {{"kind", "raise"}, {"regional", false}, {"species", nullptr},
                                  {"result", optional_result()}, {"operands", operands}});
   }
   else if (first == "enable")
   {
      expect("national");
      return ended("dex", start, {{"kind", "enable national"}, {"regional", false}, {"species", nullptr},
                                  {"result", nullptr}});
   }
   else if ((first == "seen" || first == "caught") && accept("species"))
   {
      kind += " species";
      species = operand();
   }
   else if (first == "seen" || first == "caught" || first == "complete")
   {
      is_regional = accept("regional");
   }

   if (!contains(language_.dex_kinds, kind))
   {
      refuse("dex: unknown kind " + json::repr(kind));
   }

   return ended("dex", start, {{"kind", kind}, {"regional", is_regional}, {"species", species}, {"result", result()},
                               {"operands", values}});
}

std::string ScriptParser::dex_part(const std::string& first, const Words& allowed, std::string_view separator)
{
   std::string part = take().text;

   if (!contains(allowed, part))
   {
      refuse(message("dex ", first, ": ", join(allowed, separator), ", got ", json::repr(part)));
   }

   return part;
}

ScriptNode ScriptParser::dex_operand()
{
   const ScriptToken& start = next();
   return start.kind == Kind::Text ? node("bestiary_name", start, {{"name", take().text}}) : operand();
}

// -- what a battle manifest names -------------------------------------------------------------------------------------

ScriptParser::Statement ScriptParser::named_statement(const ScriptToken& start)
{
   if (is_at_kind("nursery", "NurseryOp"))
   {
      take();
      std::string kind = take().text;
      json::Value value = contains(kNurseryOperand, kind) ? json::Value(operand()) : json::Value();
      bool is_named = !contains(kNurseryWaiting, kind) && accept("in");
      json::Value nursery = is_named ? json::Value(name("a nursery name")) : json::Value();
      json::Value money = kind == "withdraw" && accept("pay") ? json::Value(variable_name()) : json::Value();
      return ended("nursery", start, {{"kind", kind}, {"arg", value}, {"where", nursery}, {"money", money},
                                      {"result", result("nursery " + kind, start)}});
   }

   if (is_at_kind("contact", "ContactOp"))
   {
      return contact(start);
   }

   return is_at_kind("combine", "CombineOp") ? Statement(combine(start)) : std::nullopt;
}

ScriptNode ScriptParser::contact(const ScriptToken& start)
{
   take();
   std::string kind = take().text;
   std::string who = name(contains(kContactMethods, kind) ? "a call method name" : "a contact list name");
   auto count = kContactOperands.find(kind);
   json::Array values;

   for (int i = 0; count != kContactOperands.end() && i < count->second; i++)
   {
      values.add(operand());
   }

   auto [number, role_name] = kind == "role" ? role() : std::pair<json::Value, json::Value>();
   json::Value money = kind == "call" && accept("pay") ? json::Value(variable_name()) : json::Value();
   return ended("contact", start, {{"kind", kind}, {"name", who}, {"args", values}, {"role", number},
                                   {"role_name", role_name}, {"money", money},
                                   {"result", result("contact " + kind, start)}});
}

std::pair<json::Value, json::Value> ScriptParser::role()
{
   if (next().kind == Kind::Number)
   {
      return {number(), nullptr};
   }

   return {nullptr, name("a role name or ID")};
}

ScriptNode ScriptParser::combine(const ScriptToken& start)
{
   take();
   std::string kind = take().text;
   std::string method = name("a combination method name");
   json::Array members;
   json::Value chosen;

   if (kind != "open")
   {
      expect("(");
      members = list([this] { return combine_input(); });
      expect(")");

      if (contains(kCombineChoosing, kind) && accept("at"))
      {
         chosen = operand();
      }
      else if (kind == "option")
      {
         refuse("combine option needs at <n> (which of its results, from 1)", start);
      }
   }

   return ended("combine", start, {{"kind", kind}, {"name", method}, {"members", members}, {"chosen", chosen},
                                   {"result", result("combine " + kind, start)}});
}

ScriptNode ScriptParser::combine_input()
{
   // Without a value after it, "box" is a constant's name.
   if (is_at("box") && ahead(1).text != "," && ahead(1).text != ")")
   {
      const ScriptToken& start = take();
      return node("box_slot", start, {{"slot", operand()}});
   }

   return item();
}

// -- records ----------------------------------------------------------------------------------------------------------

ScriptParser::Statement ScriptParser::role_statement(const ScriptToken& start)
{
   if (accept("vehicle"))
   {
      bool is_number = next().kind == Kind::Number;
      json::Value index = is_number ? json::Value(number()) : json::Value();
      json::Value vehicle = is_number ? json::Value() : json::Value(name("a vehicle class name or number"));
      return ended("vehicle", start, {{"name", vehicle}, {"index", index}});
   }

   if (!is_at_name({"role_get", "role_set"}))
   {
      return std::nullopt;
   }

   bool reads = take().text == "role_get";
   expect("(");
   ScriptNode slot = operand();
   expect(",");
   auto [number, role_name] = role();
   json::Array values = accept(",") ? list([this] { return operand(); }) : json::Array();
   expect(")");
   size_t most = reads ? kRoleGetTail : kRoleSetTail;

   if (values.size() > most || (!reads && values.empty()))
   {
      refuse(reads ? "role_get takes (slot, role, element)" : "role_set takes (slot, role, [element,] value)", start);
   }

   json::Value element = values.size() == most ? values[0] : json::Value(node("num", start, {{"value", 0}}));

   if (reads)
   {
      // A variable is signed, so the widest role is read in parts.
      bool is_part = language_.machine.has("RoleBits") && accept("bits");
      json::Value first_bit = is_part ? json::Value(this->number()) : json::Value();
      json::Value bit_count = is_part ? json::Value(this->number()) : json::Value();
      return ended("role_get", start, {{"slot", slot}, {"role", number}, {"role_name", role_name},
                                       {"element", element}, {"first_bit", first_bit}, {"bit_count", bit_count},
                                       {"name", result()}});
   }

   return ended("role_set", start, {{"slot", slot}, {"role", number}, {"role_name", role_name}, {"element", element},
                                    {"value", values[values.size() - 1]}});
}

} // namespace jasper
