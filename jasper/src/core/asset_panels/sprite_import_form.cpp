/// @file
/// See sprite_import_form.h.
#include "asset_panels/sprite_import_form.h"

#include <algorithm>

#include "text.h"

namespace jasper
{

namespace
{

/// The color many tools paint transparent pixels in.
constexpr Rgb kUsualTransparent = {255, 0, 255};

} // namespace

std::vector<std::string> sprite_size_names()
{
   std::vector<std::string> names;
   std::ranges::transform(sprite_steps::sizes(), std::back_inserter(names), &SpriteSize::text);
   return names;
}

int place_of_size(SpriteSize size)
{
   const std::vector<SpriteSize>& sizes = sprite_steps::sizes();
   auto found = std::ranges::find(sizes, size);
   return found != sizes.end() ? static_cast<int>(found - sizes.begin()) : -1;
}

SpriteImportForm::SpriteImportForm(const PixelImage& first, const Asked& asked) :
   asked_(asked), key_(asked.key), size_(sprite_steps::smallest_size(first.w, first.h)), color_(kUsualTransparent)
{
}

const std::string& SpriteImportForm::key() const
{
   return key_;
}

SpriteSize SpriteImportForm::size() const
{
   return size_;
}

int SpriteImportForm::duration() const
{
   return duration_;
}

PixelImage SpriteImportForm::prepare(const PixelImage& image, SpriteSize size) const
{
   return image_fit::prepare(image, size.w, size.h, mode_, transparency_, color_);
}

Node SpriteImportForm::view()
{
   std::vector<Node> items;

   if (!asked_.key.empty())
   {
      items.push_back(nodes::text("Sprite key", key_, [this](const std::string& text) { key_ = trimmed(text); }));
      items.push_back(nodes::choice_at("Size", sprite_size_names(), place_of_size(size_), [this](int place)
      {
         size_ = sprite_steps::sizes().at(static_cast<size_t>(place));
         refresh();
      }));
   }

   items.push_back(nodes::choice_at("Other sizes", {"Keep pixels 1:1 (centre, crop or pad)",
                                                    "Scale to fit, sharp (pixel art)",
                                                    "Scale to fit, smooth (reduce artwork)"},
                                    static_cast<int>(mode_), [this](int place)
   {
      mode_ = static_cast<image_fit::Mode>(place);
      refresh();
   }));
   items.push_back(nodes::choice_at("Transparency", {"Use the file's transparency",
                                                     "Top-left pixel's color is transparent",
                                                     "This color is transparent:"},
                                    static_cast<int>(transparency_), [this](int place)
   {
      transparency_ = static_cast<image_fit::Transparency>(place);
      refresh();
   }));
   items.push_back(nodes::row({
      nodes::text("Transparent color", color_.text(), [this](const std::string& text)
      {
         // What is no color leaves the one there was.
         color_ = Rgb::parse(trimmed(text)).value_or(color_);
         refresh();
      }),
      nodes::swatch(color_),
   }).with({.enabled = transparency_ == image_fit::Transparency::Color}));

   if (asked_.has_time)
   {
      items.push_back(nodes::row({
         nodes::number("Each frame shows for (frames)", duration_, 1, sprite_steps::kMaxDuration,
                       [this](int64_t frames)
         {
            duration_ = static_cast<int>(frames);
            refresh();
         }),
         nodes::label(message("= ", sprite_steps::frames_to_ms(duration_), " ms")).with({.key = "time"}),
      }));
   }

   return nodes::column(std::move(items));
}

} // namespace jasper
