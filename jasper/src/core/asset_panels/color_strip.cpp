/// @file
/// See color_strip.h.
#include "asset_panels/color_strip.h"

#include <algorithm>

namespace jasper
{

Node color_strip(const std::vector<Rgb>& colors, std::function<void(size_t place)> click)
{
   constexpr int kSide = 22;
   int count = static_cast<int>(colors.size());
   PixelImage strip = PixelImage::blank(std::max(1, count), 1);

   for (size_t i = 0; i < colors.size(); i++)
   {
      strip.set(i, colors[i]);
   }

   PictureNode picture = {.image = std::make_shared<const PixelImage>(std::move(strip)), .zoom = kSide,
                          .line_step = 1};

   if (click)
   {
      picture.on_event = [click = std::move(click), count](const PictureEvent& event)
      {
         if (event.kind == PictureEvent::Kind::Press && event.x >= 0 && event.x < count)
         {
            click(static_cast<size_t>(event.x));
         }
      };
   }

   return {std::move(picture)};
}

} // namespace jasper
