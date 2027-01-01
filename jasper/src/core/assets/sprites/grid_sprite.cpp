/// @file
/// See grid_sprite.h.
#include "assets/sprites/grid_sprite.h"

#include <algorithm>

#include "assets/asset_list.h"
#include "compilers/assets/direction_grid.h"
#include "compilers/assets/sprite_compiler.h"
#include "errors.h"
#include "json/json_text.h"

namespace jasper::grid_sprite
{

bool is_grid(const json::Object& asset)
{
   return asset.get("layout").is(direction_grid::kLayout);
}

bool is_sheet(const json::Object& grid)
{
   return grid.child("grid") != nullptr;
}

size_t columns(const json::Object& grid)
{
   if (is_sheet(grid))
   {
      return static_cast<size_t>(grid.integer("columns", direction_grid::kMirroredColumns));
   }

   const json::Array* cells = grid.array("grid");
   const json::Array* first = cells != nullptr && !cells->empty() ? (*cells)[0].array() : nullptr;
   return first != nullptr ? first->size() : direction_grid::kMirroredColumns;
}

bool right_mirrors_left(const json::Object& grid)
{
   return columns(grid) == direction_grid::kMirroredColumns;
}

std::vector<std::string> rows(const json::Object& grid)
{
   std::vector<std::string> names;

   if (const json::Array* given = grid.array("rows"))
   {
      std::ranges::transform(*given, std::back_inserter(names), json::words);
   }

   return names;
}

std::vector<const json::Object*> animations(const json::Object& grid)
{
   return grid.objects("animations");
}

std::optional<size_t> compiled_index(const json::Object& grid, size_t animation, const std::string& direction)
{
   std::vector<const json::Object*> all = animations(grid);
   size_t place = 0;

   for (size_t i = 0; i < std::max<size_t>(1, all.size()); i++)
   {
      // An animation that names no direction is compiled for each.
      const std::string* only = i < all.size() ? all[i]->text("direction") : nullptr;

      for (const std::string& shown : only != nullptr ? std::vector{*only} : direction_grid::kDirections)
      {
         if (i == animation && shown == direction)
         {
            return place;
         }

         place++;
      }
   }

   return std::nullopt;
}

std::vector<Shown> timeline(const CompiledSprite& sprite, size_t index)
{
   const CompiledAnimation& animation = sprite.animations.at(index);
   std::vector<Shown> shown;

   for (size_t i = 0; i < animation.frames.size(); i++)
   {
      int flips = animation.flips && !animation.flips->empty() ? (*animation.flips)[i] : 0;
      int duration = animation.durations && !animation.durations->empty() ? (*animation.durations)[i]
                                                                          : animation.period;
      shown.insert(shown.end(), static_cast<size_t>(std::max(0, duration)), {animation.frames[i], flips});
   }

   return shown;
}

std::pair<std::shared_ptr<const CompiledSprite>, std::optional<std::string>>
cell_frames(const Document& manifest, const std::string& key)
{
   try
   {
      direction_grid::Expanded plain = direction_grid::expand(asset_list::get(manifest.data(), key), key);
      const json::Object* palettes = manifest.data().child("palettes");
      AssetInput input(manifest.path().parent_path(), &manifest.pending_images());
      CompiledSprite sprite = sprites::compile(plain.sprite, palettes != nullptr ? *palettes : json::Object(), input,
                                               key);
      return {std::make_shared<const CompiledSprite>(std::move(sprite)), std::nullopt};
   }
   catch (const DocumentError&)
   {
      throw;
   }
   catch (const StudioError& e)
   {
      return {nullptr, e.what()};
   }
}

} // namespace jasper::grid_sprite
