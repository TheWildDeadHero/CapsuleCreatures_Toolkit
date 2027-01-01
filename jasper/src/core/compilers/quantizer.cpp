/// @file
/// See quantizer.h.
#include "compilers/quantizer.h"

#include <algorithm>
#include <map>
#include <utility>

namespace jasper::quantizer
{

namespace
{

/// The channels of a color, in the order they are looked at.
constexpr int Color5::* kChannels[] = {&Color5::r, &Color5::g, &Color5::b};

/// A color and how many pixels have it.
struct Counted
{
   Color5 color;
   int64_t count = 0;
};

using Box = std::vector<Counted>;

int64_t pixels_of(const Box& box)
{
   int64_t total = 0;

   for (const Counted& entry : box)
   {
      total += entry.count;
   }

   return total;
}

int width_of(const Box& box, int Color5::* channel)
{
   auto [lowest, highest] = std::minmax_element(box.begin(), box.end(), [&](const Counted& a, const Counted& b)
   {
      return a.color.*channel < b.color.*channel;
   });

   return highest->color.*channel - lowest->color.*channel;
}

/// Cuts a box along a channel where half its pixels have been passed.
/// @return the second part; the box keeps the first
Box split(Box& box, int Color5::* channel)
{
   std::stable_sort(box.begin(), box.end(), [&](const Counted& a, const Counted& b)
   {
      return std::pair(a.color.*channel, a.color) < std::pair(b.color.*channel, b.color);
   });

   int64_t total = pixels_of(box);
   int64_t passed = 0;
   size_t cut = 1;

   for (size_t i = 0; i + 1 < box.size(); i++)
   {
      passed += box[i].count;
      cut = i + 1;

      if (passed + passed >= total)
      {
         break;
      }
   }

   auto at = box.begin() + static_cast<std::ptrdiff_t>(cut);
   Box second(at, box.end());
   box.erase(at, box.end());
   return second;
}

/// The weighted average color of a box, rounded to the nearest.
Color5 average(const Box& box)
{
   int64_t total = pixels_of(box);
   Color5 mean;

   for (int Color5::* channel : kChannels)
   {
      int64_t sum = 0;

      for (const Counted& entry : box)
      {
         sum += entry.color.*channel * entry.count;
      }

      mean.*channel = static_cast<int>((sum + (total >> 1)) / total);
   }

   return mean;
}

std::vector<Color5> median_cut(Box colors)
{
   std::vector<Box> boxes = {std::move(colors)};

   while (boxes.size() < kPaletteColors)
   {
      // The box whose widest channel, weighted by pixel count, is largest is split.
      size_t best = 0;
      int Color5::* best_channel = nullptr;
      int64_t best_score = 0;

      for (size_t i = 0; i < boxes.size(); i++)
      {
         for (int Color5::* channel : kChannels)
         {
            int64_t score = width_of(boxes[i], channel) * pixels_of(boxes[i]);

            if (score > best_score)
            {
               best = i;
               best_channel = channel;
               best_score = score;
            }
         }
      }

      if (best_channel == nullptr)
      {
         break;
      }

      Box second = split(boxes[best], best_channel);
      boxes.insert(boxes.begin() + static_cast<std::ptrdiff_t>(best) + 1, std::move(second));
   }

   std::vector<Color5> palette;
   std::transform(boxes.begin(), boxes.end(), std::back_inserter(palette), average);
   return palette;
}

/// The palette entry (from 1) closest to a color; ties go to the lower entry.
uint8_t nearest(Color5 color, const std::vector<Color5>& palette)
{
   auto best = std::min_element(palette.begin(), palette.end(), [&](Color5 a, Color5 b)
   {
      return color.distance(a) < color.distance(b);
   });

   return static_cast<uint8_t>(best - palette.begin() + 1);
}

} // namespace

std::vector<Color5> make_palette(const std::vector<const PixelImage*>& images)
{
   Box colors;
   std::map<Color5, size_t> position;

   for (const PixelImage* image : images)
   {
      for (size_t pixel = 0; pixel < image->count(); pixel++)
      {
         if (std::optional<Color5> color = image->color_at(pixel))
         {
            auto [found, is_new] = position.try_emplace(*color, colors.size());

            if (is_new)
            {
               colors.push_back({*color, 0});
            }

            colors[found->second].count++;
         }
      }
   }

   if (colors.empty())
   {
      return {Color5{}};
   }

   if (colors.size() > kPaletteColors)
   {
      return median_cut(std::move(colors));
   }

   std::vector<Color5> palette;
   std::transform(colors.begin(), colors.end(), std::back_inserter(palette), [](const Counted& c) { return c.color; });
   return palette;
}

IndexedImage index_image(const PixelImage& image, const std::vector<Color5>& palette)
{
   IndexedImage result = {image.w, image.h, std::vector<uint8_t>(image.count())};
   std::map<Color5, uint8_t> known;

   for (size_t pixel = 0; pixel < image.count(); pixel++)
   {
      if (std::optional<Color5> color = image.color_at(pixel))
      {
         auto found = known.find(*color);

         if (found == known.end())
         {
            found = known.emplace(*color, nearest(*color, palette)).first;
         }

         result.indices[pixel] = found->second;
      }
   }

   return result;
}

} // namespace jasper::quantizer
