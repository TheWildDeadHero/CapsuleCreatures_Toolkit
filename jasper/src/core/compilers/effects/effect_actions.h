/// @file
/// The statements of effect logic that do something, and its functions.
#pragma once

#include <string>
#include <string_view>
#include <vector>

#include "ordered_map.h"

namespace jasper::effects
{

/// A part of an action's statement.
struct ActionPart
{
   enum class Kind
   {
      Subject,
      Side,
      Id,                   ///< A name from a list.
      OptionalId,
      Expression,
      OptionalExpression,
      Expressions,          ///< Several with commas between them.
      Flags,                ///< Any of some words.
      Mode,                 ///< One of some words.
      ValueAfterWord,
      SubjectAfterWord,
      IdAfterWord,
   };

   std::string field;                       ///< The key the tree keeps it under.
   Kind kind;
   std::string list = {};                   ///< The list its name is from.
   std::string word = {};                   ///< The word before it.
   std::vector<std::string> choices = {};   ///< The words it takes.
   std::string usual = {};                  ///< The word it has when none is given; empty when one must be.
};

/// An action.
struct ActionSpec
{
   std::string name;
   std::vector<ActionPart> parts;
   std::string op;                       ///< The engine's instruction; empty for the ones put together by hand.
   int events;                           ///< Most messages and pictures it makes itself.
   std::vector<std::string> triggers;    ///< The hooks that run because of it; "own:LIST:HOOK" for a condition's own.

   /// The part that says whom it is about, or null.
   const ActionPart* subject() const;

   /// The part that is a name from a list, or null.
   const ActionPart* id() const;
};

/// How many operands a function takes.
struct Arity
{
   int least;
   int most;
};

/// What asking the player costs in events.
inline constexpr int kAskEvents = 1;

/// @name Words an action or a statement chooses from, in the engine's order
///@{
const std::vector<std::string>& modify_modes();
const std::vector<std::string>& switch_modes();
const std::vector<std::string>& ask_kinds();
const std::vector<std::string>& inherit_kinds();
const std::vector<std::string>& encounter_kinds();
///@}

const OrderedMap<Arity>& functions();

/// The functions that draw a random number.
bool draws(std::string_view function);

/// The words of the language itself.
const std::vector<std::string>& statement_words();

/// Whether a word is one of them.
bool is_statement_word(std::string_view word);

const OrderedMap<ActionSpec>& actions();

} // namespace jasper::effects
