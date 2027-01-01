/// @file
/// The questions of an import of sprite images: size, fit, transparency and time.
#pragma once

#include <string>

#include "assets/images/image_fit.h"
#include "assets/sprites/sprite_steps.h"
#include "compilers/images.h"
#include "panels/panel.h"

namespace jasper
{

class SpriteImportForm : public Panel
{
public:
   /// What is asked.
   struct Asked
   {
      std::string key = {};     ///< The key proposed for a new sprite (empty: the images go into one that exists).
      bool has_time = true;     ///< Whether the frames' time is asked.
   };

   /// @param first  the first image, whose size is proposed
   SpriteImportForm(const PixelImage& first, const Asked& asked);

   /// The new sprite's key and size.
   ///@{
   const std::string& key() const;
   SpriteSize size() const;
   ///@}

   /// Display frames each image shows.
   int duration() const;

   /// Makes an image ready for a sprite of a size.
   PixelImage prepare(const PixelImage& image, SpriteSize size) const;

   Node view() override;

private:
   Asked asked_;
   std::string key_;
   SpriteSize size_;
   image_fit::Mode mode_ = image_fit::Mode::Center;
   image_fit::Transparency transparency_ = image_fit::Transparency::Alpha;
   Rgb color_;
   int duration_ = sprite_steps::kDefaultDuration;
};

/// @name A choice of a sprite's size
///@{
/// The sizes as lists show them.
std::vector<std::string> sprite_size_names();

/// The place of a size among them, or -1.
int place_of_size(SpriteSize size);
///@}

} // namespace jasper
