/// @file
/// See script_parser.h: tokens, declarations, operands and conditions.
#include "scripts/script_parser.h"

#include <algorithm>
#include <map>

#include "json/json_text.h"
#include "scripts/script_error.h"
#include "text.h"

namespace jasper
{

namespace
{

using Kind = ScriptToken::Kind;

/// Where the brace of "movement NAME {" stands, seen from its first word.
constexpr size_t kBraceAhead = 2;

/// Words for numbers.
const std::map<std::string, int> kTruths = {{"yes", 1}, {"true", 1}, {"no", 0}, {"false", 0}};

/// The constants of the words for objects every engine knows.
const std::map<std::string, const char*> kOwnObjects = {{"self", "kObjectSelf"}, {"player", "kObjectPlayer"}};

} // namespace

ScriptParser::ScriptParser(std::string_view source, const std::string& file, const ScriptLanguage& language)
   : language_(language), file_(file), tokens_(script_lexer::tokens(source, file, language.keywords))
{
}

std::vector<ScriptNode> ScriptParser::declarations()
{
   std::vector<ScriptNode> found;

   while (next().kind != Kind::End)
   {
      found.push_back(declaration());
   }

   return found;
}

// -- tokens -----------------------------------------------------------------------------------------------------------

const ScriptToken& ScriptParser::next() const
{
   return ahead(0);
}

const ScriptToken& ScriptParser::ahead(size_t distance) const
{
   return tokens_[std::min(at_ + distance, tokens_.size() - 1)];
}

void ScriptParser::refuse(const std::string& reason) const
{
   refuse(reason, next());
}

void ScriptParser::refuse(const std::string& reason, const ScriptToken& token) const
{
   throw ScriptError(reason, {file_, token.line, token.column});
}

std::string ScriptParser::shown(const ScriptToken& token)
{
   return json::repr(token.text.empty() ? "end of file" : token.text);
}

const ScriptToken& ScriptParser::take()
{
   const ScriptToken& token = next();
   at_++;
   return token;
}

bool ScriptParser::is_at(std::string_view text) const
{
   return next().text == text && (next().kind == Kind::Name || next().kind == Kind::Symbol);
}

bool ScriptParser::is_at_name(const Words& words) const
{
   return next().kind == Kind::Name && contains(words, next().text);
}

bool ScriptParser::accept(std::string_view text)
{
   bool is_there = is_at(text);
   at_ += is_there ? 1 : 0;
   return is_there;
}

void ScriptParser::expect(std::string_view text)
{
   if (!accept(text))
   {
      refuse(message("expected '", text, "', found ", shown(next())));
   }
}

std::string ScriptParser::name(const std::string& what)
{
   if (next().kind != Kind::Name || language_.keywords.contains(next().text))
   {
      refuse(message("expected ", what, ", found ", shown(next())));
   }

   return take().text;
}

int64_t ScriptParser::number()
{
   if (next().kind != Kind::Number)
   {
      refuse("expected a number, found " + shown(next()));
   }

   return script_lexer::value_of(take().text);
}

std::string ScriptParser::word(const Words& allowed)
{
   if (!contains(allowed, next().text))
   {
      refuse(message("expected ", join(allowed, ", "), ", found ", shown(next())));
   }

   return take().text;
}

std::optional<std::string> ScriptParser::optional_word(const Words& allowed)
{
   return contains(allowed, next().text) ? std::optional(take().text) : std::nullopt;
}

json::Value ScriptParser::word_or_null(const Words& allowed)
{
   std::optional<std::string> found = optional_word(allowed);
   return found ? json::Value(*found) : json::Value();
}

ScriptNode ScriptParser::node(const char* kind, const ScriptToken& token,
                              std::initializer_list<json::Object::Entry> fields)
{
   ScriptNode made = {{"k", kind}, {"line", token.line}, {"col", token.column}};

   for (const auto& [key, value] : fields)
   {
      made.set(key, value);
   }

   return made;
}

json::Array ScriptParser::names(const std::string& what)
{
   return list([&] { return name(what); });
}

json::Array ScriptParser::operands_until(std::string_view close)
{
   json::Array found = is_at(close) ? json::Array() : list([this] { return operand(); });
   expect(close);
   return found;
}

// -- declarations -----------------------------------------------------------------------------------------------------

ScriptNode ScriptParser::declaration()
{
   const ScriptToken& start = next();

   if (accept("flag"))
   {
      std::string flag = name("a flag name");
      std::string kept = accept(":") ? lifetime() : language_.lifetimes.front();
      expect(";");
      return node("flag", start, {{"name", flag}, {"lifetime", kept}});
   }

   if (accept("var"))
   {
      return variable(start);
   }

   if (accept("const"))
   {
      std::string constant = name("a constant name");
      expect("=");
      int64_t value = number();
      expect(";");
      return node("const", start, {{"name", constant}, {"value", value}});
   }

   if (accept("native"))
   {
      return native(start);
   }

   if (accept("script"))
   {
      std::string script = name("a script name");
      return node("script", start, {{"name", script}, {"body", block()}});
   }

   if (accept("map_scripts"))
   {
      return map_scripts(start);
   }

   if (is_at("when"))
   {
      return when(start, &ScriptParser::declaration_block);
   }

   if (Statement found = listed_declaration(start))
   {
      return *found;
   }

   refuse("expected a declaration (flag, var, const, native, script, map_scripts, when, movement, mart, step), found " +
          shown(start));
}

ScriptNode ScriptParser::variable(const ScriptToken& start)
{
   std::string variable = name("a variable name");
   expect(":");

   if (!ScriptLanguage::kTypes.contains(next().text))
   {
      refuse("expected a type: u8, u16 or u32");
   }

   std::string type = take().text;
   std::string kept = contains(language_.lifetimes, next().text) ? lifetime() : language_.lifetimes.front();
   json::Value range;

   if (next().kind == Kind::Number)
   {
      int64_t lowest = number();
      expect("..");
      range = json::Array{lowest, number()};
   }

   expect(";");
   return node("var", start, {{"name", variable}, {"type", type}, {"lifetime", kept}, {"range", range}});
}

ScriptNode ScriptParser::native(const ScriptToken& start)
{
   std::string native = name("a native name");
   expect("(");
   json::Array parameters = is_at(")") ? json::Array() : names("a parameter name");
   expect(")");
   bool returns = accept("->");

   if (returns)
   {
      expect("value");
   }

   bool waits = accept("waits");
   expect(";");
   return node("native", start, {{"name", native}, {"params", parameters}, {"returns", returns}, {"waits", waits}});
}

ScriptNode ScriptParser::map_scripts(const ScriptToken& start)
{
   std::string map = name("a map name");
   expect("{");
   json::Array entries;

   while (!accept("}"))
   {
      const ScriptToken& entry = next();

      if (!contains(language_.triggers, entry.text))
      {
         refuse("expected " + join(language_.triggers, ", "));
      }

      take();
      json::Value decides = ScriptLanguage::kConditionTriggers.contains(entry.text) ? json::Value(condition())
                                                                                     : json::Value();
      expect("->");
      std::string script = name("a script name");
      expect(";");
      entries.add(node("trigger", entry, {{"kind", entry.text}, {"cond", decides}, {"script", script}}));
   }

   return node("map_scripts", start, {{"name", map}, {"entries", entries}});
}

ScriptParser::Statement ScriptParser::listed_declaration(const ScriptToken& start)
{
   bool is_step = is_at("step");
   bool is_listed = is_step || is_at("movement") || is_at("mart");

   if (!is_listed || ahead(1).kind != Kind::Name || ahead(kBraceAhead).text != (is_step ? ";" : "{"))
   {
      return std::nullopt;
   }

   take();

   if (is_step)
   {
      std::string step = name("a route step name");
      expect(";");
      return node("step", start, {{"name", step}});
   }

   if (start.text == "movement")
   {
      std::string movement = name("a movement name");
      return node("movement", start, {{"name", movement}, {"steps", route_steps()}});
   }

   std::string mart = name("a mart name");
   expect("{");
   return node("mart", start, {{"name", mart}, {"items", operands_until("}")}});
}

json::Array ScriptParser::declaration_block()
{
   expect("{");
   json::Array body;

   while (!accept("}"))
   {
      body.add(declaration());
   }

   return body;
}

ScriptNode ScriptParser::when(const ScriptToken& start, Block contents)
{
   expect("when");
   bool is_negated = accept("not");
   json::Array games;
   json::Value glitch;

   if (is_at("glitch") && ahead(1).text == "(")
   {
      take();
      expect("(");

      if (next().kind != Kind::Text || next().text.empty())
      {
         refuse("glitch(...) names a glitch id as a string");
      }

      glitch = take().text;
   }
   else
   {
      expect("game");
      expect("(");
      games = names("a game name");
   }

   expect(")");
   json::Array body = (this->*contents)();
   json::Value other = accept("else") ? json::Value((this->*contents)()) : json::Value();
   return node("when", start, {{"negate", is_negated}, {"games", games}, {"glitch", glitch}, {"body", body},
                               {"other", other}});
}

std::string ScriptParser::lifetime()
{
   if (!contains(language_.lifetimes, next().text))
   {
      refuse("expected a lifetime: permanent, daily, area or map");
   }

   return take().text;
}

json::Array ScriptParser::route_steps()
{
   expect("{");
   json::Array steps;

   while (!accept("}"))
   {
      Words words;

      while (!is_at(";") && !is_at("}"))
      {
         const ScriptToken& token = take();

         if (token.kind == Kind::End)
         {
            refuse("expected ';' before the end of the file", token);
         }

         words.push_back(token.text);
      }

      accept(";");

      if (!words.empty())
      {
         steps.add(json::Array::of(words));
      }
   }

   return steps;
}

// -- operands ---------------------------------------------------------------------------------------------------------

std::string ScriptParser::reference(const std::string& word, const std::string& what)
{
   expect(word);
   expect("(");
   std::string found = name(what);
   expect(")");
   return found;
}

std::string ScriptParser::variable_name()
{
   return reference("var", "a variable name");
}

std::string ScriptParser::flag_name()
{
   return reference("flag", "a flag name");
}

json::Value ScriptParser::result()
{
   expect("->");
   return variable_name();
}

json::Value ScriptParser::optional_result()
{
   return is_at("->") ? result() : json::Value();
}

json::Value ScriptParser::result(const std::string& statement, const ScriptToken& start)
{
   if (!is_at("->"))
   {
      refuse(statement + " needs -> var(v)", start);
   }

   return result();
}

ScriptNode ScriptParser::operand()
{
   const ScriptToken& start = next();

   if (start.kind == Kind::Number)
   {
      return node("num", start, {{"value", number()}});
   }

   if (start.kind == Kind::Reference)
   {
      return node("ref", start, {{"ref", take().text}});
   }

   if (Statement found = called_operand(start))
   {
      return *found;
   }

   if (auto query = language_.queries.find(start.text); query != language_.queries.end())
   {
      take();
      json::Value object;

      if (query->second.is_truthy())
      {
         expect("(");
         object = object_operand();
         expect(")");
      }

      return node("query", start, {{"query", start.text}, {"obj", object}});
   }

   if (auto truth = kTruths.find(start.text); truth != kTruths.end())
   {
      take();
      return node("num", start, {{"value", truth->second}});
   }

   if (start.kind != Kind::Name || language_.keywords.contains(start.text))
   {
      refuse("expected a value (number, constant, var(...), yes / no), found " + json::repr(start.text));
   }

   return node("constname", start, {{"name", take().text}});
}

ScriptParser::Statement ScriptParser::called_operand(const ScriptToken& start)
{
   if (ahead(1).text != "(")
   {
      return std::nullopt;
   }

   if (is_at("var"))
   {
      return node("varop", start, {{"name", variable_name()}});
   }

   if (is_at("map"))
   {
      return node("mapref", start, {{"name", reference("map", "a map name")}});
   }

   if (ScriptLanguage::kLevels.contains(start.text))
   {
      return node("levelref", start,
                  {{"level", start.text}, {"name", reference(start.text, message("a ", start.text, " name"))}});
   }

   if (is_at("script"))
   {
      return node("scriptref", start, {{"name", reference("script", "a script name")}});
   }

   return std::nullopt;
}

ScriptNode ScriptParser::object_operand()
{
   const ScriptToken& start = next();
   std::optional<int> value;

   if (start.kind == Kind::Name)
   {
      auto own = kOwnObjects.find(start.text);
      auto word = language_.object_words.find(start.text);

      if (own != kOwnObjects.end())
      {
         value = language_.machine.constant(own->second);
      }
      else if (word != language_.object_words.end() && ahead(1).text != "(")
      {
         value = word->second;
      }
   }

   if (!value)
   {
      return operand();
   }

   take();
   return node("num", start, {{"value", *value}, {"obj", start.text}});
}

bool ScriptParser::is_text(size_t distance) const
{
   const ScriptToken& token = ahead(distance);
   return token.kind == Kind::Text || (token.kind == Kind::Reference && token.text.starts_with("text:")) ||
          (token.text == "buffer" && ahead(distance + 1).text == "(");
}

ScriptNode ScriptParser::text()
{
   const ScriptToken& start = next();

   if (!is_text())
   {
      refuse("expected a text: \"...\", text:key or buffer(N)");
   }

   take();

   if (start.kind == Kind::Text)
   {
      return node("inline", start, {{"text", start.text}});
   }

   if (start.kind == Kind::Reference)
   {
      return node("textkey", start, {{"ref", start.text}});
   }

   expect("(");
   int64_t index = number();
   expect(")");
   return node("textbuffer", start, {{"index", index}});
}

std::string ScriptParser::self_switch()
{
   expect("self");
   expect("(");
   const ScriptToken& token = next();
   std::string letter = name("a self switch letter (A-D)");

   if (!ScriptLanguage::kSelfSwitches.contains(letter))
   {
      refuse("self switches are A, B, C and D, not " + json::repr(letter), token);
   }

   expect(")");
   return letter;
}

// -- conditions -------------------------------------------------------------------------------------------------------

ScriptNode ScriptParser::condition()
{
   return chain("||", "or", &ScriptParser::and_condition);
}

ScriptNode ScriptParser::and_condition()
{
   return chain("&&", "and", &ScriptParser::single_condition);
}

ScriptNode ScriptParser::chain(const char* symbol, const char* kind, ScriptNode (ScriptParser::*part)())
{
   ScriptNode left = (this->*part)();

   while (is_at(symbol))
   {
      const ScriptToken& token = take();
      left = node(kind, token, {{"a", left}, {"b", (this->*part)()}});
   }

   return left;
}

ScriptNode ScriptParser::single_condition()
{
   const ScriptToken& start = next();

   if (accept("!"))
   {
      return node("not", start, {{"a", single_condition()}});
   }

   if (accept("("))
   {
      ScriptNode inner = condition();
      expect(")");
      return inner;
   }

   if (is_at("flag"))
   {
      return node("flagc", start, {{"name", flag_name()}});
   }

   if (is_at("self") && ahead(1).text == "(")
   {
      return node("selfc", start, {{"letter", self_switch()}});
   }

   ScriptNode left = operand();
   const ScriptToken& compare = next();

   if (!contains(language_.compares, compare.text))
   {
      refuse("expected a comparison (== != < <= > >=)");
   }

   take();
   return node("cmp", compare, {{"op", compare.text}, {"a", left}, {"b", operand()}});
}

} // namespace jasper
