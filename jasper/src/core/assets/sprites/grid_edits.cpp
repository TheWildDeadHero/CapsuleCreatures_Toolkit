/// @file
/// See grid_edits.h.
#include "assets/sprites/grid_edits.h"

#include <algorithm>
#include <array>
#include <filesystem>
#include <numeric>
#include <set>

#include "assets/asset_list.h"
#include "assets/images/image_fit.h"
#include "assets/sprites/grid_sheet.h"
#include "assets/sprites/grid_sprite.h"
#include "compilers/assets/direction_grid.h"
#include "documents/document_images.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

/// @name Keys of a grid and of its animations
///@{
constexpr const char* kGrid = "grid";
constexpr const char* kRows = "rows";
constexpr const char* kColumns = "columns";
constexpr const char* kAnimations = "animations";
constexpr const char* kPeriod = "period";
constexpr const char* kDurations = "durations";
///@}

/// The rows and colors of a new grid.
const std::vector<std::string> kNewRows = {"stand", "step_a", "step_b"};
const std::vector<std::string> kNewPalette = {"#f0c8a0", "#3060c0", "#203070", "#202020"};

/// @name Shapes that stand at their left edge, and at their middle
///@{
const std::set<std::string> kBoxShapes = {"rect", "frame", "vgradient", "stripes", "checker", "dots"};
const std::set<std::string> kRoundShapes = {"circle", "ring", "ellipse"};
///@}

std::vector<std::string> rows_of(const json::Object& animation)
{
   return grid_sprite::rows(animation);
}

/// Changes every animation of a grid.
template <typename Change>
void change_animations(json::Object& grid, const Change& change)
{
   json::Array* all = grid.edit_array(kAnimations);

   for (size_t i = 0, number = 0; all != nullptr && i < all->size(); i++)
   {
      if (json::Object* animation = all->edit(i).edit_object())
      {
         change(*animation, number++);
      }
   }
}

size_t place_of(const std::vector<std::string>& names, const std::string& name)
{
   int place = index_of(names, name);

   if (place < 0)
   {
      throw DocumentError(message("no row ", json::repr(name)));
   }

   return static_cast<size_t>(place);
}

void refuse_taken(const std::vector<std::string>& names, const std::string& name)
{
   if (contains(names, name))
   {
      throw DocumentError(message("the grid has a row ", json::repr(name), " already"));
   }
}

void take_row_out(json::Object& animation, size_t number, const std::string& name)
{
   std::vector<std::string> shown = rows_of(animation);

   if (std::ranges::all_of(shown, [&](const std::string& row) { return row == name; }))
   {
      throw DocumentError(message("animation ", number, " shows only row ", json::repr(name), "; change it first"));
   }

   if (const json::Array* durations = animation.array(kDurations))
   {
      json::Array kept;

      for (size_t i = 0; i < std::min(durations->size(), shown.size()); i++)
      {
         if (shown[i] != name)
         {
            kept.add((*durations)[i]);
         }
      }

      animation.set(kDurations, kept);
   }

   std::erase(shown, name);
   animation.set(kRows, json::Array::of(shown));
}

void mirror_shape(json::Object& shape, int w)
{
   std::string kind = shape.text_or("shape", "");
   const int64_t* x = shape.get("x").integer();
   const int64_t* width = shape.get("w").integer();
   const int64_t* center = shape.get("cx").integer();

   if (kBoxShapes.contains(kind) && x != nullptr && width != nullptr)
   {
      shape.set("x", w - *x - *width);
   }
   else if (kRoundShapes.contains(kind) && center != nullptr)
   {
      // Pixel columns mirror as x -> width - 1 - x.
      shape.set("cx", w - 1 - *center);
   }
   else if (const json::Array* colors = shape.array("colors"); kind == "hgradient" && colors != nullptr)
   {
      json::Array reversed = *colors;
      std::ranges::reverse(reversed.edit_all());
      shape.set("x", w - shape.integer("x", 0) - shape.integer("w", w));
      shape.set("colors", reversed);
   }
}

} // namespace

GridEdits::GridEdits(Document& manifest, AssetRules rules) :
   manifest_(manifest), rules_(std::move(rules))
{
}

void GridEdits::check(const json::Object& grid) const
{
   if (AssetReport report = asset_checks::compile(manifest_, grid, rules_); report.error)
   {
      throw DocumentError(*report.error);
   }
}

template <typename Change>
void GridEdits::change(const std::string& key, const Change& edit)
{
   json::Object grid = asset_list::get(manifest_.data(), key);

   if (!grid_sprite::is_grid(grid))
   {
      throw DocumentError(message(key, " is not a direction grid"));
   }

   edit(grid);
   check(grid);
   asset_list::edit(manifest_, key) = grid;
}

