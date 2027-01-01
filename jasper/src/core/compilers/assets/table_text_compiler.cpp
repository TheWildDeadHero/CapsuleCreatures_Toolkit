/// @file
/// See table_text_compiler.h.
#include "compilers/assets/table_text_compiler.h"

#include <algorithm>
#include <cstdint>
#include <limits>

#include "compilers/assets/font_compiler.h"
#include "json/json_text.h"

namespace jasper::table_texts
{

namespace
{

constexpr int kDefaultLines = 2;

/// Where no space is.
constexpr ptrdiff_t kNowhere = -1;

/// Throws when the font lacks a character of a text.
void check_glyphs(const CodePage::Codes& codes, const CompiledFont& font, const std::string& name,
                  const CodePage& page, const std::string& where)
{
   std::set<int> missing;

   for (int code : glyphs_of(codes))
   {
      if (!font.codes.contains(code))
      {
         missing.insert(code);
      }
   }

   if (missing.empty())
   {
      return;
   }

   std::vector<std::string> shown;

   for (int code : missing)
   {
      std::string text = page.decode({code});
      shown.push_back(text.empty() ? CodePage::code_name(code) : text);
   }

   throw ManifestError(message(where, ": the font ", json::repr(name), " has no glyph for ", join(shown, ", ")));
}

/// A number of a table's box. The engine's tools take what Python's int() does.
int64_t box_number(const json::Object& box, const char* key, int missing, const std::string& where)
{
   json::Value value = box.get(key, missing);

   if (value.integer() != nullptr)
   {
      return *value.integer();
   }

   if (value.flag() != nullptr)
   {
      return *value.flag() ? 1 : 0;
   }

   if (value.decimal() != nullptr)
   {
      constexpr double kMost = std::numeric_limits<int32_t>::max();
      return static_cast<int64_t>(std::clamp(*value.decimal(), -kMost, kMost));
   }

   constexpr int kDecimal = 10;
   auto number = value.text() != nullptr ? whole_number(*value.text(), kDecimal) : std::nullopt;

   if (!number)
   {
      throw ManifestError(message(where, ": box ", key, " must be a number, got ", json::repr(value)));
   }

   return *number;
}

/// Notes the lines of a text with its own line breaks that are too wide.
void check_width(const CodePage::Codes& codes, const TableText& text, const CompiledFont& font, const FieldText* field,
                 int64_t width, FitReport& fit)
{
   std::vector<LineWidth> lines = measure(codes, font, field);
   fit.checked++;

   for (size_t n = 0; n < lines.size(); n++)
   {
      fit.with_placeholders += lines[n].is_open ? 1 : 0;

      if (lines[n].width <= width)
      {
         continue;
      }

      fit.over++;

      if (fit.lines.size() < FitReport::kMaxListed)
      {
         fit.lines.push_back({text.key, n + 1, lines[n].width, static_cast<int>(width), lines[n].is_open});
      }
   }
}

} // namespace

std::vector<EncodedText> compile(const std::vector<TableText>& texts, const Writing& writing, FitReport& fit,
                                 FilesRead* files)
{
   std::map<std::filesystem::path, CompiledFont> read;
   std::vector<EncodedText> compiled;

   for (const TableText& text : texts)
   {
      std::string where = message(text.table->file, ": ", text.key);
      CodePage::Codes codes = encode(text.text, where, writing);

      if (text.table->box && text.font)
      {
         const std::filesystem::path& path = text.table->fonts.at(*text.font);
         auto font = read.find(path);

         if (font == read.end())
         {
            CompiledFont made = asset_input::at(where, [&] { return fonts::compile(path, *writing.page); });
            font = read.emplace(path, std::move(made)).first;

            if (files != nullptr)
            {
               files->insert(path);
            }
         }

         check_glyphs(codes, font->second, *text.font, *writing.page, where);
         int64_t width = box_number(*text.table->box, "width", 0, where);

         if (width > 0 && text.is_wrapped)
         {
            codes = wrap(std::move(codes), font->second, width,
                         box_number(*text.table->box, "lines", kDefaultLines, where));
         }
         else if (width > 0)
         {
            check_width(codes, text, font->second, writing.field ? &*writing.field : nullptr, width, fit);
         }
      }

      compiled.emplace_back(text.key, std::move(codes));
   }

   return compiled;
}

CodePage::Codes encode(const json::Value& text, const std::string& where, const Writing& writing)
{
   return writing.field ? writing.field->encode(text, where) : writing.page->encode(text, where, std::nullopt);
}

std::vector<LineWidth> measure(const CodePage::Codes& codes, const CompiledFont& font, const FieldText* field)
{
   static const int kScroll = text_format::control_codes().at("scroll").code;
   std::vector<LineWidth> lines;
   LineWidth line;

   for (size_t i = 0; i < codes.size() && codes[i] != text_format::kEnd; i += text_format::length_at(codes, i))
   {
      int code = codes[i];
      bool has_next = i + 1 < codes.size();
      bool is_scroll = code == text_format::kControl && has_next && codes[i + 1] == kScroll;

      if (code == text_format::kNewline || code == text_format::kPageBreak || code == text_format::kPrompt || is_scroll)
      {
         lines.push_back(line);
         line = {};
      }
      else if (code == text_format::kPlaceholder && has_next)
      {
         if (field == nullptr || !field->term_codes.contains(codes[i + 1]))
         {
            line.is_open = true;
            continue;
         }

         for (int glyph : field->term_codes.at(codes[i + 1]))
         {
            line.width += font.advance(glyph);
         }
      }
      else if (code != text_format::kControl)
      {
         line.width += font.advance(code);
      }
   }

   lines.push_back(line);
   return lines;
}

CodePage::Codes wrap(CodePage::Codes codes, const CompiledFont& font, int64_t width, int64_t lines)
{
   int64_t line_width = 0;
   int64_t line = 1;
   ptrdiff_t last_space = kNowhere;
   size_t i = 0;

   while (i < codes.size() && codes[i] != text_format::kEnd)
   {
      int code = codes[i];

      if (code == text_format::kNewline || code == text_format::kPageBreak)
      {
         line_width = 0;
         last_space = kNowhere;
         line = code == text_format::kPageBreak ? 1 : line + 1;
         i++;
         continue;
      }

      if (code == text_format::kControl || code == text_format::kPlaceholder)
      {
         i += text_format::length_at(codes, i);
         continue;
      }

      last_space = code == text_format::kSpace ? static_cast<ptrdiff_t>(i) : last_space;
      line_width += font.advance(code);

      if (line_width > width && last_space != kNowhere)
      {
         // The line ends at its last space, and what follows is measured again.
         bool is_full = ++line > lines;
         i = static_cast<size_t>(last_space);
         codes[i] = is_full ? text_format::kPageBreak : text_format::kNewline;
         line = is_full ? 1 : line;
         line_width = 0;
         last_space = kNowhere;
      }

      i++;
   }

   return codes;
}

std::vector<int> glyphs_of(const CodePage::Codes& codes)
{
   std::vector<int> glyphs;

   for (size_t i = 0; i < codes.size() && codes[i] != text_format::kEnd; i += text_format::length_at(codes, i))
   {
      if (codes[i] <= text_format::kMaxGlyphCode)
      {
         glyphs.push_back(codes[i]);
      }
   }

   return glyphs;
}

} // namespace jasper::table_texts
