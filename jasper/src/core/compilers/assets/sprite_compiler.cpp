/// @file
/// See sprite_compiler.h.
#include "compilers/assets/sprite_compiler.h"

#include <algorithm>
#include <map>

#include "compilers/assets/tile_packing.h"
#include "compilers/quantizer.h"
#include "json/json_text.h"

namespace jasper::sprites
{

namespace
{

const manifests::Keys kFrameKeys = {"shapes", "image", "frame", "indexed"};
const manifests::Keys kAnimationKeys = {"frames", "period", "durations", "loop", "flips"};

/// The frames that are pictures, by their places.
struct Pictures
{
   std::map<size_t, PixelImage> colored;     ///< In full color.
   std::map<size_t, IndexedImage> indexed;   ///< Cut from sheets of palette indices.
};

const ObjectSize& size_of(const json::Object& asset, const std::string& where)
{
   if (const ObjectSize* size = object_size(asset.get("width"), asset.get("height")))
   {
      return *size;
   }

   std::vector<std::string> known;

   for (const ObjectSize& size : kObjectSizes)
   {
      known.push_back(message(size.w, "x", size.h));
   }

   throw ManifestError(message(where, ": ", json::words(asset.get("width")), "x", json::words(asset.get("height")),
                               " is not a sprite size (", join(known, ", "), ")"));
}

/// One frame of an indexed sheet, whose frames are in reading order.
IndexedImage cut_frame(const json::Object& frame, const ObjectSize& size, AssetInput& input, const std::string& where)
{
   if (!asset_input::is_relative_path(frame.get("image")))
   {
      throw asset_input::not_relative(frame.get("image"), where);
   }

   const std::string& path = *frame.text("image");
   const IndexedImage& sheet = input.indices(path, where);

   if (sheet.w % size.w != 0 || sheet.h % size.h != 0)
   {
      throw ManifestError(message(where, ": ", path, " is ", sheet.w, "x", sheet.h, ", not a sheet of ", size.w, "x",
                                  size.h, " frames"));
   }

   int per_row = sheet.w / size.w;
   int last = per_row * (sheet.h / size.h) - 1;
   int n = asset_input::number(frame, "frame", {0, last, 0}, message(where, ": frame must be 0-", last, " of ", path));
   IndexedImage cut = {size.w, size.h, {}};

   for (int y = 0; y < size.h; y++)
   {
      auto row = sheet.indices.begin() + (n / per_row * size.h + y) * sheet.w + n % per_row * size.w;
      cut.indices.insert(cut.indices.end(), row, row + size.w);
   }

   if (!asset_input::is_4bpp(cut))
   {
      throw ManifestError(message(where, ": ", path, " uses palette indices past 15 (a 4bpp sprite has 16)"));
   }

   return cut;
}

Pictures load(const json::Array& frames, const ObjectSize& size, AssetInput& input, const std::string& where)
{
   Pictures pictures;

   for (size_t f = 0; f < frames.size(); f++)
   {
      std::string at = message(where, " frame ", f);
      const json::Object& frame = manifests::check_keys(frames[f], kFrameKeys, at);

      if (!frame.contains("image"))
      {
         continue;
      }

      if (frame.contains("shapes"))
      {
         throw ManifestError(at + ": a frame has shapes or an image, not both");
      }

      const bool* is_indexed = frame.get("indexed").flag();

      if (is_indexed != nullptr && *is_indexed)
      {
         pictures.indexed[f] = cut_frame(frame, size, input, at);
         continue;
      }

      if (frame.contains("frame") || frame.contains("indexed"))
      {
         throw ManifestError(at + ": frame (a sheet's frame) needs indexed: true");
      }

      pictures.colored[f] = input.picture(frame.get("image"), size.w, size.h, at);
   }

   return pictures;
}

/// A color from its BGR555 number.
Color5 color_of(int bgr555)
{
   constexpr int kChannelBits = 5;
   constexpr int kChannelMask = 0x1F;
   int without_red = bgr555 >> kChannelBits;
   return {bgr555 & kChannelMask, without_red & kChannelMask, without_red >> kChannelBits & kChannelMask};
}

CompiledAnimation compile_animation(const json::Value& value, size_t frames, const std::string& where)
{
   const json::Object& given = manifests::check_keys(value, kAnimationKeys, where);
   auto shown = asset_input::numbers(given.get("frames"), 0, static_cast<int64_t>(frames) - 1);

   if (!shown || shown->empty() || shown->size() > kMaxAnimationFrames)
   {
      throw ManifestError(message(where, ": frames must be 1-255 indices below ", frames));
   }

   CompiledAnimation animation = {std::move(*shown), 0, given.get("loop", true).is_truthy()};
   const json::Value& durations = given.get("durations");

   if (durations.is_null())
   {
      animation.period = asset_input::number(given, "period", {1, kMaxDuration, kDefaultPeriod},
                                             where + ": period must be 1-255");
   }
   else if (given.contains("period"))
   {
      throw ManifestError(where + ": use period or durations, not both");
   }
   else
   {
      animation.durations = asset_input::numbers(durations, 1, kMaxDuration);

      if (!animation.durations || animation.durations->size() != animation.frames.size())
      {
         throw ManifestError(where + ": durations must be one 1-255 value per frame");
      }
   }

   if (const json::Value& flips = given.get("flips"); !flips.is_null())
   {
      animation.flips = asset_input::numbers(flips, 0, kMaxFlip);

      if (!animation.flips || animation.flips->size() != animation.frames.size())
      {
         throw ManifestError(where + ": flips must be one 0-3 value per frame");
      }
   }

   return animation;
}

std::vector<CompiledAnimation> compile_animations(const json::Object& asset, size_t frames, const std::string& where)
{
   if (!asset.contains("animations"))
   {
      return {{{0}, 1, true}};
   }

   json::Array listed = asset_input::entries(asset.get("animations"), where + ": animations must be a list");
   std::vector<CompiledAnimation> animations;

   for (size_t i = 0; i < listed.size(); i++)
   {
      animations.push_back(compile_animation(listed[i], frames, message(where, " animation ", i)));
   }

   return animations;
}

/// The tiles of a sprite's frames, in order.
std::vector<Tile> cut_frames(const json::Array& frames, const Pictures& pictures, const ObjectSize& size,
                             const std::vector<Color5>& colors, const std::string& where)
{
   std::vector<Tile> tiles;

   for (size_t f = 0; f < frames.size(); f++)
   {
      auto cut = pictures.indexed.find(f);
      auto picture = pictures.colored.find(f);
      IndexedImage image =
         cut != pictures.indexed.end()       ? cut->second
         : picture != pictures.colored.end() ? quantizer::index_image(picture->second, colors)
                                             : asset_input::draw(size.w, size.h, 0,
                                                                 frames[f].object()->get("shapes", json::Array()),
                                                                 kPaletteColors, message(where, " frame ", f));
      std::vector<Tile> more = tile_packing::cut_all(image);
      tiles.insert(tiles.end(), more.begin(), more.end());
   }

   return tiles;
}

} // namespace

const manifests::Keys kKeys = {"key",    "kind",  "palette", "width", "height", "frames", "animations",
                               "stream", "steps", "layout",  "grid",  "rows",   "columns"};

const ObjectSize* object_size(const json::Value& w, const json::Value& h)
{
   if (w.integer() == nullptr || h.integer() == nullptr)
   {
      return nullptr;
   }

   auto found = std::find_if(kObjectSizes.begin(), kObjectSizes.end(), [&](const ObjectSize& size)
   {
      return size.w == *w.integer() && size.h == *h.integer();
   });

   return found != kObjectSizes.end() ? &*found : nullptr;
}

CompiledSprite compile(const json::Object& asset, const json::Object& named, AssetInput& input,
                       const std::string& where)
{
   const ObjectSize& size = size_of(asset, where);
   const json::Array* frames = asset.array("frames");

   if (frames == nullptr || frames->empty())
   {
      throw ManifestError(where + ": needs at least one frame");
   }

   Pictures pictures = load(*frames, size, input, where);
   PaletteWords palette;
   std::vector<Color5> colors;

   if (asset.get("palette").is(kAutoPalette))
   {
      if (pictures.colored.size() != frames->size())
      {
         throw ManifestError(where + ": palette 'auto' needs every frame to be an image");
      }

      std::vector<const PixelImage*> images;
      std::transform(pictures.colored.begin(), pictures.colored.end(), std::back_inserter(images),
                     [](const auto& entry) { return &entry.second; });
      colors = quantizer::make_palette(images);
      palette.assign(1, 0);
      std::transform(colors.begin(), colors.end(), std::back_inserter(palette),
                     [](const Color5& color) { return color.bgr555(); });
      palette.resize(AssetInput::kPaletteEntries);
   }
   else
   {
      palette = asset_input::palette(asset.get("palette"), named, where);
      std::transform(palette.begin() + 1, palette.end(), std::back_inserter(colors), color_of);
   }

   std::vector<Tile> tiles = cut_frames(*frames, pictures, size, colors, where);
   std::vector<CompiledAnimation> animations = compile_animations(asset, frames->size(), where);
   json::Value streams = asset.get("stream", false);

   if (streams.flag() == nullptr)
   {
      throw ManifestError(where + ": stream must be true or false");
   }

   std::optional<std::vector<int>> steps = asset_input::numbers(asset.get("steps"), 0, kMaxAnimationFrames);

   if (!asset.get("steps").is_null() && (!steps || steps->size() != kStepEntries))
   {
      throw ManifestError(message(where, ": steps must be ", kStepEntries, " animation entries"));
   }

   size_t frame_tiles = tiles.size() / frames->size();
   return {size.w, size.h, size.shape, size.size, tile_packing::pack(tiles), std::move(palette), frames->size(),
           *streams.flag() ? frame_tiles : tiles.size(), std::move(animations), *streams.flag(), std::move(steps)};
}

} // namespace jasper::sprites
