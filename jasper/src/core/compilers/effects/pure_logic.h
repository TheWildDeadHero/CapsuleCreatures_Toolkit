/// @file
/// Point handlers as functions that only compute: the battle's calculations call them in the middle of a formula.
#pragma once

#include <cstdint>
#include <functional>
#include <optional>
#include <string>
#include <vector>

#include "compilers/effects/effect_numbers.h"

namespace jasper::effects
{

/// A value of a function.
struct PureValue
{
   enum class Kind
   {
      Number,
      Local,
      Given,        ///< The value the function changes.
      Read,         ///< A reading of the battle.
      Ask,          ///< A question about the battle.
      Operation,
      Call,
   };

   Kind kind;
   Wide number = 0;
   std::string name = {};                  ///< A local, an operator or a function.
   int index = 0;                          ///< The number of a reading or question.
   int subject = 0;
   int argument = 0;
   std::vector<PureValue> values = {};     ///< Operands.
};

/// A statement of a function.
struct PureStatement
{
   enum class Kind
   {
      Set,
      If,
      Modify,
      Return,
   };

   Kind kind;
   PureValue value = {.kind = PureValue::Kind::Number};   ///< What is set, asked or modified with.
   std::string name = {};                                 ///< The local that is set.
   bool declares = false;
   int mode = 0;                                          ///< A place in modify_modes().
   std::vector<PureStatement> then = {};
   std::vector<PureStatement> other = {};
};

/// A reading of a battle.
/// @param asks  whether it is a question
using PureReader = std::function<int64_t(bool asks, int index, int subject, int argument)>;

struct PureHandler
{
   std::optional<PureValue> when;
   std::vector<PureStatement> body;

   /// Whether it reads something, by its place in ref_names().
   bool reads(int index) const;

   /// What the function makes of a value.
   int64_t run(int64_t value, const PureReader& read) const;
};

} // namespace jasper::effects
