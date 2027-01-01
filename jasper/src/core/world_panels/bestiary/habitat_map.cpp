/// @file
/// See habitat_map.h.
#include "world_panels/bestiary/habitat_map.h"

#include <algorithm>

#include "collections.h"
#include "drawing/map_overview.h"
#include "drawing/pixel_drawing.h"
#include "numbers.h"
#include "text.h"
#include "world_panels/bestiary/bestiary_panel.h"

namespace jasper
{

namespace
{

constexpr int kSide = 96;
constexpr int kFrame = 4;
constexpr int kRoom = kSide - kFrame - kFrame;
constexpr size_t kAcross = 5;
constexpr int kTintStrength = 110;   ///< Out of PixelImage::kOpaque, like the next.
constexpr int kDimmed = 89;
constexpr size_t kDrawnAtOnce = 8;
constexpr double kDrawInterval = 0.001;   ///< Seconds.
constexpr Rgb kBackground = {30, 30, 34};
constexpr Rgb kListedColor = {80, 160, 220};
constexpr Rgb kTierColors[] = {{40, 170, 70}, {230, 180, 30}, {220, 90, 40}, {170, 60, 190}, {60, 120, 230}};

/// Draws a map's picture as large as fits inside the frame.
void draw_scaled(PixelImage& image, const PixelImage& picture, int strength)
{
   int longest = std::max(picture.w, picture.h);
   int w = std::max(1, picture.w * kRoom / longest);
   int h = std::max(1, picture.h * kRoom / longest);
   int left = (kSide - w) / kHalves;
   int top = (kSide - h) / kHalves;

   for (Cell pixel : CellArea{0, 0, w, h}.cells())
   {
      auto from = static_cast<size_t>(pixel.y * picture.h / h * picture.w + pixel.x * picture.w / w) *
                  PixelImage::kPixelBytes;
      Rgb color = {picture.rgba[from], picture.rgba[from + PixelImage::kGreen], picture.rgba[from + PixelImage::kBlue]};
      map_overview::blend(image, static_cast<size_t>((top + pixel.y) * kSide + left + pixel.x), color, strength);
   }
}

PixelImage paint(const std::optional<PixelImage>& picture, bool is_listed, Rgb color)
{
   PixelImage image = PixelImage::blank(kSide, kSide);
   pixel_drawing::fill(image, {0, 0, kSide, kSide}, kBackground);

   if (picture && picture->count() > 0)
   {
      draw_scaled(image, *picture, is_listed ? int{PixelImage::kOpaque} : kDimmed);
   }

   if (is_listed)
   {
      for (size_t pixel = 0; pixel < image.count(); pixel++)
      {
         map_overview::blend(image, pixel, color, kTintStrength);
      }

      for (int i = 0; i < kFrame; i++)
      {
         pixel_drawing::frame(image, {i, i, kSide - i - i, kSide - i - i}, color);
      }
   }

   return image;
}

} // namespace

Rgb tier_color(const std::optional<int>& tier)
{
   return tier ? kTierColors[static_cast<size_t>(*tier) % std::size(kTierColors)] : kListedColor;
}

HabitatMap::HabitatMap(BestiaryPanel& panel) : panel_(panel)
{
}

void HabitatMap::stop()
{
   if (waiting_ != nullptr)
   {
      waiting_->cancel();
      waiting_.reset();
   }
}

Node HabitatMap::view(const Bestiary& bestiary, const std::string& key,
                      const std::optional<bestiary_views::HabitatView>& habitat)
{
   OrderedMap<std::optional<int>> listed =
      key.empty() || !habitat ? OrderedMap<std::optional<int>>() : bestiary_views::map_tiers(bestiary, key);
   std::vector<std::string> tiers = names_in(bestiary.tiers());
   draw_some(bestiary);
   std::vector<Node> tiles;

   for (const std::string& map : bestiary.map_names())
   {
      const std::optional<int>* tier = listed.find(map);
      tiles.push_back(tile(map, tier != nullptr ? Listing{true, *tier} : Listing(), tiers));
   }

   return nodes::column({
      nodes::scroll(nodes::rows(tiles, kAcross).with({.key = "maps"})).with({.fills = true}),
      legend(tiers, habitat && habitat->is_hidden),
      nodes::label("A map is tinted by the entry's most common tier among the areas it is in; the others are dimmed.",
                   TextStyle::Muted),
   }).with({.fills = true});
}

Node HabitatMap::legend(const std::vector<std::string>& tiers, bool is_hidden)
{
   std::vector<Node> items;

   for (const std::string& tier : tiers)
   {
      items.push_back(nodes::swatch(tier_color(count_of(items) / kHalves)));
      items.push_back(nodes::label(tier));
   }

   items.push_back(nodes::swatch(tier_color({})));
   items.push_back(nodes::label(tiers.empty() ? "in the habitat" : "in the habitat, no tier (added)"));
   return nodes::column({
      is_hidden ? std::optional(nodes::label("The habitat is hidden: no map is tinted.").with({.key = "hidden note"}))
                : std::nullopt,
      nodes::row(std::move(items)).with({.key = "legend"}),
   });
}

Node HabitatMap::tile(const std::string& map, const Listing& listing, const std::vector<std::string>& tiers)
{
   std::string what = !listing.is_listed                                   ? "not in the habitat"
                    : listing.tier && *listing.tier < count_of(tiers) ? "tier " + at(tiers, *listing.tier)
                                                                      : "in the habitat";
   static const std::optional<PixelImage> kNoPicture;
   auto drawn = pictures_.find(map);
   std::shared_ptr<const PixelImage> image;

   if (drawn == pictures_.end())
   {
      image = std::make_shared<PixelImage>(paint(kNoPicture, listing.is_listed, tier_color(listing.tier)));
   }
   else
   {
      std::shared_ptr<const PixelImage>& kept = drawn->second.tinted[listing];

      if (kept == nullptr)
      {
         kept = std::make_shared<PixelImage>(
            paint(drawn->second.plain, listing.is_listed, tier_color(listing.tier)));
      }

      image = kept;
   }

   return nodes::column({
      Node{PictureNode{.image = std::move(image)}}.with({.key = "map " + map, .tip = message(map, ": ", what)}),
      nodes::label(map),
   });
}

void HabitatMap::draw_some(const Bestiary& bestiary)
{
   World& world = bestiary.world();

   // The bestiary's own changes don't change a map.
   std::vector<std::string> files = kept(split(world.state(), ','), [&](const std::string& file)
   {
      return !file.ends_with(":0") && !file.starts_with(bestiary.document().path().string() + ":") &&
             !file.starts_with(bestiary.project().path().string() + ":");
   });

   if (std::string state = join(files, ","); drawn_ != state)
   {
      pictures_.clear();
      drawn_ = state;
   }

   std::vector<std::string> missing =
      kept(world.map_names(), [&](const std::string& map) { return !pictures_.contains(map); });

   for (size_t i = 0; i < std::min(missing.size(), kDrawnAtOnce); i++)
   {
      Picture& picture = pictures_[missing[i]];

      if (std::shared_ptr<const CompiledMap> map = world.compiled_map(missing[i]).value)
      {
         picture.plain = map_overview::draw(*map);
      }
   }

   stop();

   if (missing.size() > kDrawnAtOnce)
   {
      waiting_ = panel_.wait(kDrawInterval, [this] { panel_.refresh(); });
   }
}

} // namespace jasper
