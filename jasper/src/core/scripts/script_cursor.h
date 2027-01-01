/// @file
/// Where the end of a script source is: its block, and the words of its statement so far.
#pragma once

#include <string>
#include <string_view>
#include <vector>

namespace jasper
{

struct ScriptCursor
{
   /// What the words around the place belong to.
   enum class Block
   {
      Top,
      Script,
      Route,
      MapScripts,
      Mart,
   };

   Block block = Block::Top;

   /// The statement's words and symbols, without the one being typed.
   std::vector<std::string> words;

   /// The word being typed.
   std::string partial;
   bool is_in_comment = false;

   /// Reads a source up to the cursor.
   explicit ScriptCursor(std::string_view text);
};

} // namespace jasper
