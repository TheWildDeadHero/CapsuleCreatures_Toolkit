/// @file
/// Reads one script source into its declarations (the engine's tools/script_compiler.py).
///
/// A part of a parsed script is an object with its kind ("k"), its place ("line", "col") and what its kind needs. The
/// kinds and fields are those of the engine's compiler, so both can be compared.
#pragma once

#include <cstdint>
#include <initializer_list>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "json/value.h"
#include "scripts/script_language.h"
#include "scripts/script_lexer.h"

namespace jasper
{

using ScriptNode = json::Object;

class ScriptParser
{
public:
   /// Splits a source; throws ScriptError.
   /// @param language  must outlive the parser
   ScriptParser(std::string_view source, const std::string& file, const ScriptLanguage& language);

   /// The declarations of the whole source; throws ScriptError.
   std::vector<ScriptNode> declarations();

private:
   using Words = std::vector<std::string>;

   /// Statements or declarations in braces.
   using Block = json::Array (ScriptParser::*)();

   /// A statement, or nothing when the next words are none of the function's.
   using Statement = std::optional<ScriptNode>;

   /// @name Tokens
   ///@{
   const ScriptToken& next() const;

   /// A later token; behind the last one is the last one.
   const ScriptToken& ahead(size_t distance) const;

   [[noreturn]] void refuse(const std::string& reason) const;
   [[noreturn]] void refuse(const std::string& reason, const ScriptToken& token) const;

   /// A token as messages show it.
   static std::string shown(const ScriptToken& token);

   const ScriptToken& take();

   /// Whether a word or symbol comes next.
   bool is_at(std::string_view text) const;

   /// Whether a name that is one of some words comes next.
   bool is_at_name(const Words& words) const;

   /// Takes a word or symbol, if it comes next.
   bool accept(std::string_view text);

   /// Takes a word or symbol that has to come next.
   void expect(std::string_view text);

   /// Takes a name that is no word of the language.
   std::string name(const std::string& what);
   int64_t number();

   /// Takes one of some words.
   std::string word(const Words& allowed);

   /// Takes one of some words, if one comes next.
   std::optional<std::string> optional_word(const Words& allowed);

   /// Takes one of some words, if one comes next; else null.
   json::Value word_or_null(const Words& allowed);

   /// A node at a token.
   static ScriptNode node(const char* kind, const ScriptToken& token,
                          std::initializer_list<json::Object::Entry> fields = {});

   /// Items separated by commas, at least one.
   template <typename Item>
   json::Array list(Item item)
   {
      json::Array items = {item()};

      while (accept(","))
      {
         items.add(item());
      }

      return items;
   }

   /// Names separated by commas, at least one.
   json::Array names(const std::string& what);

   /// Operands separated by commas until a closing symbol, which is taken; there may be none.
   json::Array operands_until(std::string_view close);
   ///@}

   /// @name Declarations
   ///@{
   ScriptNode declaration();
   ScriptNode variable(const ScriptToken& start);
   ScriptNode native(const ScriptToken& start);
   ScriptNode map_scripts(const ScriptToken& start);

   /// A named move route, shop list or route step. Their words are no keywords, so what follows tells them apart.
   Statement listed_declaration(const ScriptToken& start);
   json::Array declaration_block();

   /// A choice made when the game is built: "when [not] game(a, b)" or "when [not] glitch("id")", and what it holds.
   ScriptNode when(const ScriptToken& start, Block contents);
   std::string lifetime();

   /// The words of each step of a route in braces.
   json::Array route_steps();
   ///@}

   /// @name Operands
   ///@{
   /// Takes "word(name)".
   std::string reference(const std::string& word, const std::string& what);
   std::string variable_name();
   std::string flag_name();

   /// Takes "-> var(name)".
   json::Value result();

   /// Takes "-> var(name)", if it comes next.
   json::Value optional_result();

   /// Takes "-> var(name)", whose lack is an error at a statement's start.
   json::Value result(const std::string& statement, const ScriptToken& start);

   /// A value: a number, a constant, a variable, a query or a reference.
   ScriptNode operand();

   /// An operand that names something in parentheses.
   Statement called_operand(const ScriptToken& start);

   /// A map object: self, player, another word for one, or a value.
   ScriptNode object_operand();

   /// Whether a text starts at a token.
   bool is_text(size_t distance = 0) const;

   /// A text: quoted, a text asset or one of the game's buffers.
   ScriptNode text();

   /// Takes "self(A)".
   std::string self_switch();
   ///@}

   /// @name Conditions
   ///@{
   ScriptNode condition();
   ScriptNode and_condition();
   ScriptNode single_condition();

