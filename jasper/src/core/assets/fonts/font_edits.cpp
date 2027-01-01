/// @file
/// See font_edits.h.
#include "assets/fonts/font_edits.h"

#include <algorithm>
#include <limits>

#include "compilers/assets/font_compiler.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::font_edits
{

namespace
{

constexpr const char* kGlyphs = "glyphs";
constexpr const char* kRows = "rows";
constexpr const char* kWidth = "width";
constexpr const char* kCell = "cell";
constexpr char kBlank = fonts::kPixelDigits.front();

std::vector<std::string> rows_of(const json::Object& glyph)
{
   std::vector<std::string> rows;

   if (const json::Array* given = glyph.array(kRows))
   {
      std::ranges::transform(*given, std::back_inserter(rows), json::words);
   }

   return rows;
}

const json::Object& glyphs_of(const Document& font)
{
   static const json::Object kNone;
   const json::Object* glyphs = font.data().child(kGlyphs);
   return glyphs != nullptr ? *glyphs : kNone;
}

/// A glyph for changing it; throws DocumentError when the font lacks it.
json::Object& edit_glyph(Document& font, const std::string& key)
{
   json::Object* glyphs = font.edit_data().edit_child(kGlyphs);
   json::Object* glyph = glyphs != nullptr ? glyphs->edit_child(key) : nullptr;

   if (glyph == nullptr)
   {
      throw DocumentError(message("the font has no glyph ", json::repr(key)));
   }

   return *glyph;
}

void check_metric(int value, const std::string& what)
{
   if (value < 0 || value > fonts::kMaxMetric)
   {
      throw DocumentError(message(what, " is 0-", fonts::kMaxMetric));
   }
}

bool is_pixel_row(const std::string& row, int width)
{
   return row.size() == static_cast<size_t>(width) && row.find_first_not_of(fonts::kPixelDigits) == std::string::npos;
}

} // namespace

CompiledFont compile(const Document& font, const CodePage& page)
{
   try
   {
      return fonts::compile(json::Value(font.data()), font.path().filename().string(), page);
   }
   catch (const ManifestError& e)
   {
      throw DocumentError(e.what());
   }
}

std::optional<std::string> problem(const Document& font, const CodePage& page)
{
   try
   {
      compile(font, page);
      return std::nullopt;
   }
   catch (const DocumentError& e)
   {
      return e.what();
   }
}

CellSize cell(const Document& font)
{
   constexpr size_t kSides = 2;
   const json::Array* size = font.data().array(kCell);

   if (size == nullptr || size->size() < kSides || (*size)[0].integer() == nullptr || (*size)[1].integer() == nullptr)
   {
      return {};
   }

   return {static_cast<int>(*(*size)[0].integer()), static_cast<int>(*(*size)[1].integer())};
}

std::vector<Glyph> glyphs(const Document& font, const CodePage& page)
{
   std::vector<Glyph> found;

   for (const std::string& key : glyphs_of(font).keys())
   {
      found.push_back(glyph(font, key, page));
   }

   std::ranges::stable_sort(found, {}, [](const Glyph& entry)
   {
      return entry.code.value_or(std::numeric_limits<int>::max());
   });
   return found;
}

Glyph glyph(const Document& font, const std::string& key, const CodePage& page)
{
   const json::Object* glyph = glyphs_of(font).child(key);
   int width = cell(font).w;
   return {key, fonts::code_of(key, page),
           glyph != nullptr ? static_cast<int>(glyph->integer(kWidth, width)) : width,
           glyph != nullptr ? rows_of(*glyph) : std::vector<std::string>()};
}

std::vector<std::string> missing_characters(const Document& font, const CodePage& page)
{
   std::vector<std::string> found;

   for (const auto& [code, character] : page.characters())
   {
      if (!glyphs_of(font).contains(character))
      {
         found.push_back(character);
      }
   }

   return found;
}

int glyph_height(const Document& font)
{
   return static_cast<int>(font.data().integer(kGlyphHeight, 0));
}

int drawn_rows(const Document& font)
{
   int height = cell(font).h;
   int drawn = glyph_height(font);
   return drawn > 0 && drawn < height ? drawn : height;
}

void set_width(Document& font, const std::string& key, int width)
{
   check_metric(width, "a width");
   edit_glyph(font, key).set(kWidth, width);
}

void set_rows(Document& font, const std::string& key, const std::vector<std::string>& rows)
{
   CellSize size = cell(font);

   if (rows.size() != static_cast<size_t>(size.h) || !std::ranges::all_of(rows, [&](const std::string& row)
   {
      return is_pixel_row(row, size.w);
   }))
   {
      throw DocumentError(message("a glyph is ", size.h, " rows of ", size.w, " pixel digits"));
   }

   edit_glyph(font, key).set(kRows, json::Array::of(rows));
}

void set_pixel(Document& font, const std::string& key, int x, int y, int value)
{
   CellSize size = cell(font);

   if (x < 0 || x >= size.w || y < 0 || y >= size.h)
   {
      throw DocumentError(message("(", x, ", ", y, ") is off the ", size.w, "x", size.h, " cell"));
   }

   if (value < 0 || value >= static_cast<int>(fonts::kPixelDigits.size()))
   {
      std::vector<std::string> digits;
      std::ranges::transform(fonts::kPixelDigits, std::back_inserter(digits), [](char c) { return std::string(1, c); });
      throw DocumentError(message("a pixel is one of ", join(digits, ", ")));
   }

   json::Object& glyph = edit_glyph(font, key);
   std::vector<std::string> rows = rows_of(glyph);
   rows.at(static_cast<size_t>(y)).at(static_cast<size_t>(x)) = fonts::kPixelDigits[static_cast<size_t>(value)];
   glyph.set(kRows, json::Array::of(rows));
}

void add_glyph(Document& font, const std::string& key, std::optional<int> width)
{
   if (key.empty())
   {
      throw DocumentError("a glyph is keyed by its character or #name");
   }

   if (glyphs_of(font).contains(key))
   {
      throw DocumentError(message("the font has a glyph ", json::repr(key), " already"));
   }

   CellSize size = cell(font);
   check_metric(width.value_or(size.w), "a width");
   std::string blank(static_cast<size_t>(size.w), kBlank);
   json::Object glyph = {{kWidth, width.value_or(size.w)},
                         {kRows, json::Array::repeat(blank, static_cast<size_t>(size.h))}};
   font.edit_data().child_or_new(kGlyphs).set(key, glyph);
}

void remove_glyph(Document& font, const std::string& key)
{
   edit_glyph(font, key);
   font.edit_data().edit_child(kGlyphs)->remove(key);
}

void set_metric(Document& font, const std::string& name, int value)
{
   if (name == kLineHeight || name == kLetterSpacing)
   {
      check_metric(value, name);
      font.edit_data().set(name, value);
      return;
   }

   if (name != kGlyphHeight)
   {
      throw DocumentError(message(json::repr(name), " is not a font metric (", kLineHeight, ", ", kLetterSpacing, ", ",
                                  kGlyphHeight, ")"));
   }

   int height = cell(font).h;

   if (value < 0 || value > height)
   {
      throw DocumentError(message("glyph_height is 0-", height, " (0: the whole cell)"));
   }

   if (value == 0)
   {
      font.edit_data().remove(name);
   }
   else
   {
      font.edit_data().set(name, value);
   }
}

void set_cell(Document& font, int w, int h)
{
   if (w <= 0 || w > fonts::kMaxCell || h <= 0 || h > fonts::kMaxCell || w % fonts::kCellWidthStep != 0)
   {
      throw DocumentError(message("a cell is 1-", fonts::kMaxCell, " pixels each way, its width a multiple of ",
                                  fonts::kCellWidthStep));
   }

   auto columns = static_cast<size_t>(w);

   for (const std::string& key : glyphs_of(font).keys())
   {
      if (glyphs_of(font).child(key) == nullptr)
      {
         continue;
      }

      json::Object& glyph = edit_glyph(font, key);
      std::vector<std::string> rows = rows_of(glyph);
      std::ranges::for_each(rows, [&](std::string& row) { row.resize(columns, kBlank); });
      rows.resize(static_cast<size_t>(h), std::string(columns, kBlank));
      glyph.set(kRows, json::Array::of(rows));
   }

   font.edit_data().set(kCell, json::Array{w, h});

   if (glyph_height(font) > h)
   {
      font.edit_data().set(kGlyphHeight, h);
   }
}

} // namespace jasper::font_edits
