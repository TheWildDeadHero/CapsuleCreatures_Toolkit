/// @file
/// Every text of a game that the build writes in the codes of its code page.
#pragma once

#include <filesystem>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "game_text/code_page.h"
#include "json/value.h"
#include "scripts/script_language.h"

namespace jasper::game_texts
{

struct Use
{
   std::string where;
   std::string text;
   bool has_markup = false;   ///< Whether braces hold placeholders and terms.
};

/// The texts of the files a project names: text assets, the battle data's names, messages and terms, the names of
/// locations, and the texts in scripts. A file that cannot be read is left out: its own page tells what is wrong.
/// @param language  the engine's script language, or nothing: then without the scripts' texts
std::vector<Use> of_project(const json::Object& project, const std::filesystem::path& manifest,
                            const std::optional<ScriptLanguage>& language);

/// The characters that texts use and a page lacks, in order of first use, each with where it is used.
using Missing = std::vector<std::pair<std::string, std::vector<std::string>>>;

Missing missing(const std::vector<Use>& uses, const CodePage& page);

} // namespace jasper::game_texts
