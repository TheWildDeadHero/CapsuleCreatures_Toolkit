/// @file
/// See text_fit.h.
#include "assets/tables/text_fit.h"

#include <algorithm>
#include <array>
#include <set>

#include "compilers/assets/asset_expansion.h"
#include "compilers/assets/table_text_compiler.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

/// Lines of a page when the box does not say.
constexpr int64_t kUsualLines = 2;

/// The lines of a text as its author broke them.
std::vector<std::string> authored_lines(const std::string& text)
{
   constexpr std::array<std::string_view, 4> kBreaks = {"\n", "{prompt}", "{page}", "{scroll}"};
   std::vector<std::string> lines(1);

   for (size_t i = 0; i < text.size();)
   {
      std::string_view rest = std::string_view(text).substr(i);
      auto found = std::ranges::find_if(kBreaks, [&](std::string_view mark) { return rest.starts_with(mark); });

      if (found != kBreaks.end())
      {
         lines.emplace_back();
         i += found->size();
      }
      else
      {
         lines.back() += text[i++];
      }
   }

   return lines;
}

std::vector<LineFit> measured(const std::string& text, const CodePage::Codes& codes, const CompiledFont& font,
                              const FieldText* field, int width)
{
   std::vector<table_texts::LineWidth> lines = table_texts::measure(codes, font, field);
   std::vector<std::string> texts = authored_lines(text);
   std::vector<LineFit> found;

   for (size_t i = 0; i < lines.size(); i++)
   {
      found.push_back({i + 1, lines[i].width, width, lines[i].is_open, texts.size() == lines.size() ? texts[i] : ""});
   }

   return found;
}

/// The characters of a text the font has no glyph for, as messages show them.
std::vector<std::string> without_glyph(const CodePage::Codes& codes, const CompiledFont& font, const CodePage& page)
{
   std::set<int> missing;
   std::ranges::copy_if(table_texts::glyphs_of(codes), std::inserter(missing, missing.end()),
                        [&](int code) { return !font.codes.contains(code); });
   std::vector<std::string> shown;
   std::ranges::transform(missing, std::back_inserter(shown), [&](int code)
   {
      std::string text = page.decode({code});
      return text.empty() ? CodePage::code_name(code) : text;
   });
   return shown;
}

} // namespace

TextFit TextFit::of(const GameWriting& writing, const Document& table, const text_tables::Row& row)
{
   std::string where = message(table.path().filename().string(), ": ", row.key);
   TextFit fit = {row.key};

   try
   {
      fit.codes = writing.encode(row.text, where);
   }
   catch (const DocumentError& e)
   {
      fit.error = e.what();
      return fit;
   }

   std::optional<text_tables::Box> box = text_tables::box(table);
   std::optional<std::string> name = row.font || !box ? row.font : box->font;
   std::optional<std::filesystem::path> path = text_tables::font_path(table, name);

   if (!box || !path)
   {
      return fit;
   }

   fit.font = path;
   std::shared_ptr<const CompiledFont> font;

   try
   {
      font = writing.font(*path);
   }
   catch (const DocumentError& e)
   {
      fit.error = message(where, ": ", e.what());
      return fit;
   }

   if (std::vector<std::string> missing = without_glyph(fit.codes, *font, writing.page()); !missing.empty())
   {
      fit.error = message(where, ": the font ", json::repr(*name), " has no glyph for ", join(missing, ", "));
      return fit;
   }

   fit.box_width = static_cast<int>(box->width);

   if (box->width <= 0)
   {
      return fit;
   }

   if (row.wrap == asset_expansion::kWrapAuto)
   {
      bool names_lines = table.data().child("box")->contains("lines");
      fit.codes = table_texts::wrap(fit.codes, *font, box->width, names_lines ? box->lines : kUsualLines);
   }
   else
   {
      fit.lines = measured(row.text, fit.codes, *font, writing.field(), fit.box_width);
   }

   return fit;
}

size_t TextFit::over() const
{
   return static_cast<size_t>(std::ranges::count_if(lines, &LineFit::is_over));
}

bool TextFit::is_fine() const
{
   return !error && over() == 0;
}

TableFit TableFit::of(const GameWriting& writing, const Document& table)
{
   TableFit all;

   for (const text_tables::Row& row : text_tables::rows(table))
   {
      TextFit fit = TextFit::of(writing, table, row);
      all.texts += fit.lines.empty() ? 0 : 1;
      all.over += fit.over();
      all.open += static_cast<size_t>(std::ranges::count_if(fit.lines, &LineFit::is_open));

      if (!fit.is_fine())
      {
         all.problems.push_back(std::move(fit));
      }
   }

   return all;
}

} // namespace jasper