   /// Conditions joined by a symbol, from left to right.
   ScriptNode chain(const char* symbol, const char* kind, ScriptNode (ScriptParser::*part)());
   ///@}

   /// @name Statements (script_statements.cpp)
   ///@{
   json::Array block();
   ScriptNode statement();

   /// Ends a statement.
   ScriptNode ended(const char* kind, const ScriptToken& start, std::initializer_list<json::Object::Entry> fields = {});
   ScriptNode ended(ScriptNode node);

   Statement flow_statement(const ScriptToken& start);
   ScriptNode call(const ScriptToken& start);
   ScriptNode switch_statement(const ScriptToken& start);
   Statement variable_statement(const ScriptToken& start);
   Statement message_statement(const ScriptToken& start);
   ScriptNode shown_message(const ScriptToken& start);

   /// Takes the words that change how a message shows, as bits.
   int message_flags();
   Statement object_statement(const ScriptToken& start);
   ScriptNode route(const ScriptToken& start, const ScriptNode& object);
   std::set<std::string> route_flags();
   Statement place_statement(const ScriptToken& start);
   ScriptNode warp(const ScriptToken& start);

   /// Takes a warp transition, or gives the default one.
   std::string transition();
   Statement effect_statement(const ScriptToken& start);
   json::Array numbers(int count);
   ///@}

   /// @name Statements of the games (script_game_statements.cpp)
   ///@{
   Statement game_statement(const ScriptToken& start);

   /// Whether a word comes next and one of a kind's words after it.
   bool is_at_kind(std::string_view word, const std::string& kind) const;

   /// Whether a word is the first one of a kind's words.
   bool starts_kind(const std::string& kind, std::string_view word) const;

   /// Whether a word comes next and a value that ends the statement, or a number or variable, after it.
   bool is_at_value(std::string_view word, const Words& ends) const;

   Statement item_statement(const ScriptToken& start);

   /// An item: its name in quotes, or a value.
   ScriptNode item();
   Statement scene_statement(const ScriptToken& start);
   Statement world_statement(const ScriptToken& start);
   Statement plot(const ScriptToken& start);

   /// Flight points, the escape point and the field's actions.
   Statement travel(const ScriptToken& start);
   Statement creature_statement(const ScriptToken& start);
   Statement battle(const ScriptToken& start);
   ScriptNode battle_setup(const ScriptToken& start, const std::string& kind);
   ScriptNode party(const ScriptToken& start);
   ScriptNode encounter(const ScriptToken& start);

   /// Reads what an "encounter set" puts on a side.
   void encounter_side(ScriptNode& statement);
   ScriptNode dex(const ScriptToken& start);

   /// Takes the second word of a dex statement.
   std::string dex_part(const std::string& first, const Words& allowed, std::string_view separator);

   /// A name of the bestiary in quotes, or a value.
   ScriptNode dex_operand();

   /// Statements about what a battle manifest names.
   Statement named_statement(const ScriptToken& start);
   ScriptNode contact(const ScriptToken& start);

   /// A role of a record: its number, or its name; the other one is null.
   std::pair<json::Value, json::Value> role();
   ScriptNode combine(const ScriptToken& start);

   /// What goes into a combination: a party member, a storage slot or an item.
   ScriptNode combine_input();
   Statement role_statement(const ScriptToken& start);
   ///@}

   /// @name Statements of the field (script_field_statements.cpp)
   ///@{
   Statement port_statement(const ScriptToken& start);
   Statement object_field_statement(const ScriptToken& start);
   Statement metatile_statement(const ScriptToken& start);

   /// Takes a number of a range.
   /// @param what  what the message says before the range, such as "menu: delay must be"
   int64_t number_up_to(int64_t most, const std::string& what, std::string_view other = "");

   /// Takes two numbers that place a cell.
   json::Array cell_up_to(int64_t most, const std::string& what);

   /// Takes a reference to an asset of a kind.
   std::string asset(const std::string& what, const std::string& kind);
   ScriptNode fade(const ScriptToken& start);
   ScriptNode sound(const ScriptToken& start);
   ScriptNode prop(const ScriptToken& start);
   ScriptNode counter(const ScriptToken& start);
   ScriptNode stat(const ScriptToken& start);
   ScriptNode name_slot(const ScriptToken& start);
   ScriptNode menu(const ScriptToken& start);
   void menu_field(ScriptNode& menu, int64_t longest_delay);
   ///@}

   const ScriptLanguage& language_;
   std::string file_;
   std::vector<ScriptToken> tokens_;
   size_t at_ = 0;
};

} // namespace jasper
