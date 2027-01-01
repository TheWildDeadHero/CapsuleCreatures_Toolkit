/// @file
/// See battle_texts.h.
#include "compilers/battles/battle_texts.h"

namespace jasper::battles
{

BattleTexts::BattleTexts(const CodePage& page, json::Object terms, text_format::Arguments field) :
   page_(page), terms_(std::move(terms)), field_(std::move(field)), known_(text_format::battle_placeholders())
{
   known_.insert(field_.begin(), field_.end());
}

const CodePage& BattleTexts::page() const
{
   return page_;
}

Codes BattleTexts::text(const json::Value& value, const std::string& where,
                        const std::vector<std::string>& placeholders) const
{
   TextMarkup markup;
   markup.placeholders = {placeholders.begin(), placeholders.end()};
   return page_.encode(value, where, markup);
}

Codes BattleTexts::term_text(const json::Value& value, const std::string& where,
                             const std::vector<std::string>& placeholders) const
{
   TextMarkup markup;
   markup.placeholders = {placeholders.begin(), placeholders.end()};
   markup.known = known_;
   markup.terms = terms_;

   for (const auto& [name, argument] : field_)
   {
      markup.placeholders.insert(name);
   }

   return page_.encode(value, where, markup);
}

} // namespace jasper::battles
