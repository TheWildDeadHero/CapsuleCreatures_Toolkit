/// @file
/// See font_sheet.h.
#include "compilers/font_sheet.h"

#include <algorithm>
#include <optional>

#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"

namespace jasper
{

namespace
{

/// The glyph as the file has it: narrower than its cell, and one column in.
constexpr size_t kGlyphWidth = 5;
constexpr size_t kGlyphColumn = 1;
constexpr size_t kFewestRows = 7;

constexpr char kInk = '#';
constexpr char kBlank = '.';
constexpr char kComment = '#';

constexpr int kHexBase = 16;
constexpr int64_t kLastCodePoint = 0x10FFFF;
constexpr char kSeparator = '+';
constexpr std::string_view kWhite = " \t\r\f\v";

[[noreturn]] void fail(const std::filesystem::path& file, size_t line, const std::string& problem)
{
   throw ManifestError(message(file.string(), ":", line, ": error: ", problem));
}

/// The parts of a line between blanks.
std::vector<std::string> words_of(const std::string& line)
{
   std::vector<std::string> words;

   for (size_t start = line.find_first_not_of(kWhite); start != std::string::npos;)
   {
      size_t end = std::min(line.find_first_of(kWhite, start), line.size());
      words.push_back(line.substr(start, end - start));
      start = line.find_first_not_of(kWhite, end);
   }

   return words;
}

/// The character a line's first word names: "0x41", "U+0041" or code points joined by "+".
std::optional<std::string> character_of(std::string_view word)
{
   constexpr size_t kPrefix = 2;
   std::string character;

   while (!word.empty())
   {
      std::string prefix = to_text(word.substr(0, kPrefix));

      if (prefix != "0x" && prefix != "0X" && prefix != "U+" && prefix != "u+")
      {
         return std::nullopt;
      }

      word.remove_prefix(kPrefix);
      size_t end = std::min(word.find(kSeparator), word.size());
      std::optional<int64_t> point = whole_number(word.substr(0, end), kHexBase);

      if (!point || *point < 0 || *point > kLastCodePoint)
      {
         return std::nullopt;
      }

      append_utf8(character, static_cast<uint32_t>(*point));
      word.remove_prefix(std::min(end + 1, word.size()));
   }

   return character;
}

/// A character in a message: itself when it is plain, else its code points.
std::string label_of(const std::string& character)
{
   constexpr char kFirstShown = ' ';
   constexpr char kLastShown = '~';

   if (character == "\\")
   {
      return "backslash";
   }

   bool is_plain = character.size() == 1 && character.front() >= kFirstShown && character.front() <= kLastShown;
   return is_plain ? character : code_point_names(character);
}

} // namespace

FontSheet FontSheet::read(const std::filesystem::path& file)
{
   FontSheet font;
   std::vector<std::string> lines = lines_of(read_text_file(file));

   for (size_t i = 0; i < lines.size(); i++)
   {
      std::vector<std::string> words = words_of(lines[i]);
      size_t number = i + 1;

      if (words.empty() || words.front().front() == kComment)
      {
         continue;
      }

      std::optional<std::string> character = character_of(words.front());

      if (!character)
      {
         fail(file, number, message("expected a code point (0x41 or U+0041), got ", json::repr(words.front())));
      }

      std::string label = label_of(*character);

      if (font.glyphs_.contains(*character))
      {
         fail(file, number, message("character ", label, " is defined twice"));
      }

      Rows rows(words.begin() + 1, words.end());

      if (rows.size() < kFewestRows || rows.size() > kCell)
      {
         fail(file, number, message("glyph ", label, " has ", rows.size(), " rows, expected ", kFewestRows, "-",
                                    kCell));
      }

      for (const std::string& row : rows)
      {
         if (row.size() != kGlyphWidth || row.find_first_not_of({kInk, kBlank}) != std::string::npos)
         {
            fail(file, number, message("glyph ", label, ": row ", json::repr(row), " must be ", kGlyphWidth,
                                       " of '.' or '#'"));
         }
      }

      font.order_.push_back(*character);
      font.glyphs_.emplace(*character, std::move(rows));
   }

   return font;
}

void FontSheet::merge(const FontSheet& more, const std::filesystem::path& file)
{
   std::vector<std::string> twice;

   for (const std::string& character : more.order_)
   {
      if (glyphs_.contains(character))
      {
         twice.push_back(label_of(character));
      }
   }

   if (!twice.empty())
   {
      throw ManifestError(message(file.filename().string(), " defines characters the font already has: ",
                                  join(twice, ", ")));
   }

   fill_up(more);
}

void FontSheet::fill_up(const FontSheet& more)
{
   for (const std::string& character : more.order_)
   {
      if (glyphs_.emplace(character, more.glyphs_.at(character)).second)
      {
         order_.push_back(character);
      }
   }
}

void FontSheet::check(const CodePage& page) const
{
   std::vector<std::string> missing;

   for (const auto& [code, character] : page.characters())
   {
      if (!glyphs_.contains(character))
      {
         missing.push_back(message(CodePage::code_name(code), " (", label_of(character), ")"));
      }
   }

   if (!missing.empty())
   {
      throw ManifestError(message("missing glyphs for code page ", json::repr(page.id()), ": ", join(missing, ", ")));
   }
}

std::map<int, FontSheet::Cell> FontSheet::cells(const CodePage& page) const
{
   std::map<int, Cell> cells;

   for (const auto& [code, character] : page.characters())
   {
      auto found = glyphs_.find(character);

      if (found == glyphs_.end())
      {
         continue;
      }

      const Rows& rows = found->second;
      Cell cell = {};

      for (size_t y = 0; y < rows.size(); y++)
      {
         for (size_t x = 0; x < kGlyphWidth; x++)
         {
            cell[y][x + kGlyphColumn] = rows[y][x] == kInk ? Pixel::Ink : Pixel::Empty;
         }
      }

      // Ink casts a shadow one pixel down and right, on empty pixels only.
      for (size_t y = 0; y + 1 < kCell; y++)
      {
         for (size_t x = 0; x + 1 < kCell; x++)
         {
            if (cell[y][x] == Pixel::Ink && cell[y + 1][x + 1] == Pixel::Empty)
            {
               cell[y + 1][x + 1] = Pixel::Shadow;
            }
         }
      }

      cells.emplace(code, cell);
   }

   return cells;
}

} // namespace jasper
