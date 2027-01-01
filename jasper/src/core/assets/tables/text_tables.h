/// @file
/// The texts of a text table (capsule.texts/1). Changes belong inside the table's edit(); one the compiler refuses is
/// refused with its words.
#pragma once

#include <filesystem>
#include <optional>
#include <string>
#include <vector>

#include "documents/document.h"

namespace jasper::text_tables
{

/// A text of a table.
struct Row
{
   std::string key;
   std::string text;                    ///< With markup.
   std::string wrap;                    ///< Its wrap mode.
   std::optional<std::string> font;     ///< Its font's name, or nothing for the box's.
   bool is_explicit;                    ///< Whether the entry names its wrap mode or font itself.
};

/// A table's box, which its texts must fit.
struct Box
{
   std::optional<std::string> font;     ///< The font's name.
   int64_t width = 0;                   ///< Pixels in a line (0: not given).
   int64_t lines = 0;                   ///< Lines in a page (0: the usual number).

   bool operator==(const Box&) const = default;
};

/// Keys the other tables of a build have.
using TakenKeys = std::vector<std::string>;

/// The wrap modes.
extern const std::vector<std::string> kWrapModes;

/// The texts, in the table's order.
std::vector<Row> rows(const Document& table);

/// A text by its key; throws DocumentError when there is none.
Row row(const Document& table, const std::string& key);

/// The names of the table's fonts.
std::vector<std::string> fonts(const Document& table);

/// The table's box, or nothing.
std::optional<Box> box(const Document& table);

/// The file of one of the table's fonts, or nothing.
std::optional<std::filesystem::path> font_path(const Document& table, const std::optional<std::string>& name);

void set_text(Document& table, const std::string& key, const std::string& text);
void set_wrap(Document& table, const std::string& key, const std::string& wrap);

/// @param font  the font's name, or nothing for the box's
void set_font(Document& table, const std::string& key, const std::optional<std::string>& font);

/// Adds an empty text.
void add(Document& table, const std::string& key, const TakenKeys& taken);
void remove(Document& table, const std::string& key);

/// Gives a text another key; it keeps its place.
void rename(Document& table, const std::string& old, const std::string& key, const TakenKeys& taken);

/// Changes the box; what is nothing is left out, and a box of nothing is no box.
void set_box(Document& table, const std::optional<std::string>& font, std::optional<int64_t> width,
             std::optional<int64_t> lines);

/// @param language  the language (empty: every language)
void set_language(Document& table, const std::string& language);

} // namespace jasper::text_tables
