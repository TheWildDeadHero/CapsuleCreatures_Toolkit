/// @file
/// See asset_compiler.h.
#include "compilers/assets/asset_compiler.h"

#include <algorithm>

#include "compilers/assets/asset_expansion.h"
#include "compilers/assets/background_compiler.h"
#include "compilers/assets/direction_grid.h"
#include "compilers/assets/door_compiler.h"
#include "compilers/assets/font_compiler.h"
#include "compilers/assets/screen_asset_compiler.h"
#include "compilers/assets/sprite_compiler.h"
#include "compilers/assets/text_box_compiler.h"
#include "json/json_text.h"

namespace jasper::assets
{

namespace
{

constexpr size_t kMaxListItems = 0xFFFF;

/// The key of plugins' blocks, which are checked on their own.
constexpr const char* kExtensions = "ext";

struct Kind
{
   const char* name;
   AssetKind kind;
   manifests::Keys keys;
};

const std::vector<Kind>& all_kinds()
{
   static const std::vector<Kind> kKinds = {
      {"background", AssetKind::Background, backgrounds::kKeys},
      {"sprite", AssetKind::Sprite, sprites::kKeys},
      {"text", AssetKind::Text, {"key", "kind", "text"}},
      {"list", AssetKind::List, {"key", "kind", "items"}},
      {"font", AssetKind::Font, {"key", "kind", "font"}},
      {"door", AssetKind::Door, doors::kKeys},
      {"text_box", AssetKind::TextBox, text_boxes::kKeys},
      {"tiles", AssetKind::Tiles, screen_assets::kTilesKeys},
      {"tilemap", AssetKind::Tilemap, screen_assets::kTilemapKeys},
      {"palette", AssetKind::Palette, screen_assets::kPaletteKeys},
   };
   return kKinds;
}

CompiledList compile_list(const json::Object& asset, const std::string& where)
{
   const json::Array* items = asset.array("items");

   if (items == nullptr || items->empty() || items->size() > kMaxListItems)
   {
      throw ManifestError(where + ": a list needs 1-65535 asset keys");
   }

   CompiledList list;

   for (size_t i = 0; i < items->size(); i++)
   {
      list.keys.push_back(asset_input::key_of((*items)[i], message(where, " item ", i)));
      list.names.push_back(json::words((*items)[i]));
   }

   return list;
}

/// The fonts of the text box styles must be assets of the same table.
void check_box_fonts(const CompiledAssets& compiled)
{
   std::map<uint32_t, size_t> fonts = compiled.font_places();
   auto check = [&](uint32_t font, const std::string& where)
   {
      if (!fonts.contains(font))
      {
         throw ManifestError(where + ": names a font that is no font asset of this manifest");
      }
   };

   for (const CompiledTextBox& box : compiled.text_boxes)
   {
      for (const auto& [number, font] : box.fonts)
      {
         check(font, message(box.key, " fonts ", number));
      }
   }

   for (const CompiledTextBox& box : compiled.text_boxes)
   {
      check(box.font, box.key);
   }
}

class Compiler
{
public:
   Compiler(const std::filesystem::path& folder, const Options& options)
      : options_(options), input_(folder, options.unsaved, options.files)
   {
   }

   CompiledAssets compile(const asset_expansion::Expanded& expanded)
   {
      std::vector<TableText> texts = asset_expansion::select(expanded.texts, expanded.manifest, options_.language);

      for (auto& [key, codes] : table_texts::compile(texts, options_.writing, compiled_.fit, options_.files))
      {
         add(AssetKind::Text, key, key, compiled_.texts.size());
         compiled_.texts.push_back(std::move(codes));
      }

      const json::Array& assets = *expanded.manifest.array("assets");

      for (size_t n = 0; n < assets.size(); n++)
      {
         compile_asset(assets[n], n, *expanded.manifest.child("palettes"));
      }

      std::stable_sort(compiled_.entries.begin(), compiled_.entries.end(),
                       [](const AssetEntry& a, const AssetEntry& b) { return a.key < b.key; });
      check_box_fonts(compiled_);
      return std::move(compiled_);
   }

private:
   /// Adds a row to the table.
   void add(AssetKind kind, const json::Value& key, const std::string& where, size_t index)
   {
      uint32_t hash = asset_input::key_of(key, where);

      if (auto other = names_.find(hash); other != names_.end())
      {
         throw ManifestError(message(where, ": key collides with ", json::repr(other->second)));
      }

      names_[hash] = *key.text();
      compiled_.entries.push_back({hash, kind, index, *key.text()});
   }