void GridEdits::create(const std::string& key, SpriteSize size, std::vector<std::string> rows, bool is_mirrored)
{
   if (rows.empty())
   {
      rows = kNewRows;
   }

   size_t columns = is_mirrored ? direction_grid::kMirroredColumns : direction_grid::kDirections.size();
   json::Array row = json::Array::repeat(json::Object{{"shapes", json::Array()}}, columns);
   json::Array animations = {json::Object{{kRows, json::Array{rows.front()}}, {kPeriod, 1}}};

   if (rows.size() > 1)
   {
      // The walk shows the steps, then the standing row.
      std::vector<std::string> walk(rows.begin() + 1, rows.end());
      walk.push_back(rows.front());
      animations.add(json::Object{{kRows, json::Array::of(walk)}, {kPeriod, kNewPeriod}});
   }

   json::Object grid = {{"key", key}, {"kind", "sprite"}, {"width", size.w}, {"height", size.h},
                        {"palette", json::Array::of(kNewPalette)}, {"layout", direction_grid::kLayout},
                        {kRows, json::Array::of(rows)}, {kGrid, json::Array::repeat(row, rows.size())},
                        {kAnimations, animations}};
   check(grid);
   asset_list::add(manifest_, grid);
}

size_t GridEdits::set_right_mirrors_left(const std::string& key, bool is_on)
{
   size_t lost = 0;
   change(key, [&](json::Object& grid)
   {
      if (grid_sprite::right_mirrors_left(grid) == is_on)
      {
         return;
      }

      if (grid_sprite::is_sheet(grid))
      {
         lost = mirror_sheet(grid, is_on);
         return;
      }

      int w = sprite_steps::size_of(grid).w;
      json::Array changed;

      for (const json::Value& row : *grid.array(kGrid))
      {
         if (row.array() == nullptr)
         {
            continue;
         }

         std::vector<json::Value> cells(row.array()->begin(), row.array()->end());

         if (is_on)
         {
            cells.resize(std::min(cells.size(), direction_grid::kMirroredColumns));
         }
         else
         {
            cells.push_back(mirrored_frame(cells.at(direction_grid::kMirroredFrom), w));
         }

         changed.add(json::Array(std::move(cells)));
      }

      lost = is_on ? changed.size() : 0;
      grid.set(kGrid, changed);
   });
   return lost;
}

void GridEdits::rename_row(const std::string& key, const std::string& old, const std::string& name)
{
   change(key, [&](json::Object& grid)
   {
      std::vector<std::string> names = grid_sprite::rows(grid);

      if (!contains(names, old))
      {
         throw DocumentError(message("no row ", json::repr(old), " (rows: ", join(names, ", "), ")"));
      }

      if (name != old)
      {
         refuse_taken(names, name);
      }

      std::ranges::replace(names, old, name);
      grid.set(kRows, json::Array::of(names));
      change_animations(grid, [&](json::Object& animation, size_t)
      {
         std::vector<std::string> shown = rows_of(animation);
         std::ranges::replace(shown, old, name);
         animation.set(kRows, json::Array::of(shown));
      });
   });
}

void GridEdits::add_row(const std::string& key, const std::string& name, const std::optional<std::string>& copied)
{
   change(key, [&](json::Object& grid)
   {
      std::vector<std::string> names = grid_sprite::rows(grid);
      refuse_taken(names, name);
      size_t source = copied ? place_of(names, *copied) : names.size() - 1;
      std::vector<size_t> order(names.size());
      std::iota(order.begin(), order.end(), size_t{0});
      order.push_back(source);
      arrange(grid, order);
      names.push_back(name);
      grid.set(kRows, json::Array::of(names));
   });
}

void GridEdits::remove_row(const std::string& key, const std::string& name)
{
   change(key, [&](json::Object& grid)
   {
      std::vector<std::string> names = grid_sprite::rows(grid);
      size_t removed = place_of(names, name);
      change_animations(grid, [&](json::Object& animation, size_t number) { take_row_out(animation, number, name); });
      std::vector<size_t> order(names.size());
      std::iota(order.begin(), order.end(), size_t{0});
      std::erase(order, removed);
      arrange(grid, order);
      names.erase(names.begin() + static_cast<ptrdiff_t>(removed));
      grid.set(kRows, json::Array::of(names));
   });
}

void GridEdits::move_row(const std::string& key, const std::string& name, int delta)
{
   change(key, [&](json::Object& grid)
   {
      std::vector<std::string> names = grid_sprite::rows(grid);
      size_t from = place_of(names, name);
      auto to = static_cast<ptrdiff_t>(from) + delta;

      if (to < 0 || to >= static_cast<ptrdiff_t>(names.size()))
      {
         return;
      }

      std::vector<size_t> order(names.size());
      std::iota(order.begin(), order.end(), size_t{0});
      std::swap(order[from], order[static_cast<size_t>(to)]);
      arrange(grid, order);
      std::swap(names[from], names[static_cast<size_t>(to)]);
      grid.set(kRows, json::Array::of(names));
   });
}

