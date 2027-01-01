/// @file
/// Encodes a battle's texts with the game's code page, terms and field placeholders.
#pragma once

#include <string>
#include <vector>

#include "compilers/battles/checks.h"
#include "game_text/code_page.h"
#include "game_text/text_format.h"

namespace jasper::battles
{

class BattleTexts
{
public:
   /// @param terms  the words of each concept
   /// @param field  the game's own placeholders, which the printer fills in
   explicit BattleTexts(const CodePage& page, json::Object terms = {}, text_format::Arguments field = {});

   /// The game's code page.
   const CodePage& page() const;

   /// The codes of a text without terms.
   Codes text(const json::Value& value, const std::string& where,
              const std::vector<std::string>& placeholders = {}) const;

   /// The codes of a text that may name concepts, and some placeholders.
   Codes term_text(const json::Value& value, const std::string& where,
                   const std::vector<std::string>& placeholders = {}) const;

private:
   CodePage page_;
   json::Object terms_;
   text_format::Arguments field_;
   text_format::Arguments known_;
};

} // namespace jasper::battles
