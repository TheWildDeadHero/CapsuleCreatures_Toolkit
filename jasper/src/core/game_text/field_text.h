/// @file
/// How a game writes its field texts: its code page, and the placeholders and terms of its scripts manifest.
#pragma once

#include <map>
#include <filesystem>
#include <memory>
#include <optional>
#include <string>

#include "game_text/code_page.h"

namespace jasper
{

struct FieldText
{
   std::shared_ptr<const CodePage> page;
   text_format::Arguments placeholders;   ///< Each placeholder's argument.
   std::map<std::string, int> widths;     ///< The most cells each placeholder prints.
   json::Object terms = {};               ///< The texts of the game's terms.
   std::map<int, CodePage::Codes> term_codes = {};   ///< What placeholders for terms print, by argument.

   /// What a scripts manifest declares, or nothing when it declares no placeholders: braces then are characters. Only
   /// what texts need is checked, not what each placeholder refers to. Throws ManifestError.
   static std::optional<FieldText> of(const json::Object& manifest, std::shared_ptr<const CodePage> page);

   /// The same for a scripts manifest's file.
   static std::optional<FieldText> load(const std::filesystem::path& file, std::shared_ptr<const CodePage> page);

   /// A text's codes, with the end code; throws ManifestError.
   CodePage::Codes encode(const json::Value& value, const std::string& where) const;

   /// The most cells a text's codes print.
   int cells(const CodePage::Codes& codes) const;
};

/// The most characters a placeholder prints.
inline constexpr size_t kMaxPlaceholderCodes = 24;

/// The terms of a scripts manifest, checked; throws ManifestError.
json::Object terms_of(const json::Object& manifest);

/// The codes of a term's text, without the end code; throws ManifestError.
/// @param term   the term's name
/// @param form   "one" or "many"
CodePage::Codes codes_of_term(const json::Object& terms, const json::Value& term, const json::Value& form,
                              const CodePage& page, const std::string& where);

} // namespace jasper