size_t GridEdits::add_animation(const std::string& key, const json::Object& animation)
{
   size_t index = 0;
   change(key, [&](json::Object& grid)
   {
      json::Array& all = grid.array_or_new(kAnimations);
      index = all.size();
      all.add(animation);
   });
   return index;
}

void GridEdits::set_animation(const std::string& key, size_t index, const Fields& fields)
{
   const manifests::Keys& known = direction_grid::kAnimationKeys;
   std::set<std::string> unknown;

   for (const auto& [name, value] : fields)
   {
      if (!known.contains(name))
      {
         unknown.insert(name);
      }
   }

   if (!unknown.empty())
   {
      throw DocumentError(message("a grid animation has ", join({known.begin(), known.end()}, ", "), ", not ",
                                  join({unknown.begin(), unknown.end()}, ", ")));
   }

   change(key, [&](json::Object& grid)
   {
      if (index >= grid_sprite::animations(grid).size())
      {
         throw DocumentError(message("no animation ", index));
      }

      change_animations(grid, [&](json::Object& animation, size_t number)
      {
         if (number != index)
         {
            return;
         }

         for (const auto& [name, value] : fields)
         {
            if (value.is_null())
            {
               animation.remove(name);
               continue;
            }

            animation.set(name, value);

            // An animation has one period or a duration for each row.
            if (name == kDurations || name == kPeriod)
            {
               animation.remove(name == kDurations ? kPeriod : kDurations);
            }
         }
      });
   });
}

void GridEdits::remove_animation(const std::string& key, size_t index)
{
   change(key, [&](json::Object& grid)
   {
      if (size_t count = grid_sprite::animations(grid).size(); count <= 1)
      {
         throw DocumentError("a sprite keeps one animation");
      }
      else if (index >= count)
      {
         throw DocumentError(message("no animation ", index));
      }

      grid.edit_array(kAnimations)->remove_at(index);
   });
}

void GridEdits::arrange(json::Object& grid, const std::vector<size_t>& order) const
{
   if (grid_sprite::is_sheet(grid))
   {
      grid_sheet::Blocks blocks = grid_sheet::read(manifest_, grid);
      grid_sheet::Blocks arranged;
      std::ranges::transform(order, std::back_inserter(arranged), [&](size_t row) { return blocks.at(row); });
      grid_sheet::write(manifest_, grid, arranged);
      return;
   }

   json::Array arranged;
   std::ranges::for_each(order, [&](size_t row) { arranged.add((*grid.array(kGrid))[row]); });
   grid.set(kGrid, arranged);
}

size_t GridEdits::mirror_sheet(json::Object& grid, bool is_on) const
{
   grid_sheet::Blocks blocks = grid_sheet::read(manifest_, grid);
   int w = sprite_steps::size_of(grid).w;
   size_t lost = 0;

   for (std::vector<grid_sheet::Block>& row : blocks)
   {
      grid_sheet::Block mirrored = grid_sheet::mirrored(row.at(direction_grid::kMirroredFrom), w);

      if (is_on)
      {
         lost += row.back() != mirrored ? 1 : 0;
         row.resize(direction_grid::kMirroredColumns);
      }
      else
      {
         row.push_back(std::move(mirrored));
      }
   }

   if (is_on)
   {
      grid.remove(kColumns);
   }
   else
   {
      grid.set(kColumns, static_cast<int64_t>(direction_grid::kDirections.size()));
   }

   grid_sheet::write(manifest_, grid, blocks);
   return lost;
}

json::Value GridEdits::mirrored_frame(const json::Value& value, int w)
{
   if (value.object() == nullptr)
   {
      return value;
   }

   json::Object frame = *value.object();
   const std::string* path = frame.text("image");

   if (json::Array* shapes = frame.edit_array("shapes"))
   {
      for (size_t i = 0; i < shapes->size(); i++)
      {
         if (json::Object* shape = shapes->edit(i).edit_object())
         {
            mirror_shape(*shape, w);
         }
      }
   }
   else if (path != nullptr && !frame.get("indexed").is_truthy())
   {
      if (std::optional<PixelImage> image = document_images::read(manifest_, *path))
      {
         std::string stem = std::filesystem::path(*path).stem().string() + "_right";
         std::string relative = document_images::unique_path(manifest_, "frames", stem);
         manifest_.add_image(relative, image_fit::flip(*image, true, false));
         frame.set("image", relative);
      }
   }

   return frame;
}

} // namespace jasper