   void compile_asset(const json::Value& value, size_t n, const json::Object& palettes)
   {
      if (value.object() == nullptr)
      {
         throw ManifestError(message("asset ", n, ": expected an object"));
      }

      json::Object asset = *value.object();
      std::string where = message("asset ", n, " (", json::repr(asset.get("key")), ")");
      const auto& known = all_kinds();
      auto kind =
         std::find_if(known.begin(), known.end(), [&](const Kind& of) { return asset.get("kind").is(of.name); });

      if (kind == known.end())
      {
         throw ManifestError(message(where, ": kind must be one of ", join(kinds(), ", ")));
      }

      asset.remove(kExtensions);
      add_asset(manifests::check_keys(asset, kind->keys, where), kind->kind, palettes, where);
   }

   /// Adds an asset to the ones of its kind. Its key is checked first.
   template <typename Compiled, typename Work>
   void add_to(std::vector<Compiled>& all, AssetKind kind, const json::Object& asset, const std::string& where,
               const Work& compile_it)
   {
      add(kind, asset.get("key"), where, all.size());
      all.push_back(compile_it());
   }

   void add_asset(const json::Object& asset, AssetKind kind, const json::Object& palettes, const std::string& where)
   {
      switch (kind)
      {
      case AssetKind::Background:
         add(kind, asset.get("key"), where, compiled_.backgrounds.size());
         add_background(backgrounds::compile(asset, palettes, where));
         break;

      case AssetKind::Sprite:
         add_to(compiled_.sprites, kind, asset, where, [&] { return compile_sprite(asset, palettes, input_, where); });
         break;

      case AssetKind::Text:
         add_to(compiled_.texts, kind, asset, where,
                [&] { return table_texts::encode(asset.get("text"), where, options_.writing); });
         break;

      case AssetKind::List:
         add_to(compiled_.lists, kind, asset, where, [&] { return compile_list(asset, where); });
         break;

      case AssetKind::Font:
         add_to(compiled_.fonts, kind, asset, where, [&] { return compile_font(asset, where); });
         break;

      case AssetKind::Door:
         add_to(compiled_.doors, kind, asset, where, [&] { return doors::compile(asset, input_, where); });
         break;

      case AssetKind::TextBox:
         add_to(compiled_.text_boxes, kind, asset, where, [&] { return text_boxes::compile(asset, input_, where); });
         break;

      case AssetKind::Tiles:
         add_to(compiled_.tiles, kind, asset, where,
                [&] { return screen_assets::compile_tiles(asset, input_, where); });
         break;

      case AssetKind::Tilemap:
         add_to(compiled_.tilemaps, kind, asset, where,
                [&] { return screen_assets::compile_tilemap(asset, input_, where); });
         break;

      case AssetKind::Palette:
         add_to(compiled_.palettes, kind, asset, where, [&] { return screen_assets::compile_palette(asset, where); });
         break;
      }
   }

   /// The second form of a background follows the first; they point at each other.
   void add_background(std::vector<CompiledBackground> forms)
   {
      size_t first = compiled_.backgrounds.size();

      if (forms.size() > 1)
      {
         forms.front().other = first + 1;
         forms.back().other = first;
      }

      std::move(forms.begin(), forms.end(), std::back_inserter(compiled_.backgrounds));
   }

   CompiledFont compile_font(const json::Object& asset, const std::string& where)
   {
      if (asset.text("font") == nullptr)
      {
         throw ManifestError(where + ": a font asset names its capsule.font/2 file");
      }

      return asset_input::at(where, [&]
      {
         return fonts::compile(input_.file(*asset.text("font")), *options_.writing.page);
      });
   }

   const Options& options_;
   AssetInput input_;
   CompiledAssets compiled_;
   std::map<uint32_t, std::string> names_;   ///< The keys so far by their hashes.
};

} // namespace

const std::vector<std::string>& kinds()
{
   static const std::vector<std::string> kNames = []
   {
      std::vector<std::string> names;

      for (const Kind& kind : all_kinds())
      {
         names.emplace_back(kind.name);
      }

      return names;
   }();
   return kNames;
}

CompiledAssets compile(const json::Object& manifest, const std::filesystem::path& folder, const Options& options)
{
   if (!manifest.get("schema").is(kSchema))
   {
      throw ManifestError(message("schema must be '", kSchema, "'"));
   }

   return Compiler(folder, options).compile(asset_expansion::expand(manifest, folder, options.files));
}

CompiledSprite compile_sprite(const json::Object& asset, const json::Object& named, AssetInput& input,
                              const std::string& where)
{
   const json::Value& layout = asset.get("layout");

   if (layout.is(direction_grid::kLayout))
   {
      return direction_grid::compile(asset, named, input, where);
   }

   if (!layout.is_null())
   {
      throw ManifestError(message(where, ": layout is '", direction_grid::kLayout, "' (or left out)"));
   }

   for (const char* key : {"grid", "rows", "columns"})
   {
      if (asset.contains(key))
      {
         throw ManifestError(message(where, ": ", key, " belongs to a direction grid (\"layout\": \"",
                                     direction_grid::kLayout, "\")"));
      }
   }

   return sprites::compile(asset, named, input, where);
}

} // namespace jasper::assets
