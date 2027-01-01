/// @file
/// See text_box_fonts.h.
#include "assets/text_box_fonts.h"

#include <algorithm>

#include "assets/asset_list.h"
#include "assets/tables/asset_tables.h"
#include "compilers/assets/asset_input.h"
#include "compilers/assets/text_box_compiler.h"
#include "compilers/manifests.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::text_box_fonts
{

CompiledTextBox compile(const json::Object& box, const std::filesystem::path& folder)
{
   std::string where = json::words(box.get("key"));

   try
   {
      json::Value bare = manifests::strip(box);
      AssetInput input(folder);
      return text_boxes::compile(manifests::check_keys(bare, text_boxes::kKeys, where), input, where);
   }
   catch (const StudioError& e)
   {
      throw DocumentError(e.what());
   }
}

std::map<int, std::string> control_fonts(const json::Object& box)
{
   constexpr int kDecimal = 10;
   constexpr size_t kMaxDigits = 9;
   constexpr std::string_view kDigits = "0123456789";
   std::map<int, std::string> fonts;

   if (const json::Object* given = box.child("fonts"))
   {
      for (const auto& [number, font] : *given)
      {
         if (!number.empty() && number.size() <= kMaxDigits && number.find_first_not_of(kDigits) == std::string::npos)
         {
            fonts[static_cast<int>(whole_number(number, kDecimal).value_or(0))] = json::words(font);
         }
      }
   }

   return fonts;
}

std::vector<std::string> named(const json::Object& box)
{
   std::vector<std::string> fonts = {json::words(box.get("font"))};
   std::ranges::transform(control_fonts(box), std::back_inserter(fonts), [](const auto& font) { return font.second; });
   return fonts;
}

std::vector<std::string> known(const Document& manifest)
{
   constexpr const char* kFontSpace = "font:";
   std::vector<std::string> found = asset_list::keys(manifest.data(), "font");

   for (const asset_tables::FontFile& font : asset_tables::fonts(manifest))
   {
      if (font.label.starts_with(kFontSpace))
      {
         found.push_back(font.label);
      }
   }

   return distinct(found);
}

} // namespace jasper::text_box_fonts
