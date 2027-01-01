/// @file
/// See tileset_compiler.h.
#include "compilers/tileset_compiler.h"

#include <algorithm>
#include <array>
#include <charconv>
#include <cstdio>
#include <utility>

#include "compilers/manifests.h"
#include "compilers/png_file.h"
#include "compilers/quantizer.h"
#include "compilers/shape_canvas.h"
#include "compilers/tileset_rules.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::tileset_compiler
{

namespace
{

using manifests::Keys;

constexpr int kMaxSheetSize = 1024;
constexpr std::string_view kAutoPalette = "auto";
constexpr char kSharedPaletteMark = '@';

const Keys kTilesetKeys = {"schema", "id", "sheets", "metatiles", "animations", "place", "palettes"};
const Keys kPlaceKeys = {"sheet", "tile", "tiles", "palette", "palettes"};
const Keys kSheetKeys = {"name", "palette", "image", "size", "shapes", "transparent", "indexed"};
const Keys kFixedSheetKeys = {"name", "image", "indexed"};
const Keys kMetatileKeys = {"name", "tiles"};
const Keys kFixedMetatileKeys = {"name", "entries"};

bool has_any(const std::string& text, std::string_view characters)
{
   return text.find_first_of(characters) != std::string::npos;
}

bool shares_palette(const json::Object& sheet)
{
   const std::string* palette = sheet.text("palette");
   return palette != nullptr && palette->starts_with(kSharedPaletteMark);
}

void check_size(const std::string& path, int w, int h, const std::string& at)
{
   if (w % Tile::kSize != 0 || h % Tile::kSize != 0 || w == 0 || h == 0)
   {
      throw ManifestError(message(at, ": ", path, " is ", w, "x", h, "; sizes are multiples of ", Tile::kSize));
   }
}

Bank padded(const std::vector<Color5>& colors)
{
   Bank bank{};
   std::copy(colors.begin(), colors.end(), bank.begin());
   return bank;
}

IndexedImage draw_shapes(const json::Object& spec, const json::Object& palette_owner, int color_count,
                         const std::string& at)
{
   const json::Array* size = spec.array("size");

   // An empty side reads as missing, as it does in the engine.
   if (size == nullptr || size->size() != kPairSize || (*size)[0].is_null() || (*size)[1].is_null())
   {
      throw ManifestError(at + ": a shape sheet needs \"size\": [w, h] in pixels");
   }

   int w = manifests::integer((*size)[0], Tile::kSize, kMaxSheetSize, at);
   int h = manifests::integer((*size)[1], Tile::kSize, kMaxSheetSize, at);

   if (w % Tile::kSize != 0 || h % Tile::kSize != 0)
   {
      throw ManifestError(message(at, ": size must be multiples of ", Tile::kSize));
   }

   if (palette_owner.get("palette").is(kAutoPalette))
   {
      throw ManifestError(at + ": shape sheets use palette indices, so they need an explicit palette");
   }

   ShapeCanvas canvas(w, h);
   json::Array shapes = manifests::list(spec, "shapes", at + ": shapes must be a list");

   for (size_t i = 0; i < shapes.size(); i++)
   {
      canvas.draw(shapes[i], color_count, message(at, " shape ", i));
   }

   return canvas.image();
}

void check_frame_count(int tiles, int count, bool is_fixed, const std::string& at)
{
   int frames = tiles / count;
   bool is_in_range = frames >= kMinAnimationFrames && frames <= kMaxAnimationFrames;

   if (is_fixed && (!is_in_range || tiles % count != 0))
   {
      constexpr size_t kRoom = 32;
      std::array<char, kRoom> exact{};
      std::snprintf(exact.data(), exact.size(), "%g", static_cast<double>(tiles) / count);
      throw ManifestError(message(at, ": frame sheet holds ", tiles, " tiles, so ", exact.data(), " frames of ",
                                  count, "; needs a whole ", kMinAnimationFrames, "-", kMaxAnimationFrames));
   }

   if (!is_in_range)
   {
      throw ManifestError(message(at, ": frame sheet holds ", tiles, " tiles, so ", frames, " frames; needs ",
                                  kMinAnimationFrames, "-", kMaxAnimationFrames));
   }
}

std::optional<int> phase_of(const json::Object& given, int period, const std::string& at)
{
   const json::Value& phase = given.get("phase");
   return phase.is_null() ? std::nullopt : std::optional(manifests::integer(phase, 0, period - 1, at + " phase"));
}

int animation_flags(const json::Object& given, const std::string& at)
{
   json::Value from_sheet = given.get("from_sheet", false);

   if (from_sheet.flag() == nullptr)
   {
      throw ManifestError(at + ": from_sheet must be true or false");
   }

   json::Value word = given.get("on_shift", "keep");
   auto found = std::find_if(kOnShift.begin(), kOnShift.end(), [&](const auto& entry) { return word.is(entry.word); });

   if (found == kOnShift.end())
   {
      throw ManifestError(at + ": on_shift must be one of keep, reload, restart");
   }

   return found->flags | (*from_sheet.flag() ? kFromSheet : 0);
}

/// One run of the compiler.
class Compiler
{
public:
   Compiler(const std::string& name, const std::filesystem::path& path, const json::Object& source,
            const PendingImages& pending) :
      where_("tileset " + json::repr(name)), stripped_(manifests::strip(source)),
      manifest_(manifests::check_keys(stripped_, kTilesetKeys, where_)), folder_(full_path(path).parent_path()),
      pending_(pending)
   {
      tileset_.name = name;
   }

   Tileset run()
   {
      if (!manifest_.get("schema").is(kTilesetSchema))
      {
         throw ManifestError(message(where_, ": schema must be '", kTilesetSchema, "'"));
      }

      if (manifest_.contains("place"))
      {
         compile_place();
         compile_fixed_metatiles();
      }
      else if (manifest_.contains("palettes"))
      {
         throw ManifestError(where_ + ": palettes belong to a fixed tileset (one with \"place\")");
      }
      else
      {
         compile_sheets();
         compile_metatiles();
      }

      compile_animations();
      return std::move(tileset_);
   }

private:
   /// An animation target with what messages call it.
   struct Span
   {
      AnimationTarget target;
      int count;
      std::string name;
   };

   std::string group_of(const std::string& sheet) const
   {
      return tileset_.name + "/" + sheet;
   }

   std::string sheet_place(const std::string& sheet) const
   {
      return message(where_, " sheet ", json::repr(sheet));
   }

   json::Array listed(std::string_view key) const
   {
      return manifests::list(manifest_, key, message(where_, ": ", key, " must be a list"));
   }

   // -- sheets --------------------------------------------------------------------------------------------------------

   OrderedMap<const json::Object*> sheet_specs(const json::Array& sheets) const
   {
      OrderedMap<const json::Object*> specs;

      for (size_t i = 0; i < sheets.size(); i++)
      {
         std::string at = message(where_, " sheet ", i);
         const json::Object& spec = manifests::check_keys(sheets[i], kSheetKeys, at);
         const std::string* name = spec.text("name");

         if (name == nullptr || name->empty() || has_any(*name, ":/"))
         {
            throw ManifestError(at + ": needs a name without ':' or '/'");
         }

         if (!specs.add(*name, &spec))
         {
            throw ManifestError(message(at, ": duplicate sheet ", json::repr(*name)));
         }
      }

      return specs;
   }

   void compile_sheets()
   {
      json::Array sheets = listed("sheets");
      OrderedMap<const json::Object*> specs = sheet_specs(sheets);
      std::map<std::string, std::string> owner;
      std::map<std::string, PixelImage> loaded;
      std::map<std::string, std::vector<Color5>> colors;

      for (const auto& [name, spec] : specs)
      {
         owner[name] = palette_owner(specs, name);
      }

      for (const auto& [name, spec] : specs)
      {
         if (std::optional<PixelImage> image = load_sheet(*spec, sheet_place(name)))
         {
            loaded.emplace(name, std::move(*image));
         }
      }

      for (const auto& [name, spec] : specs)
      {
         const std::string& own = owner[name];

         if (!colors.contains(own))
         {
            colors[own] = sheet_palette(specs, owner, own, loaded);
            tileset_.palettes[group_of(own)] = padded(colors[own]);
         }
      }

      for (const auto& [name, spec] : specs)
      {
         const std::string& own = owner[name];
         auto image = loaded.find(name);
         IndexedImage drawn =
            image != loaded.end() ? quantizer::index_image(image->second, colors[own])
                                  : draw_shapes(*spec, *specs.at(own), static_cast<int>(colors[own].size()),
                                                sheet_place(name));
         tileset_.sheets.add(name, Sheet{name, group_of(own), std::move(drawn)});
      }

      for (const auto& [name, spec] : specs)
      {
         if (spec->contains("indexed"))
         {
            throw ManifestError(sheet_place(name) + ": indexed sheets belong to a fixed tileset (\"place\")");
         }
      }
   }

   /// The sheet whose palette a sheet uses: its own, or the one "@other" names.
   std::string palette_owner(const OrderedMap<const json::Object*>& specs, const std::string& name) const
   {
      const json::Object& spec = *specs.at(name);

      if (!shares_palette(spec))
      {
         return name;
      }

      std::string target = spec.text("palette")->substr(1);
      const json::Object* const* other = specs.find(target);

      if (other == nullptr || shares_palette(**other))
      {
         throw ManifestError(message(sheet_place(name), ": '@", target, "' must name a sheet with its own palette"));
      }

      return target;
   }

   /// The image of an image sheet, or nothing for a shape sheet.
   std::optional<PixelImage> load_sheet(const json::Object& spec, const std::string& at)
   {
      const json::Value& transparent = spec.get("transparent");

      if (!spec.contains("image"))
      {
         if (!transparent.is_null())
         {
            throw ManifestError(at + ": only image sheets take a transparent color (shape sheets use entry 0)");
         }

         return std::nullopt;
      }

      if (spec.contains("shapes") || spec.contains("size"))
      {
         throw ManifestError(at + ": an image sheet has no size or shapes");
      }

      const std::string* path = spec.text("image");

      if (path == nullptr || manifests::is_absolute(*path))
      {
         throw ManifestError(at + ": image paths are relative to the tileset");
      }

      auto pending = pending_.find(*path);
      PixelImage image = pending != pending_.end() ? pending->second : read(*path, at, png::read);
      check_size(*path, image.w, image.h, at);

      if (!transparent.is_null())
      {
         std::optional<Rgb> key = Rgb::parse(transparent);

         if (!key)
         {
            throw ManifestError(message(at, ": transparent is a color like \"#ff00ff\", got ",
                                        json::repr(transparent)));
         }

         image.key_out(*key);
      }

      return image;
   }

   /// Reads an image file, noting it as one the tileset depends on.
   template <typename Image>
   Image read(const std::string& path, const std::string& at, Image (*reader)(const std::filesystem::path&))
   {
      std::filesystem::path full = full_path(folder_ / path);
      tileset_.files.push_back(full);

      try
      {
         return reader(full);
      }
      catch (const ManifestError& e)
      {
         throw ManifestError(message(at, ": ", e.what()));
      }
   }

   std::vector<Color5> sheet_palette(const OrderedMap<const json::Object*>& specs,
                                     const std::map<std::string, std::string>& owner, const std::string& name,
                                     const std::map<std::string, PixelImage>& loaded) const
   {
      std::string at = sheet_place(name);
      const json::Value& palette = specs.at(name)->get("palette");

      if (palette.is(kAutoPalette))
      {
         std::vector<const PixelImage*> images;

         for (const auto& [member, spec] : specs)
         {
            if (owner.at(member) != name)
            {
               continue;
            }

            if (!loaded.contains(member))
            {
               throw ManifestError(at + ": palette 'auto' needs every sheet sharing it to be an image");
            }

            images.push_back(&loaded.at(member));
         }

         return quantizer::make_palette(images);
      }

      if (palette.text() != nullptr)
      {
         throw ManifestError(message(at, ": unknown palette ", json::repr(palette)));
      }

      const json::Array* listed = palette.array();

      if (listed == nullptr || listed->empty() || listed->size() > kPaletteColors)
      {
         throw ManifestError(message(at, ": palette needs 1-", kPaletteColors, " colors (entries 1-", kPaletteColors,
                                     ")"));
      }

      std::vector<Color5> colors;

      for (const json::Value& color : *listed)
      {
         colors.push_back(Color5::parse(color, at));
      }

      return colors;
   }

   // -- metatiles -----------------------------------------------------------------------------------------------------

   void compile_metatiles()
   {
      json::Array metatiles = listed("metatiles");

      for (size_t i = 0; i < metatiles.size(); i++)
      {
         std::string at = message(where_, " metatile ", i);
         const json::Object& given = manifests::check_keys(metatiles[i], kMetatileKeys, at);
         const std::string* name = given.text("name");

         if (name == nullptr || name->empty() || has_any(*name, "/"))
         {
            throw ManifestError(at + ": needs a name without '/'");
         }

         if (tileset_.metatiles.contains(*name))
         {
            throw ManifestError(message(at, ": duplicate metatile ", json::repr(*name)));
         }

         json::Value tiles = given.get("tiles", json::Array::repeat(nullptr, kMetatileTiles));

         if (tiles.array() == nullptr || tiles.array()->size() != kMetatileTiles)
         {
            throw ManifestError(at + ": tiles needs 4 tile references (top-left, top-right, bottom-left, "
                                     "bottom-right)");
         }

         Metatile metatile;

         for (size_t k = 0; k < metatile.tiles.size(); k++)
         {
            metatile.tiles[k] = parse_ref((*tiles.array())[k], at + " tiles");
         }

         tileset_.metatiles.add(*name, std::move(metatile));
      }
   }

   /// A "sheet:index" reference, with an optional h, v or hv ending (null: transparent).
   std::optional<TileRef> parse_ref(const json::Value& value, const std::string& at) const
   {
      if (value.is_null())
      {
         return std::nullopt;
      }

      const std::string* text = value.text();

      if (text == nullptr || !has_any(*text, ":"))
      {
         throw ManifestError(message(at, ": tile references look like 'sheet:12' or 'sheet:12hv', got ",
                                     json::repr(value)));
      }

      auto [sheet_name, rest] = split_once(*text, ':');
      const Sheet* sheet = tileset_.sheets.find(sheet_name);

      if (sheet == nullptr)
      {
         throw ManifestError(message(at, ": unknown sheet ", json::repr(sheet_name), " in ", json::repr(value)));
      }

      size_t digits = rest.find_last_not_of("hv") + 1;
      std::string flips = rest.substr(digits);
      int index = 0;
      auto [end, problem] = std::from_chars(rest.data(), rest.data() + digits, index);

      if (digits == 0 || rest.front() == '-' || problem != std::errc() || end != rest.data() + digits)
      {
         throw ManifestError(message(at, ": bad tile number in ", json::repr(value)));
      }

      // Refuses a tile the sheet does not have.
      sheet->tile(index, at);
      return TileRef{sheet_name, index, (has_any(flips, "h") ? Tile::kFlipH : 0) |
                                        (has_any(flips, "v") ? Tile::kFlipV : 0)};
   }

   // -- fixed tilesets ------------------------------------------------------------------------------------------------

   void compile_place()
   {
      std::string at = where_ + " place";
      const json::Object& given = manifests::check_keys(manifest_.get("place"), kPlaceKeys, at);
      FixedPlace place;
      place.tile = manifests::integer(given.get("tile"), 0, kMaxTiles - 1, at + " tile");
      place.tiles = manifests::integer(given.get("tiles"), 1, kMaxTiles - place.tile, at + " tiles");
      place.palette = manifests::integer(given.get("palette"), 0, kMaxPalettes - 1, at + " palette");
      place.palettes = manifests::integer(given.get("palettes"), 0, kMaxPalettes - place.palette, at + " palettes");
      compile_fixed_sheets();

      const std::string* name = given.text("sheet");
      const Sheet* sheet = name != nullptr ? tileset_.sheets.find(*name) : nullptr;

      if (sheet == nullptr)
      {
         throw ManifestError(at + ": sheet must name one of the tileset's sheets");
      }

      if (sheet->tile_count() > place.tiles)
      {
         throw ManifestError(message(at, ": sheet ", json::repr(*name), " holds ", sheet->tile_count(),
                                     " tiles; the place owns ", place.tiles));
      }

      place.sheet = *name;
      tileset_.place = place;
      compile_banks(place);
   }

   void compile_banks(const FixedPlace& place)
   {
      json::Value banks = manifest_.get("palettes", json::Array());

      if (banks.array() == nullptr || banks.array()->size() > static_cast<size_t>(place.palettes))
      {
         throw ManifestError(message(where_, ": palettes lists up to ", place.palettes, " banks (the place's)"));
      }

      for (size_t i = 0; i < banks.array()->size(); i++)
      {
         std::string at = message(where_, " palettes ", i);
         const json::Array* row = (*banks.array())[i].array();

         if (row == nullptr || row->size() != kBankColors)
         {
            throw ManifestError(message(at, ": needs ", kBankColors, " colors (entry 0 included)"));
         }

         // Entry 0 is transparent: it is checked, not kept.
         Color5::parse((*row)[0], at);
         Bank bank;

         for (size_t k = 0; k < bank.size(); k++)
         {
            bank[k] = Color5::parse((*row)[k + 1], at);
         }

         tileset_.bank_colors.push_back(bank);
      }
   }

   void compile_fixed_sheets()
   {
      json::Array sheets = listed("sheets");

      for (size_t i = 0; i < sheets.size(); i++)
      {
         std::string at = message(where_, " sheet ", i);
         const json::Object& spec = manifests::check_keys(sheets[i], kFixedSheetKeys, at);
         const std::string* name = spec.text("name");

         if (name == nullptr || name->empty() || has_any(*name, ":/") || tileset_.sheets.contains(*name))
         {
            throw ManifestError(at + ": needs a unique name without ':' or '/'");
         }

         const bool* indexed = spec.get("indexed").flag();
         const std::string* path = spec.text("image");

         if (indexed == nullptr || !*indexed || path == nullptr || manifests::is_absolute(*path))
         {
            throw ManifestError(at + ": a fixed tileset's sheets are indexed images (\"indexed\": true, "
                                     "\"image\": a path relative to the tileset)");
         }

         IndexedImage image = read(*path, at, png::read_indices);
         check_size(*path, image.w, image.h, at);
         int highest = *std::max_element(image.indices.begin(), image.indices.end());

         if (highest > kMaxPixel4bpp)
         {
            throw ManifestError(message(at, ": ", *path, " uses palette index ", highest, "; 4bpp tiles use 0-",
                                        kMaxPixel4bpp));
         }

         tileset_.sheets.add(*name, Sheet{*name, group_of("fixed"), std::move(image)});
      }
   }

   void compile_fixed_metatiles()
   {
      json::Array metatiles = listed("metatiles");

      for (size_t i = 0; i < metatiles.size(); i++)
      {
         std::string at = message(where_, " metatile ", i);
         const json::Object& given = manifests::check_keys(metatiles[i], kFixedMetatileKeys, at);
         const std::string* name = given.text("name");

         if (name == nullptr || name->empty() || has_any(*name, "/") || tileset_.metatiles.contains(*name))
         {
            throw ManifestError(at + ": needs a unique name without '/'");
         }

         const json::Array* entries = given.array("entries");

         if (entries == nullptr || entries->size() != kMetatileTiles)
         {
            throw ManifestError(at + ": entries needs 4 tilemap entries (top-left, top-right, bottom-left, "
                                     "bottom-right)");
         }

         Metatile metatile;

         for (size_t k = 0; k < metatile.entries.size(); k++)
         {
            metatile.entries[k] = manifests::integer((*entries)[k], 0, kMaxEntry, at + " entries");
         }

         tileset_.metatiles.add(*name, std::move(metatile));
      }
   }

   // -- animations ----------------------------------------------------------------------------------------------------

   bool is_fixed() const
   {
      return tileset_.place.has_value();
   }

   void compile_animations()
   {
      json::Array animations = listed("animations");
      std::vector<Span> spans;

      for (size_t i = 0; i < animations.size(); i++)
      {
         std::string at = message(where_, " animation ", i);
         const json::Object& given =
            manifests::check_keys(animations[i], is_fixed() ? kFixedAnimationKeys : kAnimationKeys, at);
         TileAnimation animation;
         animation.count = manifests::integer(given.get("count", 1), 1, kMaxAnimationTiles, at + " count");
         const std::string* frames = given.text("frames");
         const Sheet* sheet = frames != nullptr ? tileset_.sheets.find(*frames) : nullptr;

         if (sheet == nullptr)
         {
            throw ManifestError(at + ": frames must name a sheet of this tileset");
         }

         check_frame_count(sheet->tile_count(), animation.count, is_fixed(), at);
         animation.period = manifests::integer(given.get("period", kDefaultAnimationPeriod), 1, kMaxAnimationPeriod,
                                               at + " period");
         animation.targets = compile_targets(given, *sheet, animation, at);
         order_frames(animation, *sheet, at);

         json::Value name = given.get("name", message("animation ", i));

         if (name.text() == nullptr)
         {
            throw ManifestError(at + ": name must be text");
         }

         animation.name = *name.text();

         for (size_t k = 0; k < animation.targets.size(); k++)
         {
            spans.push_back({animation.targets[k], animation.count, message(json::repr(name), " target ", k)});
         }

         animation.flags = animation_flags(given, at);
         tileset_.animations.push_back(std::move(animation));
      }

      check_overlap(std::move(spans));
   }

   /// Cuts an animation's frames. They are stored from the first target's offset on, so its offset becomes 0 and the
   /// others' are relative to it.
   static void order_frames(TileAnimation& animation, const Sheet& sheet, const std::string& at)
   {
      int frame_count = sheet.tile_count() / animation.count;
      int turn = animation.targets.front().offset;

      for (AnimationTarget& target : animation.targets)
      {
         target.offset = (target.offset - turn + frame_count) % frame_count;
      }

      for (int k = 0; k < frame_count; k++)
      {
         int first = (k + turn) % frame_count * animation.count;
         std::vector<Tile> tiles;

         for (int tile = first; tile < first + animation.count; tile++)
         {
            tiles.push_back(sheet.tile(tile, at));
         }

         animation.frames.push_back(std::move(tiles));
      }
   }

   std::vector<AnimationTarget> compile_targets(const json::Object& given, const Sheet& frames,
                                                const TileAnimation& animation, const std::string& at) const
   {
      std::string key = is_fixed() ? "at" : "tiles";
      const json::Value& raw = given.get("targets");

      if (raw.is_null())
      {
         AnimationTarget only = resolve_target(given.get(key), frames, animation.count, at);
         only.phase = phase_of(given, animation.period, at);
         return {only};
      }

      if (given.contains(key))
      {
         throw ManifestError(message(at, ": an animation with targets names its tiles in them (no '", key, "')"));
      }

      const json::Array* listed = raw.array();

      if (listed == nullptr || listed->empty() || listed->size() > kMaxAnimationTargets + 1)
      {
         throw ManifestError(message(at, ": targets lists 1-", kMaxAnimationTargets + 1, " targets"));
      }

      std::vector<AnimationTarget> targets;
      int last_frame = frames.tile_count() / animation.count - 1;

      for (size_t k = 0; k < listed->size(); k++)
      {
         std::string here = message(at, " target ", k);
         const json::Object& target =
            manifests::check_keys((*listed)[k], is_fixed() ? kFixedTargetKeys : kTargetKeys, here);
         AnimationTarget resolved = resolve_target(target.get(key), frames, animation.count, here);
         resolved.offset =
            manifests::integer(target.get("offset", 0), 0, last_frame, here + " offset (a frame index)");
         resolved.phase = target.contains("phase") ? phase_of(target, animation.period, here)
                                                   : phase_of(given, animation.period, at);
         targets.push_back(std::move(resolved));
      }

      return targets;
   }

   AnimationTarget resolve_target(const json::Value& value, const Sheet& frames, int count,
                                  const std::string& at) const
   {
      if (is_fixed())
      {
         int tiles = tileset_.place->tiles;
         int first = manifests::integer(value, 0, tiles - count, message(at, " at (the place owns ", tiles, " tiles)"));
         return {"", first, 0, std::nullopt};
      }

      std::optional<TileRef> target = parse_ref(value, at + " tiles");

      if (!target || target->flips != 0)
      {
         throw ManifestError(at + ": tiles must be an unflipped 'sheet:index'");
      }

      const Sheet& sheet = tileset_.sheets.at(target->sheet);

      if (target->index + count > sheet.tile_count())
      {
         throw ManifestError(message(at, ": ", count, " tiles from ", *value.text(),
                                     " run past the sheet (the frames' tiles must fit)"));
      }

      if (frames.group != sheet.group)
      {
         throw ManifestError(message(at, ": frame sheet ", json::repr(frames.name), " must share the palette of ",
                                     json::repr(sheet.name), " (\"palette\": \"@", split_once(sheet.group, '/').second,
                                     "\")"));
      }

      return {sheet.name, target->index, 0, std::nullopt};
   }

   /// Refuses two animation targets that replace the same tile.
   void check_overlap(std::vector<Span> spans) const
   {
      std::stable_sort(spans.begin(), spans.end(), [](const Span& a, const Span& b)
      {
         return std::pair(a.target.sheet, a.target.first) < std::pair(b.target.sheet, b.target.first);
      });

      for (size_t i = 1; i < spans.size(); i++)
      {
         const Span& a = spans[i - 1];
         const Span& b = spans[i];

         if (a.target.sheet == b.target.sheet && b.target.first < a.target.first + a.count)
         {
            throw ManifestError(message(where_, ": animation targets ", a.name, " and ", b.name, " both replace tile ",
                                        b.target.first));
         }
      }
   }

   std::string where_;
   json::Value stripped_;
   const json::Object& manifest_;
   std::filesystem::path folder_;
   const PendingImages& pending_;
   Tileset tileset_;
};

} // namespace

Tileset compile(const std::string& name, const std::filesystem::path& path, const json::Object& source,
                const PendingImages& pending)
{
   return Compiler(name, path, source, pending).run();
}

} // namespace jasper::tileset_compiler
