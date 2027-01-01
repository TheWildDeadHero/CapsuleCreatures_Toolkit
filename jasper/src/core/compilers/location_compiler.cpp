/// @file
/// See location_compiler.h.
#include "compilers/location_compiler.h"

#include <algorithm>
#include <array>

#include "compilers/colors.h"
#include "compilers/display_names.h"
#include "compilers/manifests.h"
#include "compilers/png_file.h"
#include "compilers/world_tree.h"
#include "files.h"
#include "json/json_text.h"
#include "sequences/sequence_compiler.h"
#include "text.h"

namespace jasper
{

using manifests::refuse;

namespace
{

constexpr int kMaxName = 28;
constexpr size_t kMaxLocations = 255;
constexpr size_t kMaxStyles = 254;
constexpr int kMaxFrames = 65535;
constexpr int kMaxSlide = 64;
constexpr int kDefaultFrames = 120;
constexpr int kDefaultSlide = 8;
constexpr size_t kMaxPreviews = 8;
constexpr const char* kDefaultTransition = "fade";

/// Tiles and pixels per side of a banner's frame.
constexpr int kFrameTiles = 3;
constexpr int kFrameSize = Tile::kSize * kFrameTiles;

const manifests::Keys kStyleKeys = {"frame", "ink", "shadow", "fill", "border", "frames", "slide"};
const manifests::Keys kLocationKeys = {"name", "banner", "preview"};
const manifests::Keys kPreviewKeys = {"show", "sequences"};
const manifests::Keys kVariantKeys = {"when", "sequence"};

/// A color of a style, and what it is when the style leaves it out.
struct StyleColor
{
   const char* key;
   const char* missing;
};

constexpr std::array<StyleColor, 4> kStyleColors = {
   {{"ink", "#f8f8f8"}, {"shadow", "#303030"}, {"fill", "#284878"}, {"border", "#f8f8f8"}}};

int read_color(const json::Object& fields, const StyleColor& color, const std::string& where)
{
   json::Value given = fields.get(color.key, color.missing);

   try
   {
      return Color5::parse(given, where).bgr555();
   }
   catch (const ManifestError&)
   {
      refuse(where, " ", color.key, ": expected a #rrggbb color, got ", json::repr(given));
   }
}

PixelImage read_frame(const std::filesystem::path& path, const std::string& where)
{
   PixelImage image;

   try
   {
      image = png::read(path);
   }
   catch (const StudioError& e)
   {
      refuse(where, ": cannot read frame ", path.string(), ": ", e.what());
   }

   if (image.w != kFrameSize || image.h != kFrameSize)
   {
      refuse(where, ": a banner frame is 24x24 (3x3 tiles), not ", image.w, "x", image.h);
   }

   return image;
}

/// Cuts a frame image into nine tiles.
/// @param palette  the ink, shadow and fill; the frame's own colors are added
std::vector<Tile> cut_frame(const std::filesystem::path& path, std::vector<int>& palette, const std::string& where)
{
   PixelImage image = read_frame(path, where);
   std::vector<Tile> tiles(kFrameTiles * kFrameTiles);

   for (int at = 0; at < kFrameSize * kFrameSize; at++)
   {
      std::optional<Color5> color = image.color_at(static_cast<size_t>(at));

      if (!color)
      {
         continue;
      }

      // Two equal colors of the style share the later one's place, as in the engine's tool.
      auto known = std::find(palette.rbegin(), palette.rend(), color->bgr555());
      ptrdiff_t index = palette.rend() - known;

      if (known == palette.rend())
      {
         if (palette.size() >= static_cast<size_t>(kPaletteColors))
         {
            refuse(where, ": frame ", path.string(), " has more than ", kPaletteColors,
                   " colors (ink, shadow and fill included)");
         }

         palette.push_back(color->bgr555());
         index = static_cast<ptrdiff_t>(palette.size());
      }

      int x = at % kFrameSize;
      int y = at / kFrameSize;
      Tile& tile = tiles[static_cast<size_t>(y / Tile::kSize * kFrameTiles + x / Tile::kSize)];
      tile.pixels[static_cast<size_t>(y % Tile::kSize * Tile::kSize + x % Tile::kSize)] = static_cast<uint8_t>(index);
   }

   return tiles;
}

/// The entries of an object that may be missing, or a refusal.
json::Object read_entries(const json::Object& world, const char* key, size_t most, const char* kind)
{
   json::Value given = world.get(key, json::Object());

   if (given.object() == nullptr || given.object()->size() > most)
   {
      refuse("world ", key, ": an object of up to ", most, " ", kind);
   }

   return *given.object();
}

} // namespace

LocationCompiler::LocationCompiler(const json::Object& world, const Maps& maps, const Inputs& inputs)
   : inputs_(inputs)
{
   std::vector<std::string> transitions(kTransitions.begin(), kTransitions.end());
   transition_ = manifests::place_in(transitions, world.get("transition", kDefaultTransition));

   if (transition_ < 0)
   {
      refuse("world transition: one of ", join(transitions, ", "));
   }

   for (const auto& [name, value] : read_entries(world, "banner_styles", kMaxStyles, "styles"))
   {
      styles_.push_back(read_style(name, value));
   }

   std::vector<display_names::Shown> shown;

   for (const auto& [name, value] : read_entries(world, "locations", kMaxLocations, "locations"))
   {
      locations_.push_back(read_location(name, value));
      shown.emplace_back(message("location ", json::repr(name)), value.object()->text_or("name", ""));
   }

   if (std::optional<std::string> problem = display_names::repeated(shown);
       problem && !display_names::duplicates_allowed(world))
   {
      refuse(*problem);
   }

   for (const auto& [name, map] : maps)
   {
      if (!map.contains("location"))
      {
         continue;
      }

      const json::Value& wanted = map.get("location");
      auto found = std::ranges::find_if(locations_, [&](const Location& place) { return wanted.is(place.name); });

      if (found == locations_.end())
      {
         refuse("map ", json::repr(name), ": unknown location ", json::repr(wanted));
      }

      location_of_[name] = static_cast<int>(found - locations_.begin());
   }
}

const std::vector<BannerStyle>& LocationCompiler::styles() const
{
   return styles_;
}

const std::vector<Location>& LocationCompiler::locations() const
{
   return locations_;
}

const std::vector<uint32_t>& LocationCompiler::previews() const
{
   return previews_;
}

const std::map<std::string, int>& LocationCompiler::location_of() const
{
   return location_of_;
}

int LocationCompiler::transition() const
{
   return transition_;
}

BannerStyle LocationCompiler::read_style(const std::string& name, const json::Value& value) const
{
   std::string where = message("banner style ", json::repr(name));
   const json::Object& fields = manifests::check_keys(value, kStyleKeys, where);
   BannerStyle style{};
   style.name = name;

   for (const StyleColor& color : kStyleColors)
   {
      style.palette.push_back(read_color(fields, color, where));
   }

   style.frames = manifests::integer(fields.get("frames", kDefaultFrames), 1, kMaxFrames, where + " frames");
   style.slide = manifests::integer(fields.get("slide", kDefaultSlide), 1, kMaxSlide, where + " slide");

   // Without a frame image the banner is a box in the four colors.
   if (fields.contains("frame"))
   {
      style.palette.pop_back();
      style.tiles = cut_frame(full_path(inputs_.folder / json::words(fields.get("frame"))), style.palette, where);
   }

   style.palette.resize(kPaletteColors);
   return style;
}

Location LocationCompiler::read_location(const std::string& name, const json::Value& value)
{
   std::string where = message("location ", json::repr(name));
   const json::Object& fields = manifests::check_keys(value, kLocationKeys, where);
   const json::Value& shown = fields.get("name");

   if (shown.text() == nullptr || trimmed(*shown.text()).empty())
   {
      refuse(where, ": needs a name");
   }

   Location location{};
   location.name = name;
   bool has_field = inputs_.field != nullptr;
   location.codes = has_field ? inputs_.field->encode(shown, where) : inputs_.page.encode(shown, where, std::nullopt);
   int cells = has_field ? inputs_.field->cells(location.codes) : static_cast<int>(location.codes.size()) - 1;

   if (cells > kMaxName)
   {
      refuse(where, ": name ", json::repr(shown), " is ", cells, " characters; a banner fits ", kMaxName);
   }

   location.banner = kNoBanner;

   if (fields.contains("banner"))
   {
      const json::Value& banner = fields.get("banner");
      auto style = std::ranges::find_if(styles_, [&](const BannerStyle& s) { return banner.is(s.name); });

      if (style == styles_.end())
      {
         refuse(where, ": unknown banner style ", json::repr(banner));
      }

      location.banner = static_cast<int>(style - styles_.begin());
   }

   location.first_preview = static_cast<int>(previews_.size());
   location.is_first_visit_only = fields.contains("preview") && read_preview(fields.get("preview"),
                                                                             where + " preview");
   location.preview_count = static_cast<int>(previews_.size()) - location.first_preview;
   return location;
}

bool LocationCompiler::read_preview(const json::Value& value, const std::string& where)
{
   const json::Object& fields = manifests::check_keys(value, kPreviewKeys, where);
   json::Value show = fields.get("show", "always");

   if (!show.is("always") && !show.is("first"))
   {
      refuse(where, ": show is always or first");
   }

   const json::Array* listed = fields.array("sequences");

   if (listed == nullptr || listed->empty() || listed->size() > kMaxPreviews)
   {
      refuse(where, ": sequences must list 1-", kMaxPreviews, " entries");
   }

   for (size_t i = 0; i < listed->size(); i++)
   {
      std::string at = message(where, " ", i + 1);
      const json::Object& variant = manifests::check_keys((*listed)[i], kVariantKeys, at);
      previews_.push_back(read_when(variant.get("when"), at));
      std::filesystem::path path = full_path(inputs_.folder / json::words(variant.get("sequence", "")));
      json::Value sequence = inputs_.sources.load(path, at);

      try
      {
         SequenceCompiler compiled(sequence, &inputs_.page);
      }
      catch (const ManifestError& e)
      {
         refuse(at, ": ", path.filename().string(), " does not compile: ", e.what());
      }
   }

   return show.is("first");
}

uint32_t LocationCompiler::read_when(const json::Value& value, const std::string& where) const
{
   uint32_t mask = 0;
   json::Array names = value.text() != nullptr ? json::Array{value}
                                               : value.array() != nullptr ? *value.array() : json::Array();

   for (const json::Value& name : names)
   {
      int bit = manifests::place_in(inputs_.conditions, name);

      if (bit < 0)
      {
         refuse(where, ": unknown condition ", json::repr(name), " (world encounter_conditions)");
      }

      mask |= uint32_t{1} << bit;
   }

   return mask;
}

} // namespace jasper
