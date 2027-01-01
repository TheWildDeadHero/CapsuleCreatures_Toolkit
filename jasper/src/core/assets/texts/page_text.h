/// @file
/// Checks texts that are shown in 8 x 8 cells against their code page and their place.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "documents/document.h"
#include "game_text/code_page.h"

namespace jasper::page_text
{

/// Cells across the screen.
inline constexpr size_t kScreenColumns = 30;

/// What a message that is an error starts with.
inline constexpr const char* kError = "error:";

/// The codes of one line, nothing for each character the page lacks.
std::vector<std::optional<int>> cells(const CodePage& page, const std::string& line);

/// What is wrong with a text: characters the page lacks, lines too long, too many lines.
/// @param columns  cells a line has
/// @param rows     lines there are, or nothing when that doesn't matter
std::vector<std::string> check(const CodePage& page, const std::string& text, size_t columns = kScreenColumns,
                               std::optional<size_t> rows = {});

/// Sets a text asset's text; a new key makes a new asset. Belongs inside the manifest's edit().
void set_text(Document& manifest, const std::string& key, const std::string& text);

} // namespace jasper::page_text
