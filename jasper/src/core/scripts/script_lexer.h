/// @file
/// Splits script sources into tokens.
#pragma once

#include <cstdint>
#include <set>
#include <string>
#include <string_view>
#include <vector>

namespace jasper
{

/// A word, number, text or symbol of a script source.
struct ScriptToken
{
   enum class Kind
   {
      Text,
      Reference,
      Number,
      Name,
      Symbol,
      End,
   };

   Kind kind;
   std::string text;   ///< The source's characters; a text's without its quotes and escapes.
   int line;           ///< Where it starts, from 1.
   int column;         ///< In characters, from 1.
};

namespace script_lexer
{

/// A source's tokens, the end last. Throws ScriptError.
/// @param keywords  words that begin no reference
std::vector<ScriptToken> tokens(std::string_view source, const std::string& file,
                                const std::set<std::string>& keywords);

/// A number token's value. One no number type holds becomes the largest, which every check refuses.
int64_t value_of(const std::string& token);

} // namespace script_lexer

} // namespace jasper
