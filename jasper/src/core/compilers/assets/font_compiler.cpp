/// @file
/// See font_compiler.h.
#include "compilers/assets/font_compiler.h"

#include <algorithm>

#include "compilers/assets/asset_input.h"
#include "json/json_text.h"

namespace jasper::fonts
{

namespace
{

constexpr int kPixelBits = 2;
constexpr size_t kPair = 2;

const std::set<std::string> kKeys = {"schema",         "name",         "cell",   "line_height",
                                     "letter_spacing", "glyph_height", "glyphs", "editor"};

struct Glyph
{
   int width;
   std::vector<uint8_t> pixels;
};

void check_keys(const json::Object& data, const std::string& where)
{
   std::set<std::string> unknown;

   for (const std::string& key : data.keys())
   {
      if (!kKeys.contains(key))
      {
         unknown.insert(key);
      }
   }

   if (!unknown.empty())
   {
      throw ManifestError(message(where, ": unknown keys ",
                                  json::repr(json::Array::of({unknown.begin(), unknown.end()}))));
   }
}

Glyph compile_glyph(const json::Value& value, int w, int h, const std::string& where)
{
   const json::Array* rows = value.object() != nullptr ? value.object()->array("rows") : nullptr;
   auto width = static_cast<size_t>(w);

   if (rows == nullptr || rows->size() != static_cast<size_t>(h))
   {
      throw ManifestError(message(where, ": rows are ", h, " strings of ", w, " pixel digits"));
   }

   Glyph glyph;
   glyph.width = asset_input::number(*value.object(), "width", {0, kMaxMetric, w},
                                     message(where, ": width is 0-", kMaxMetric));

   for (const json::Value& row : *rows)
   {
      const std::string* text = row.text();

      if (text == nullptr || text->size() != width || text->find_first_not_of(kPixelDigits) != std::string::npos)
      {
         throw ManifestError(message(where, ": row ", json::repr(row), " is ", w, " of ", kPixelDigits));
      }

      for (size_t x = 0; x < width; x += kCellWidthStep)
      {
         int packed = 0;

         for (size_t i = 0; i < kCellWidthStep; i++)
         {
            packed |= ((*text)[x + i] - kPixelDigits.front()) << (kPixelBits * i);
         }

         glyph.pixels.push_back(static_cast<uint8_t>(packed));
      }
   }

   return glyph;
}

} // namespace

CompiledFont compile(const std::filesystem::path& path, const CodePage& page)
{
   std::string where = path.filename().string();
   return compile(asset_input::read_json(path, where + ": cannot read the font"), where, page);
}

CompiledFont compile(const json::Value& value, const std::string& where, const CodePage& page)
{
   if (value.object() == nullptr || !value.object()->get("schema").is(kSchema))
   {
      throw ManifestError(message(where, ": schema must be '", kSchema, "'"));
   }

   const json::Object& data = *value.object();
   check_keys(data, where);
   auto cell = asset_input::numbers(data.get("cell"), 1, kMaxCell);

   if (!cell || cell->size() != kPair || cell->front() % kCellWidthStep != 0)
   {
      throw ManifestError(message(where, ": cell is [width, height], 1-", kMaxCell,
                                  " pixels, the width a multiple of ", kCellWidthStep));
   }

   auto metric = [&](const char* key, int highest, int missing, const char* remark = "")
   {
      return asset_input::number(data, key, {0, highest, missing},
                                 message(where, ": ", key, " is 0-", highest, remark));
   };

   CompiledFont font = {};
   font.cell_w = cell->front();
   font.cell_h = cell->back();
   font.line_height = metric("line_height", kMaxMetric, font.cell_h);
   font.letter_spacing = metric("letter_spacing", kMaxMetric, 0);
   font.glyph_height = metric("glyph_height", font.cell_h, 0, " (0: the whole cell)");
   const json::Object* glyphs = data.child("glyphs");

   if (glyphs == nullptr || glyphs->empty())
   {
      throw ManifestError(where + ": glyphs is an object of character -> glyph");
   }

   std::map<int, Glyph> found;

   for (const auto& [key, glyph] : *glyphs)
   {
      std::string at = message(where, ": glyph ", json::repr(key));
      std::optional<int> code = code_of(key, page);

      if (!code)
      {
         throw ManifestError(message(at, ": not a character (or one-code named glyph) of the code page ",
                                     json::repr(page.id())));
      }

      found[*code] = compile_glyph(glyph, font.cell_w, font.cell_h, at);
   }

   font.first = found.begin()->first;
   std::vector<uint8_t> blank(static_cast<size_t>(font.cell_w * font.cell_h / kCellWidthStep));

   for (int code = font.first; code <= found.rbegin()->first; code++)
   {
      auto glyph = found.find(code);
      bool is_there = glyph != found.end();
      font.widths.push_back(is_there ? glyph->second.width : 0);
      font.glyphs.push_back(is_there ? std::move(glyph->second.pixels) : blank);

      if (is_there)
      {
         font.codes.insert(code);
      }
   }

   return font;
}

std::optional<int> code_of(const std::string& key, const CodePage& page)
{
   const CodePage::Codes* codes = nullptr;

   if (key.starts_with(kNameMark))
   {
      auto named = page.named_glyphs().find(key.substr(1));
      codes = named != page.named_glyphs().end() ? &named->second : nullptr;
   }

   if (codes == nullptr)
   {
      codes = page.codes_of(key);
   }

   return codes != nullptr && codes->size() == 1 ? std::optional<int>(codes->front()) : std::nullopt;
}

} // namespace jasper::fonts
