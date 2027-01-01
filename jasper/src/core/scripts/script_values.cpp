/// @file
/// See script_compiler.h. This part writes values, conditions and texts.
#include <algorithm>
#include <cstdint>

#include "errors.h"
#include "json/json_text.h"
#include "scripts/script_compiler.h"
#include "sequences/sequence_format.h"
#include "text.h"

namespace jasper
{

using namespace script_nodes;

namespace
{

/// How each comparison reads when it must not hold.
const std::map<std::string, std::string> kNegations = {{"==", "!="}, {"!=", "=="}, {"<", ">="},
                                                       {"<=", ">"},  {">", "<="},  {">=", "<"}};

/// Map objects of a map.
constexpr int kLastObject = 63;

/// The highest index of a text buffer.
constexpr int64_t kMaxBuffer = UINT32_MAX;

bool holds(const std::string& comparison, int64_t a, int64_t b)
{
   bool is_one = (comparison == "==" && a == b) || (comparison == "!=" && a != b) || (comparison == "<" && a < b);
   return is_one || (comparison == "<=" && a <= b) || (comparison == ">" && a > b) || (comparison == ">=" && a >= b);
}

} // namespace

// -- values -----------------------------------------------------------------------------------------------------------

ScriptNode ScriptCompiler::number(int64_t value, const ScriptNode& node)
{
   ScriptNode made;
   made.set("k", "num");
   made.set("line", node.get("line"));
   made.set("col", node.get("col"));
   made.set("value", value);
   return made;
}

const ScriptNode& ScriptCompiler::operand(const ScriptNode& node, const char* key)
{
   static const ScriptNode kZero = number(0, {});
   const ScriptNode* found = node.child(key);
   return found != nullptr ? *found : kZero;
}

int ScriptCompiler::constant(const char* name) const
{
   return language_.machine.constant(name);
}

std::optional<int64_t> ScriptCompiler::value_of(const ScriptNode& node)
{
   std::string kind = kind_of(node);
   std::string name = node.text_or("name", "");

   if (kind == "num")
   {
      int64_t value = node.integer("value", 0);

      if (value < INT32_MIN || value > INT32_MAX)
      {
         error("values must fit 32 bits", node);
         return 0;
      }

      return value;
   }

   if (kind == "constname")
   {
      if (const ScriptNode* declared = constants_.find(name))
      {
         return declared->integer("value", 0);
      }

      if (bestiary_ && bestiary_->constants.contains(name))
      {
         return bestiary_->constants.at(name);
      }

      error(message("unknown constant ", json::repr(name)), node);
      return 0;
   }

   if (kind == "ref")
   {
      // The key's 32 bits, read as a signed number.
      return static_cast<int32_t>(key(node.text_or("ref", ""), "reference", node));
   }

   if (kind == "mapref")
   {
      return map_index(name, node);
   }

   if (kind == "levelref")
   {
      return level_index(name, node);
   }

   if (kind == "scriptref")
   {
      std::set<std::string> reached;
      return script_id(name, node, reached);
   }

   return std::nullopt;
}

int ScriptCompiler::map_index(const std::string& name, const ScriptNode& node)
{
   if (!inputs_.world)
   {
      error("map(...) needs the world manifest (its map order)", node);
      return 0;
   }

   int found = index_of(inputs_.world->maps, name);

   if (found < 0)
   {
      error(message("unknown map ", json::repr(name)), node);
   }

   return std::max(found, 0);
}

int ScriptCompiler::level_index(const std::string& name, const ScriptNode& node)
{
   std::string kind = node.text_or("level", "");

   if (!inputs_.world)
   {
      error(message(kind, "(...) needs the world manifest (its worlds tree)"), node);
      return 0;
   }

   auto levels = inputs_.world->levels.find(kind);
   std::vector<std::string> names = levels != inputs_.world->levels.end() ? levels->second : std::vector<std::string>();
   int found = index_of(names, name);

   if (found < 0)
   {
      error(message("unknown ", kind, " ", json::repr(name), " (the world's worlds tree names ", listed(names), ")"),
            node);
   }

   return std::max(found, 0);
}

uint32_t ScriptCompiler::key(const std::string& reference, const std::string& where, const ScriptNode& node)
{
   try
   {
      return sequence_values::asset(reference, where);
   }
   catch (const ManifestError& problem)
   {
      error(problem.what(), node);
      return 0;
   }
}

uint32_t ScriptCompiler::key_of_kind(const std::string& reference, const std::string& where, const std::string& kind,
                                     const ScriptNode& node, const std::string& problem)
{
   uint32_t found = key(reference, where, node);

   // It may come from another asset manifest than the scripts' own.
   if (const std::string* known = asset_kind(found); known != nullptr && *known != kind)
   {
      error(message(problem, ": ", reference, " is a ", *known, ", not a ", kind), node);
   }

   return found;
}

const std::string* ScriptCompiler::asset_kind(uint32_t key) const
{
   if (!inputs_.assets)
   {
      return nullptr;
   }

   auto found = inputs_.assets->find(key);
   return found != inputs_.assets->end() ? &found->second : nullptr;
}

void ScriptCompiler::check_object(const ScriptNode& object, const ScriptNode& node, bool allows_last)
{
   std::optional<int64_t> value = value_of(object);

   if (!value)
   {
      return;
   }

   const std::string* word = object.text("obj");

   if (word != nullptr && *word == "last" && !allows_last)
   {
      error("last names the object last given a route only in wait_moves", node);
   }

   int first = settings_->object_base;
   int last = first + kLastObject;

   if (word == nullptr && (*value < first || *value > last))
   {
      error(message("object ", *value, " is not a local ID (", first, "-", last, "); use self or player for those"),
            node);
   }
}

int ScriptCompiler::variable_id(const std::string& name, const ScriptNode& node)
{
   auto found = variable_ids_.find(name);

   if (found == variable_ids_.end())
   {
      error(message("unknown variable ", json::repr(name)), node);
      return 0;
   }

   used_.insert({ScriptName::Kind::Variable, name});
   return found->second;
}

int ScriptCompiler::flag_id(const std::string& name, const ScriptNode& node)
{
   auto found = flag_ids_.find(name);

   if (found == flag_ids_.end())
   {
      error(message("unknown flag ", json::repr(name)), node);
      return 0;
   }

   used_.insert({ScriptName::Kind::Flag, name});
   return found->second;
}

int ScriptCompiler::script_id(const std::string& name, const ScriptNode& node, std::set<std::string>& reached)
{
   auto found = script_ids_.find(name);

   if (found == script_ids_.end())
   {
      error(message("unknown script ", json::repr(name)), node);
      return 0;
   }

   used_.insert({ScriptName::Kind::Script, name});
   reached.insert(name);
   return found->second;
}

void ScriptCompiler::write_variable(Body& body, const ScriptNode& node, const char* key)
{
   const std::string* name = node.text(key);
   body.code.word(name != nullptr ? variable_id(*name, node) : constant("kNoVar"));
}

void ScriptCompiler::write_operand(Body& body, const ScriptNode& node)
{
   if (kind_of(node) == "query")
   {
      write_query(body, node);
      return;
   }

   std::optional<int64_t> value = value_of(node);

   if (!value)
   {
      body.code.byte(constant("kOpVar"));
      body.code.word(variable_id(node.text_or("name", ""), node));
   }
   else if (*value >= 0 && *value <= kMaxByte)
   {
      // The smallest form that holds it.
      body.code.byte(constant("kOpConst8"));
      body.code.byte(*value);
   }
   else if (*value >= INT16_MIN && *value <= INT16_MAX)
   {
      body.code.byte(constant("kOpConst16"));
      body.code.word(*value);
   }
   else
   {
      body.code.byte(constant("kOpConst32"));
      body.code.long_word(*value);
   }
}

void ScriptCompiler::write_query(Body& body, const ScriptNode& node)
{
   body.code.byte(constant("kOpQuery"));
   body.code.byte(index(node, "query", "Query"));
   const ScriptNode* object = node.child("obj");
   std::optional<int64_t> number = object != nullptr ? value_of(*object) : 0;

   if (!number)
   {
      error("a query names its object with self, player or a constant local ID", node);
   }
   else if (object != nullptr)
   {
      check_object(*object, node);
   }

   body.code.byte(number.value_or(0));
}

void ScriptCompiler::write_operands(Body& body, const ScriptNode& node, std::initializer_list<const char*> keys)
{
   for (const char* key : keys)
   {
      if (const ScriptNode* found = node.child(key))
      {
         write_operand(body, *found);
      }
   }
}

void ScriptCompiler::write_operand_list(Body& body, const ScriptNode& node, const char* key)
{
   for (const ScriptNode* entry : node.objects(key))
   {
      write_operand(body, *entry);
   }
}

int ScriptCompiler::index(const ScriptNode& node, const char* key, const char* kind) const
{
   return std::max(index_of(language_.machine.words(kind), node.text_or(key, "")), 0);
}

// -- ranges -----------------------------------------------------------------------------------------------------------

void ScriptCompiler::check_span(const ScriptNode& node, const char* key, int64_t lowest, int64_t highest,
                                const std::string& what)
{
   std::string name = node.text_or(key, "");
   const ScriptNode* variable = variables_.find(name);

   if (variable == nullptr)
   {
      return;
   }

   int64_t first = variable->integer("lo", 0);
   int64_t last = std::max(first, variable->integer("hi", 0));

   if (lowest < first || highest > last)
   {
      error(message(what, " stores ", lowest, "..", highest, ", outside ", name, "'s range ", first, "..", last), node);
   }
}

void ScriptCompiler::check_range(const std::string& name, const ScriptNode& node, std::optional<int64_t> value)
{
   const ScriptNode* variable = variables_.find(name);

   if (variable == nullptr || !value)
   {
      return;
   }

   int64_t first = variable->integer("lo", 0);
   int64_t last = std::max(first, variable->integer("hi", 0));

   if (*value < first || *value > last)
   {
      error(message(*value, " is outside ", name, "'s range ", first, "..", last), node);
   }
}

// -- texts ------------------------------------------------------------------------------------------------------------

void ScriptCompiler::write_text(Body& body, const ScriptNode& node)
{
   std::string kind = kind_of(node);

   if (kind == "textbuffer")
   {
      int64_t buffer = node.integer("index", 0);

      if (buffer < 0 || buffer > kMaxBuffer)
      {
         error(message("buffer(", buffer, ") is past a text buffer's index"), node);
      }

      body.code.byte(constant("kTextBuffer"));
      body.code.long_word(buffer);
   }
   else if (kind == "inline")
   {
      body.code.byte(constant("kTextInline"));
      body.code.long_word(place_of(text_codes(node)));
   }
   else
   {
      std::string reference = node.text_or("ref", "");
      uint32_t found = key(reference, "text", node);
      const std::string* known = asset_kind(found);

      if (inputs_.assets && (known == nullptr || *known != "text"))
      {
         error(message(reference, " is not a text asset of the game"), node);
      }

      body.code.byte(constant("kTextAsset"));
      body.code.long_word(found);
   }
}

CodePage::Codes ScriptCompiler::text_codes(const ScriptNode& node)
{
   const std::string where = "text";

   try
   {
      const json::Value& text = node.get("text");
      const std::optional<FieldText>& field = placeholders_->field();
      return field ? field->encode(text, where) : inputs_.page->encode(text, where, std::nullopt);
   }
   catch (const ManifestError& problem)
   {
      // The place says it already.
      std::string reason = problem.what();
      std::string prefix = where + ": ";

      for (size_t at = reason.find(prefix); at != std::string::npos; at = reason.find(prefix, at))
      {
         reason.erase(at, prefix.size());
      }

      error(reason, node);
      return {text_format::kEnd};
   }
}

int ScriptCompiler::place_of(const CodePage::Codes& codes)
{
   auto [found, is_new] = text_places_.try_emplace(codes, static_cast<int>(texts_.size()));

   if (is_new)
   {
      texts_.insert(texts_.end(), codes.begin(), codes.end());
   }

   return found->second;
}

int ScriptCompiler::label_place(const std::string& label, const std::string& where)
{
   try
   {
      return place_of(inputs_.page->encode(label, "label", std::nullopt));
   }
   catch (const ManifestError& problem)
   {
      error(message(where, ": ", problem.what()));
      return place_of({text_format::kEnd});
   }
}

// -- conditions -------------------------------------------------------------------------------------------------------

namespace
{

/// Whether a condition is made of others.
bool is_joined(const std::string& kind)
{
   return kind == "and" || kind == "or" || kind == "not" || kind == "cmp";
}

} // namespace

std::set<std::string> ScriptCompiler::dynamic_parts(const ScriptNode& condition) const
{
   std::string kind = kind_of(condition);
   std::set<std::string> found;

   if (is_joined(kind))
   {
      for (const char* side : {"a", "b"})
      {
         if (const ScriptNode* part = condition.child(side))
         {
            found.merge(dynamic_parts(*part));
         }
      }
   }
   else if (kind == "selfc")
   {
      found.insert("self switches");
   }
   else if (kind == "query")
   {
      found.insert(condition.text_or("query", ""));
   }

   return found;
}

std::set<ScriptName> ScriptCompiler::dependencies(const ScriptNode& condition) const
{
   std::string kind = kind_of(condition);
   std::string name = condition.text_or("name", "");
   std::set<ScriptName> found;

   if (is_joined(kind))
   {
      for (const char* side : {"a", "b"})
      {
         if (const ScriptNode* part = condition.child(side))
         {
            found.merge(dependencies(*part));
         }
      }
   }
   else if (kind == "flagc")
   {
      found.insert({ScriptName::Kind::Flag, name});
   }
   else if (kind == "varop")
   {
      found.insert({ScriptName::Kind::Variable, name});
   }

   return found;
}

void ScriptCompiler::jump(Body& body, const ScriptNode& condition, const std::string& label, bool holds)
{
   std::string kind = kind_of(condition);

   if (kind == "not")
   {
      jump(body, operand(condition, "a"), label, !holds);
   }
   else if (kind == "and" || kind == "or")
   {
      // "a && b" holds when both do, "a || b" when either does: one of the two needs a way around the second.
      bool needs_both = holds == (kind == "and");
      std::string around = needs_both ? body.code.new_label() : label;
      jump(body, operand(condition, "a"), around, needs_both ? !holds : holds);
      jump(body, operand(condition, "b"), label, holds);

      if (needs_both)
      {
         body.code.place(around);
      }
   }
   else if (kind == "flagc")
   {
      body.code.operation(holds ? "IfFlagSet" : "IfFlagClear");
      body.code.word(flag_id(condition.text_or("name", ""), condition));
      body.code.target(label, condition);
   }
   else if (kind == "selfc")
   {
      body.code.operation(holds ? "IfSelfSet" : "IfSelfClear");
      body.code.byte(self_switch(condition));
      body.code.target(label, condition);
      body.uses_self_switches = true;
   }
   else
   {
      compare(body, condition, label, holds);
   }
}

void ScriptCompiler::compare(Body& body, const ScriptNode& condition, const std::string& label, bool is_taken)
{
   std::string comparison = condition.text_or("op", "");
   comparison = is_taken ? comparison : kNegations.at(comparison);
   const ScriptNode& left = operand(condition, "a");
   const ScriptNode& right = operand(condition, "b");
   std::optional<int64_t> a = value_of(left);
   std::optional<int64_t> b = value_of(right);

   // Two constants are compared now.
   if (a && b)
   {
      if (holds(comparison, *a, *b))
      {
         body.code.operation("Goto");
         body.code.target(label, condition);
      }

      return;
   }

   body.code.operation("IfCompare");
   body.code.byte(std::max(index_of(language_.compares, comparison), 0));
   write_operand(body, left);
   write_operand(body, right);
   body.code.target(label, condition);
}

int ScriptCompiler::self_switch(const ScriptNode& node)
{
   const std::set<std::string>& letters = ScriptLanguage::kSelfSwitches;
   auto found = letters.find(node.text_or("letter", ""));
   return found != letters.end() ? static_cast<int>(std::distance(letters.begin(), found)) : 0;
}

} // namespace jasper
