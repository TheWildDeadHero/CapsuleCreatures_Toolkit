/// @file
/// See effect_parser.h.
#include "compilers/effects/effect_parser.h"

#include <algorithm>

#include "compilers/effects/effect_actions.h"
#include "compilers/effects/effect_hooks.h"
#include "compilers/effects/effect_lexer.h"
#include "compilers/effects/effect_numbers.h"
#include "compilers/effects/effect_refs.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::effects
{

namespace
{

/// A point and the name or number after it.
constexpr size_t kFieldTokens = 2;

const std::vector<std::string>& word_operators()
{
   static const std::vector<std::string> words = {"and", "or", "not"};
   return words;
}

/// The operators of two values, the ones that bind least first.
const std::vector<std::vector<std::string>>& operator_levels()
{
   static const std::vector<std::vector<std::string>> levels =
   {
      {"or"}, {"and"}, {"==", "!="}, {"<", "<=", ">", ">="}, {"<<", ">>"}, {"+", "-"}, {"*", "/", "%"},
   };
   return levels;
}

class Parser
{
public:
   Parser(const std::string& text, const std::string& file) :
      file_(file),
      tokens_(tokens_of(text, file))
   {
   }

   json::Value whole_file();
   json::Value expression();
   json::Value statement();

   /// Refuses words after the end of what was asked for.
   void expect_end(const std::string& what);

   Positions take_positions()
   {
      return std::move(positions_);
   }

private:
   using Operators = std::vector<const json::Object*>;

   /// @name Words
   ///@{
   const Token& peek(size_t ahead = 0) const;
   const Token& next();
   bool is_symbol(std::string_view symbol) const;
   bool is_word(std::string_view word) const;
   bool is_end() const;
   void expect(std::string_view symbol);
   std::string name(const std::string& what);
   std::string name_or_text(const std::string& what);
   ///@}

   [[noreturn]] void refuse(const std::string& message) const;
   [[noreturn]] void refuse(const std::string& message, const Token& token) const;

   /// Makes a node, and notes where it stands.
   json::Value node_at(json::Object node, Position position);

   /// @name Owners
   ///@{
   json::Object comment();
   json::Value owner();
   void member(json::Object& owner, json::Array& handlers);
   json::Value tags(const json::Object& owner, const Token& start);
   json::Object handler_head(const std::string& word, const Token& start);
   json::Value block();
   ///@}

   /// @name Statements
   ///@{
   json::Value let();
   json::Value repeat();
   json::Value loop();
   json::Value ask();
   json::Value if_statement();
   json::Value chance();
   json::Value assignment();
   json::Value action();
   void read_part(json::Object& node, const ActionPart& part, const std::string& word,
                  const std::vector<std::string>& flags);
   std::string side(const std::string& word);
   json::Value expressions();
   void read_flags(json::Object& node, const ActionPart& part, const std::string& word);
   void read_mode(json::Object& node, const ActionPart& part, const std::string& word);
   ///@}

   /// @name Expressions
   ///@{
   json::Value binary(size_t level, Operators& operators);
   json::Value unary(Operators& operators);
   json::Value operation(const std::string& op, json::Array operands, Operators& operators);
   std::optional<std::string> operator_here() const;
   json::Value atom();
   json::Value named(const Token& start);
   json::Value call(const Token& start);
   json::Value chain(const std::string& head, const Token& start, const std::optional<std::string>& of);
   json::Value ref_argument();
   std::string plain_word(const std::string& what);
   void close();
   ///@}

   const std::string& file_;
   std::vector<Token> tokens_;
   size_t position_ = 0;
   Positions positions_;
};

// Words ---------------------------------------------------------------------------------------------------------------

const Token& Parser::peek(size_t ahead) const
{
   return tokens_[std::min(position_ + ahead, tokens_.size() - 1)];
}

const Token& Parser::next()
{
   return tokens_[position_++];
}

bool Parser::is_symbol(std::string_view symbol) const
{
   return peek().is_symbol(symbol);
}

bool Parser::is_word(std::string_view word) const
{
   return peek().is_word(word);
}

bool Parser::is_end() const
{
   return peek().kind == Token::Kind::End;
}

/// A token as the messages quote it.
std::string got(const Token& token)
{
   return json::repr(token.text.empty() ? "the end" : token.text);
}

void Parser::refuse(const std::string& message) const
{
   refuse(message, peek());
}

void Parser::refuse(const std::string& message, const Token& token) const
{
   throw EffectError(message, file_, token.position);
}

void Parser::expect(std::string_view symbol)
{
   if (!is_symbol(symbol))
   {
      refuse(message("expected ", json::repr(symbol), ", got ", got(peek())));
   }

   position_++;
}

std::string Parser::name(const std::string& what)
{
   const Token& token = peek();

   if (token.kind != Token::Kind::Name)
   {
      refuse(message("expected ", what, ", got ", got(token)));
   }

   position_++;
   bool has_field = token.text == kInput && is_symbol(".") &&
      (peek(1).kind == Token::Kind::Name || peek(1).kind == Token::Kind::Number);

   if (!has_field)
   {
      return token.text;
   }

   // input.0, input.ROLE or input.METHOD.ROLE
   const Token& which = peek(1);
   position_ += kFieldTokens;

   if (which.kind != Token::Kind::Name || !is_symbol(".") || peek(1).kind != Token::Kind::Name)
   {
      return message(kInput, ".", which.text);
   }

   const std::string& role = peek(1).text;
   position_ += kFieldTokens;
   return message(kInput, ".", which.text, ".", role);
}

std::string Parser::name_or_text(const std::string& what)
{
   const Token& token = peek();

   if (token.kind != Token::Kind::Name && token.kind != Token::Kind::Text)
   {
      refuse(message("expected ", what, ", got ", got(token)));
   }

   position_++;
   return token.text;
}

void Parser::expect_end(const std::string& what)
{
   if (!is_end())
   {
      refuse(message("unexpected ", json::repr(peek().text), " after the ", what));
   }
}

json::Value Parser::node_at(json::Object node, Position position)
{
   json::Value made(std::move(node));
   positions_[made.object()] = position;
   return made;
}

// Owners --------------------------------------------------------------------------------------------------------------

json::Object Parser::comment()
{
   const Token& token = next();
   json::Object node = {{kStatement, kComment}, {"text", token.text}};

   if (token.is_trailing)
   {
      node.set("trailing", true);
   }

   return node;
}

json::Value Parser::whole_file()
{
   json::Array items;

   while (!is_end())
   {
      if (peek().kind != Token::Kind::Comment)
      {
         items.add(owner());
         continue;
      }

      Position position = peek().position;
      json::Object node = comment();

      // An empty line after a comment keeps it apart from what follows.
      if (!node.contains("trailing") && !is_end() && peek().position.line > position.line + 1)
      {
         node.set("gap", true);
      }

      items.add(node_at(std::move(node), position));
   }

   return json::Object{{"schema", kTreeSchema}, {"owners", std::move(items)}};
}

json::Value Parser::owner()
{
   const Token& start = peek();
   std::string kinds = join(hooks::owner_kinds().names(), ", ");
   std::string kind = name(message("an owner kind (", kinds, ")"));

   if (!hooks::owner_kinds().contains(kind))
   {
      refuse(message("unknown owner kind ", json::repr(kind), " (", kinds, ")"), start);
   }

   const Token& own_name = peek();

   if (own_name.kind != Token::Kind::Text)
   {
      refuse("expected the owner's name as a string");
   }

   position_++;
   json::Object node = {{"owner", json::Object{{"kind", kind}, {"name", own_name.text}}}};
   json::Array handlers;
   expect("{");

   while (!is_symbol("}"))
   {
      if (is_end())
      {
         refuse("missing '}' at the end of the owner");
      }

      if (peek().kind == Token::Kind::Comment)
      {
         Position position = peek().position;
         handlers.add(node_at(comment(), position));
      }
      else
      {
         member(node, handlers);
      }
   }

   expect("}");
   node.set("handlers", std::move(handlers));
   return node_at(std::move(node), start.position);
}

void Parser::member(json::Object& owner, json::Array& handlers)
{
   const Token& start = peek();
   std::string word = name("on, point, sub, a phase, tags or announce");

   if (word == "tags")
   {
      owner.set("tags", tags(owner, start));
      return;
   }

   if (word == "announce")
   {
      expect(";");
      owner.set("announce", true);
      return;
   }

   if (word == "sub")
   {
      json::Object node = {{"sub", name("a sub name")}};
      node.set("body", block());
      handlers.add(node_at(std::move(node), start.position));
      return;
   }

   json::Object node = handler_head(word, start);

   if (is_word("when"))
   {
      position_++;
      node.set("when", expression());
   }

   node.set("body", block());
   handlers.add(node_at(std::move(node), start.position));
}

json::Value Parser::tags(const json::Object& owner, const Token& start)
{
   if (owner.contains("tags"))
   {
      refuse("tags are given twice", start);
   }

   expect("[");
   json::Array tags = {name_or_text("a tag")};

   while (is_symbol(","))
   {
      position_++;
      tags.add(name_or_text("a tag"));
   }

   expect("]");
   expect(";");
   return tags;
}

json::Object Parser::handler_head(const std::string& word, const Token& start)
{
   bool is_hook = word == "on";

   if (!is_hook && word != "point")
   {
      if (!contains(hooks::move_phases(), word))
      {
         refuse(message("unknown member ", json::repr(word), " (on, point, sub, ", join(hooks::move_phases(), ", "),
                        ", tags, announce)"),
                start);
      }

      return {{"phase", word}};
   }

   json::Object node = {{word, name(is_hook ? "a hook name" : "a point name")}};

   if (is_hook && is_word(hooks::kPerFoe))
   {
      position_++;
      node.set(hooks::kPerFoe, true);
   }

   return node;
}

json::Value Parser::block()
{
   expect("{");
   json::Array statements;

   while (!is_symbol("}"))
   {
      if (is_end())
      {
         refuse("missing '}' at the end of a block");
      }

      statements.add(statement());
   }

   expect("}");
   return statements;
}

// Statements ----------------------------------------------------------------------------------------------------------

json::Value Parser::statement()
{
   const Token& start = peek();

   if (start.kind == Token::Kind::Comment)
   {
      return node_at(comment(), start.position);
   }

   if (start.kind != Token::Kind::Name)
   {
      refuse("expected a statement, got " + json::repr(start.text));
   }

   using Reader = json::Value (Parser::*)();
   static constexpr std::pair<std::string_view, Reader> kReaders[] =
   {
      {"let", &Parser::let}, {"if", &Parser::if_statement}, {"chance", &Parser::chance}, {"repeat", &Parser::repeat},
      {"for", &Parser::loop}, {"ask", &Parser::ask},
   };

   for (const auto& [word, reader] : kReaders)
   {
      if (start.text == word)
      {
         return (this->*reader)();
      }
   }

   if (start.text == "call")
   {
      position_++;
      json::Object node = {{kStatement, "call"}, {"sub", name("a sub name")}};
      expect(";");
      return node_at(std::move(node), start.position);
   }

   if (start.text == "yield" || start.text == "stop" || start.text == "fail" || start.text == "return")
   {
      position_++;
      expect(";");
      return node_at({{kStatement, start.text}}, start.position);
   }

   const Token& after = peek(1);
   bool assigns = after.is_symbol("=") || after.is_symbol("+=") || after.is_symbol("-=") || after.is_symbol(".");
   return actions().contains(start.text) && !assigns ? action() : assignment();
}

json::Value Parser::let()
{
   Position start = next().position;
   json::Object node = {{kStatement, "let"}, {"name", name("a local name")}};
   expect("=");
   node.set("value", expression());
   expect(";");
   return node_at(std::move(node), start);
}

json::Value Parser::repeat()
{
   Position start = next().position;
   json::Object node = {{kStatement, "repeat"}, {"count", expression()}};

   if (!is_word("max"))
   {
      refuse("repeat needs `max N` (its bound)");
   }

   position_++;

   if (peek().kind != Token::Kind::Number)
   {
      refuse("repeat max takes a number");
   }

   node.set("max", number_written(next().text));
   node.set("body", block());
   return node_at(std::move(node), start);
}

json::Value Parser::loop()
{
   Position start = next().position;
   json::Object node = {{kStatement, "for"}, {"var", name("a loop variable")}};

   if (!is_word("in"))
   {
      refuse("expected `in`");
   }

   position_++;
   node.set("set", name(message("a battler set (", join(battler_sets(), ", "), ")")));
   expect("(");
   node.set("of", name("a subject"));
   expect(")");
   node.set("body", block());
   return node_at(std::move(node), start);
}

json::Value Parser::ask()
{
   Position start = next().position;
   json::Object node = {{kStatement, "ask"}};
   node.set("kind", name(message("a request kind (", join(ask_kinds(), ", "), ")")));
   node.set("who", name("a subject"));

   if (!is_word("into"))
   {
      refuse("expected `into NAME`");
   }

   position_++;
   node.set("into", name("a local name"));
   expect(";");
   return node_at(std::move(node), start);
}

json::Value Parser::if_statement()
{
   Position start = next().position;
   json::Object node = {{kStatement, "if"}, {"cond", expression()}};
   node.set("then", block());

   if (is_word("else"))
   {
      position_++;
      node.set("else", is_word("if") ? json::Value(json::Array{if_statement()}) : block());
   }

   return node_at(std::move(node), start);
}

json::Value Parser::chance()
{
   const Token& start = next();
   json::Value odds = expression();

   if (odds.object() == nullptr || odds.object()->text_or("op", "") != "/")
   {
      refuse("chance takes odds n/m", start);
   }

   const json::Array& sides = list_of(*odds.object(), "args");
   json::Object node = {{kStatement, "chance"}, {"n", sides[0]}, {"m", sides[1]}};
   node.set("body", block());

   if (is_word("else"))
   {
      position_++;
      node.set("else", block());
   }

   return node_at(std::move(node), start.position);
}

json::Value Parser::assignment()
{
   const Token& start = peek();
   json::Value target = atom();

   if (target.object() == nullptr || !(target.object()->contains("ref") || target.object()->contains("name")))
   {
      refuse("expected a statement", start);
   }

   const Token& sign = peek();

   if (!sign.is_symbol("=") && !sign.is_symbol("+=") && !sign.is_symbol("-="))
   {
      refuse(message("expected a statement (unknown word ", json::repr(start.text), ")"), start);
   }

   position_++;
   json::Object node = {{kStatement, "assign"}, {"target", std::move(target)}, {"op", sign.text}};
   node.set("value", expression());
   expect(";");
   return node_at(std::move(node), start.position);
}

json::Value Parser::action()
{
   const Token& start = next();
   json::Object node = {{kStatement, start.text}};
   const std::vector<ActionPart>& parts = actions().at(start.text).parts;

   for (const ActionPart& part : parts)
   {
      read_part(node, part, start.text, parts.back().choices);
   }

   expect(";");
   return node_at(std::move(node), start.position);
}

void Parser::read_part(json::Object& node, const ActionPart& part, const std::string& word,
                       const std::vector<std::string>& flags)
{
   using Kind = ActionPart::Kind;

   auto read_id = [&] { node.set(part.field, name_or_text("a name from " + part.list)); };
   auto is_flag = [&](const std::string& flag) { return is_word(flag); };

   switch (part.kind)
   {
   case Kind::Subject:
      node.set(part.field, name("a subject"));
      break;

   case Kind::Side:
      node.set(part.field, side(word));
      break;

   case Kind::Id:
      read_id();
      break;

   case Kind::OptionalId:
      if (!is_symbol(";"))
      {
         read_id();
      }
      break;

   case Kind::Expression:
      node.set(part.field, expression());
      break;

   case Kind::OptionalExpression:
      if (!is_symbol(";") && std::ranges::none_of(flags, is_flag))
      {
         node.set(part.field, expression());
      }
      break;

   case Kind::Expressions:
      node.set(part.field, expressions());
      break;

   case Kind::Flags:
      read_flags(node, part, word);
      break;

   case Kind::Mode:
      read_mode(node, part, word);
      break;

   case Kind::ValueAfterWord:
      if (is_word(part.word))
      {
         position_++;
         node.set(part.field, expression());
      }
      break;

   case Kind::SubjectAfterWord:
      if (is_word(part.word))
      {
         position_++;
         node.set(part.field, name("a subject"));
      }
      break;

   case Kind::IdAfterWord:
      if (is_word(part.word))
      {
         position_++;
         read_id();
      }
      break;
   }
}

std::string Parser::side(const std::string& word)
{
   if (!is_word("side"))
   {
      refuse(word + " takes side(subject)");
   }

   position_++;
   expect("(");
   std::string subject = name("a subject");
   expect(")");
   return subject;
}

json::Value Parser::expressions()
{
   json::Array values = {expression()};

   while (is_symbol(","))
   {
      position_++;
      values.add(expression());
   }

   return values;
}

void Parser::read_flags(json::Object& node, const ActionPart& part, const std::string& word)
{
   while (peek().kind == Token::Kind::Name && contains(part.choices, peek().text))
   {
      const std::string& flag = peek().text;

      if (node.contains(flag))
      {
         refuse(flag + " is given twice");
      }

      node.set(flag, true);
      position_++;
   }

   if (word == "lock" && is_word("no_pp"))
   {
      refuse("lock's no_pp is `free` now (the locked action pays no cost)");
   }
}

void Parser::read_mode(json::Object& node, const ActionPart& part, const std::string& word)
{
   if (peek().kind == Token::Kind::Name && contains(part.choices, peek().text))
   {
      node.set(part.field, next().text);
      return;
   }

   if (part.usual.empty())
   {
      refuse(message(word, " takes one of ", join(part.choices, ", ")));
   }

   node.set(part.field, part.usual);
}

// Expressions ---------------------------------------------------------------------------------------------------------

json::Value Parser::expression()
{
   Operators operators;
   json::Value node = binary(0, operators);

   // An operator's place is the end of its whole expression, as in the engine's tools.
   for (const json::Object* op : operators)
   {
      positions_[op] = peek().position;
   }

   return node;
}

json::Value Parser::operation(const std::string& op, json::Array operands, Operators& operators)
{
   json::Value node(json::Object{{"op", op}, {"args", std::move(operands)}});
   operators.push_back(node.object());
   return node;
}

json::Value Parser::binary(size_t level, Operators& operators)
{
   if (level == operator_levels().size())
   {
      return unary(operators);
   }

   json::Value node = binary(level + 1, operators);

   for (std::optional<std::string> op = operator_here(); op && contains(operator_levels()[level], *op);
        op = operator_here())
   {
      position_++;
      json::Value right = binary(level + 1, operators);
      node = operation(*op, {std::move(node), std::move(right)}, operators);
   }

   return node;
}

json::Value Parser::unary(Operators& operators)
{
   std::optional<std::string> op = operator_here();

   if (op != "-" && op != "not")
   {
      return atom();
   }

   position_++;
   json::Value inner = unary(operators);

   if (op == "-" && number_in(inner))
   {
      return negated(inner);
   }

   return operation(op == "-" ? "neg" : "not", {std::move(inner)}, operators);
}

std::optional<std::string> Parser::operator_here() const
{
   const Token& token = peek();
   bool is_operator = token.kind == Token::Kind::Symbol ||
      (token.kind == Token::Kind::Name && contains(word_operators(), token.text));
   return is_operator ? std::optional(token.text) : std::nullopt;
}

json::Value Parser::atom()
{
   const Token& start = peek();

   if (is_end())
   {
      refuse("expected a value, got the end");
   }

   position_++;

   switch (start.kind)
   {
   case Token::Kind::Number:
      return number_written(start.text);

   case Token::Kind::Decimal:
      return node_at({{"dec", normal_decimal(start.text)}}, start.position);

   case Token::Kind::Text:
      return node_at({{"name", start.text}}, start.position);

   case Token::Kind::Symbol:
      if (start.text == "(")
      {
         json::Value node = expression();
         close();
         return node;
      }
      break;

   case Token::Kind::Name:
      if (!contains(word_operators(), start.text))
      {
         return named(start);
      }
      break;

   default:
      break;
   }

   refuse("unexpected " + json::repr(start.text), start);
}

json::Value Parser::named(const Token& start)
{
   const std::string& name = start.text;

   if (name == "side" && is_symbol("("))
   {
      position_++;
      std::string subject = plain_word("a subject");
      close();

      if (!is_symbol("."))
      {
         refuse("side(...) needs a field (side(x).layers(c), ...)", start);
      }

      return chain("side", start, subject);
   }

   if (is_symbol("("))
   {
      return call(start);
   }

   if (is_symbol("."))
   {
      return chain(name, start, std::nullopt);
   }

   const char* key = contains(battlers(), name) ? "subject" : is_global_ref(name) ? "ref" : "name";
   return node_at({{key, name}}, start.position);
}

json::Value Parser::call(const Token& start)
{
   position_++;
   json::Array operands;

   if (!is_symbol(")"))
   {
      operands.add(expression());
   }

   while (is_symbol(","))
   {
      position_++;
      operands.add(expression());
   }

   close();
   return node_at({{"call", start.text}, {"args", std::move(operands)}}, start.position);
}

json::Value Parser::chain(const std::string& head, const Token& start, const std::optional<std::string>& of)
{
   std::string path = head;
   json::Object node = {{"ref", ""}};

   if (of)
   {
      node.set("of", *of);
   }

   if (!of && head == kInput && is_symbol(".") && peek(1).kind == Token::Kind::Number)
   {
      path += "." + peek(1).text;
      position_ += kFieldTokens;
   }

   while (is_symbol("."))
   {
      position_++;
      path += "." + plain_word("a field name");
   }

   if (is_symbol("("))
   {
      position_++;
      node.set("arg", ref_argument());

      if (is_symbol(","))
      {
         position_++;
         json::Value index = ref_argument();

         if (index.text() != nullptr)
         {
            refuse("a ref's second argument is an element number", tokens_[position_ - 1]);
         }

         node.set("index", std::move(index));
      }

      close();
   }

   node.set("ref", path);
   return node_at(std::move(node), start.position);
}

json::Value Parser::ref_argument()
{
   const Token& token = peek();
   bool is_name = token.kind == Token::Kind::Name || token.kind == Token::Kind::Text;

   if (!is_name && token.kind != Token::Kind::Number)
   {
      refuse("expected a name or a number, got " + json::repr(token.text));
   }

   position_++;
   return is_name ? json::Value(token.text) : number_written(token.text);
}

std::string Parser::plain_word(const std::string& what)
{
   const Token& token = peek();

   if (token.kind != Token::Kind::Name)
   {
      refuse(message("expected ", what, ", got ", json::repr(token.text)));
   }

   position_++;
   return token.text;
}

void Parser::close()
{
   if (!is_symbol(")"))
   {
      refuse("expected ), got " + (is_end() ? std::string("the end") : json::repr(peek().text)));
   }

   position_++;
}

} // namespace

ParsedLogic parse_logic(const std::string& text, const std::string& file)
{
   Parser parser(text, file);
   json::Value tree = parser.whole_file();
   return {.tree = std::move(tree), .positions = parser.take_positions()};
}

json::Value parse_tree(const std::string& text, const std::string& file)
{
   return parse_logic(text, file).tree;
}

json::Value parse_expression(const std::string& text)
{
   const std::string place = "expression";
   Parser parser(text, place);
   json::Value found = parser.expression();
   parser.expect_end(place);
   return found;
}

json::Value parse_statement(const std::string& text)
{
   const std::string place = "statement";
   Parser parser(text, place);
   json::Value found = parser.statement();
   parser.expect_end(place);
   return found;
}

} // namespace jasper::effects
