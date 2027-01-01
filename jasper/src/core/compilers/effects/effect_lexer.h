/// @file
/// Splits effect logic into words.
#pragma once

#include <string>
#include <vector>

#include "compilers/effects/effect_error.h"

namespace jasper::effects
{

struct Token
{
   enum class Kind
   {
      Comment,
      Text,      ///< In quotes; `text` has it without them.
      Decimal,
      Number,
      Name,
      Symbol,
      End,
   };

   Kind kind;
   std::string text;
   Position position;
   bool is_trailing = false;   ///< For a comment: whether it stands behind something on its line.

   bool is_symbol(std::string_view symbol) const;
   bool is_word(std::string_view word) const;
};

/// Splits a source; throws EffectError. The last token is an End.
std::vector<Token> tokens_of(const std::string& text, const std::string& file);

} // namespace jasper::effects
