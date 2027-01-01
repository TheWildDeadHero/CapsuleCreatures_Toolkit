/// @file
/// See grid_panel.h.
#include "asset_panels/grid_panel.h"

#include <algorithm>

#include "assets/asset_list.h"
#include "assets/images/image_fit.h"
#include "assets/sprites/grid_sprite.h"
#include "assets/sprites/sprite_picture.h"
#include "assets/sprites/sprite_steps.h"
#include "compilers/assets/direction_grid.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr const char* kAllDirections = "all four directions";
constexpr const char* kDurations = "durations";
constexpr const char* kPeriod = "period";
constexpr int kCellZoom = 2;
constexpr int kWalkZoom = 3;

/// Pixels between the frames of a row.
constexpr int kGap = 4;

/// The names of a text with commas.
std::vector<std::string> names_in(const std::string& text)
{
   std::vector<std::string> names;

   for (const std::string& part : split(text, ','))
   {
      if (std::string name = trimmed(part); !name.empty())
      {
         names.push_back(name);
      }
   }

   return names;
}

/// Durations for a number of rows: those there are, and one value for the others.
json::Array filled(const json::Array& durations, const json::Value& missing, size_t count)
{
   json::Array all;

   for (size_t i = 0; i < count; i++)
   {
      all.add(i < durations.size() ? durations[i] : missing);
   }

   return all;
}

std::string timing_of(const json::Object& animation)
{
   return animation.contains(kDurations) ? message("durations ", json::words(animation.get(kDurations)))
                                         : message("period ", json::words(animation.get(kPeriod, 1)));
}

/// Puts an image into a wider one of the same height.
void put_in(PixelImage& strip, const PixelImage& image, int left)
{
   auto width = static_cast<std::ptrdiff_t>(image.w) * static_cast<std::ptrdiff_t>(PixelImage::kPixelBytes);

   for (int y = 0; y < image.h; y++)
   {
      auto target = static_cast<std::ptrdiff_t>(y * strip.w + left) *
                    static_cast<std::ptrdiff_t>(PixelImage::kPixelBytes);
      std::copy_n(image.rgba.begin() + y * width, width, strip.rgba.begin() + target);
   }
}

} // namespace

GridPanel::GridPanel(AssetSession& session) : AssetPanel(session), walks_({.zoom = kWalkZoom, .half_speed_tip = {}})
{
   adopt(walks_);
}

void GridPanel::stop()
{
   walks_.stop();
}

const json::Object& GridPanel::grid() const
{
   return asset_list::get(manifest().data(), key_);
}

const json::Object* GridPanel::chosen() const
{
   std::vector<const json::Object*> all = grid_sprite::animations(grid());
   return animation_ < all.size() ? all[animation_] : nullptr;
}

std::string GridPanel::picked_row() const
{
   std::vector<std::string> names = grid_sprite::rows(grid());
   return !row_.empty() || names.empty() ? row_ : names.back();
}

void GridPanel::show(const std::string& key)
{
   if (key_ != key)
   {
      key_ = key;
      row_.clear();
      animation_ = 0;
      walks_.stop();
   }

   row_pictures_.clear();

   if (key_.empty())
   {
      cells_.reset();
      compiled_.reset();
      walks_.show_views({});
      return;
   }

   auto [cells, problem] = grid_sprite::cell_frames(manifest(), key_);
   AssetReport report = asset_checks::compile(manifest(), grid(), session().rules());
   cells_ = cells;
   compiled_ = !report.error ? report.compiled : nullptr;
   error_ = report.error.value_or(problem.value_or(""));

   std::vector<std::string> names = grid_sprite::rows(grid());
   size_t count = grid_sprite::animations(grid()).size();
   row_ = contains(names, row_) ? row_ : "";
   animation_ = std::min(animation_, std::max<size_t>(count, 1) - 1);

   for (size_t i = 0; cells_ != nullptr && i < names.size(); i++)
   {
      row_pictures_.push_back(row_picture(i));
   }

   build_walks();
}

// -- the view ---------------------------------------------------------------------------------------------------------

Node GridPanel::view()
{
   const json::Object* shown = asset_list::find(manifest().data(), key_);

   if (shown == nullptr || !grid_sprite::is_grid(*shown))
   {
      return nodes::column({});
   }

   const CompiledSprite* sprite = compiled_ != nullptr ? &compiled_->sprites.front() : nullptr;
   bool is_saved = sprite != nullptr && sprite->grid;
   std::string saved = is_saved ? message("ROM saved: ", sprite->grid->saved, " bytes (", sprite->frames,
                                          " frames stored)")
                                : message("error: ", error_);

   return nodes::column({
      nodes::row({
         nodes::check("Right mirrors left (3 columns, no right pixels stored)", grid_sprite::right_mirrors_left(*shown),
                      [this](bool is_on) { set_mirrored(is_on); }),
         nodes::label(saved, style_of(!is_saved)).with({.key = "saved", .fills = true}),
      }),
      nodes::split(true, {rows_view().with({.fills = true}), animations_view().with({.fills = true})})
         .with({.fills = true}),
      nodes::embedded(walks_).with({.key = "walks"}),
   });
}

Node GridPanel::rows_view()
{
   std::vector<std::string> names = grid_sprite::rows(grid());
   bool is_mirrored = grid_sprite::right_mirrors_left(grid());
   auto columns = static_cast<std::ptrdiff_t>(grid_sprite::columns(grid()));
   std::vector<std::string> titles(direction_grid::kDirections.begin(),
                                   direction_grid::kDirections.begin() + columns);
   std::vector<ListEntry> entries;

   if (is_mirrored)
   {
      titles.emplace_back("right = left mirrored");
   }

   for (size_t i = 0; i < names.size(); i++)
   {
      entries.push_back({.id = names[i], .text = names[i],
                         .tip = is_mirrored ? "Right is not stored: it is the left frame mirrored" : "",
                         .picture = i < row_pictures_.size() ? row_pictures_[i] : nullptr});
   }

   auto change_row = [this](const std::function<void(GridEdits&, const std::string&)>& work)
   {
      change("Grid row", [&, row = picked_row()](GridEdits& edits) { work(edits, row); });
   };

   return nodes::column({
      nodes::label(join(titles, ", ")).with({.key = "columns"}),
      nodes::list(std::move(entries), row_, [this](const std::string& name)
      {
         row_ = name;
         refresh();
      }).with({.key = kRows, .fills = true}),
      nodes::row({
         nodes::button("Add row...", [this] { ask_row(); }).with({.tip = "A copy of the chosen row at the bottom"}),
         nodes::button("Rename row...", [this] { ask_row_name(); }).with({.tip = "Animations naming it follow"}),
      }),
      nodes::row({
         nodes::button("Remove row", [this, change_row]
         {
            change_row([this](GridEdits& edits, const std::string& row) { edits.remove_row(key_, row); });
         }),
         nodes::button("Up", [this, change_row]
         {
            change_row([this](GridEdits& edits, const std::string& row) { edits.move_row(key_, row, -1); });
         }).with({.key = "row up"}),
         nodes::button("Down", [this, change_row]
         {
            change_row([this](GridEdits& edits, const std::string& row) { edits.move_row(key_, row, 1); });
         }).with({.key = "row down"}),
      }),
   });
}

Node GridPanel::animations_view()
{
   std::vector<const json::Object*> all = grid_sprite::animations(grid());
   std::vector<ListEntry> entries;

   for (size_t i = 0; i < all.size(); i++)
   {
      entries.push_back({.id = message(i),
                         .text = message(i, ": ", join(all[i]->texts("rows"), " "), " (", timing_of(*all[i]), ", ",
                                         all[i]->text_or("direction", "all"), ")")});
   }

   const json::Object* shown = chosen();
   return nodes::column({
      nodes::label("Animations (by rows; each plays in the four directions)"),
      nodes::list(std::move(entries), message(animation_), [this](const std::string& id) { choose(place_of(id)); })
         .with({.key = kAnimations, .fills = true}),
      nodes::row({
         nodes::button("Add", [this] { add_animation(); }).with({.tip = "A copy of the chosen animation"}),
         nodes::button("Remove", [this]
         {
            change("Remove grid animation", [this](GridEdits& edits) { edits.remove_animation(key_, animation_); });
         }),
      }),
      shown != nullptr ? std::optional(fields(*shown)) : std::nullopt,
   });
}

Node GridPanel::fields(const json::Object& animation)
{
   const json::Array* durations = animation.array(kDurations);
   int64_t period = durations == nullptr ? animation.integer(kPeriod, 1)
                                         : durations->empty() ? 1 : (*durations)[0].whole().value_or(1);
   std::vector<std::string> names = animation.texts("rows");
   std::vector<std::string> times;
   std::vector<std::string> directions = {kAllDirections};
   directions.insert(directions.end(), direction_grid::kDirections.begin(), direction_grid::kDirections.end());

   for (size_t i = 0; durations != nullptr && i < durations->size(); i++)
   {
      times.push_back(json::words((*durations)[i]));
   }

   return nodes::column({
      nodes::text("Rows", join(names, ", "), [this](const std::string& text) { set_rows(names_in(text)); })
         .with({.tip = "Row names in order, comma separated (e.g. step_a, stand, step_b, stand)"}),
      nodes::row({
         nodes::number("Period", period, 1, sprite_steps::kMaxDuration, [this](int64_t number)
         {
            set({{kPeriod, number}});
         }).with({.enabled = durations == nullptr}),
         nodes::check("a duration per row", durations != nullptr, [this, period, count = names.size()](bool is_on)
         {
            set({is_on ? GridEdits::Fields::value_type{kDurations, json::Array::repeat(period, count)}
                       : GridEdits::Fields::value_type{kPeriod, period}});
         }),
      }),
      nodes::text("Durations", join(times, ", "), [this, period, count = names.size()](const std::string& text)
      {
         set_durations(text, count, period);
      }).with({.tip = "Display frames per row step, comma separated", .enabled = durations != nullptr}),
      nodes::check("loop", animation.get("loop") != json::Value(false), [this, &animation](bool is_on)
      {
         const json::Object* shown = chosen();
         bool is_usual = is_on && shown != nullptr && !shown->contains("loop");
         set({{"loop", is_usual ? json::Value() : json::Value(is_on)}});
      }),
      nodes::choice("Plays", directions, animation.text_or("direction", kAllDirections),
                    [this](const std::string& name)
      {
         set({{"direction", name == kAllDirections ? json::Value() : json::Value(name)}});
      }),
   });
}

std::shared_ptr<const PixelImage> GridPanel::row_picture(size_t row) const
{
   size_t columns = grid_sprite::columns(grid());
   size_t directions = direction_grid::kDirections.size();
   int step = cells_->w * kCellZoom + kGap;
   PixelImage strip = PixelImage::blank(step * static_cast<int>(directions) - kGap, cells_->h * kCellZoom);

   for (size_t column = 0; column < directions; column++)
   {
      bool is_mirrored = column >= columns;
      size_t cell = row * columns + (is_mirrored ? direction_grid::kMirroredFrom : column);

      if (cell < cells_->frames)
      {
         PixelImage frame = sprite_picture::frame_image(*cells_, cell,
                                                        is_mirrored ? sprite_picture::kFlipHorizontal : 0);
         put_in(strip, image_fit::scale_nearest(frame, frame.w * kCellZoom, frame.h * kCellZoom),
                static_cast<int>(column) * step);
      }
   }

   return std::make_shared<const PixelImage>(std::move(strip));
}

void GridPanel::build_walks()
{
   std::vector<PicturePlayer::View> views;

   for (const std::string& direction : direction_grid::kDirections)
   {
      std::vector<grid_sprite::Shown> timeline;

      if (compiled_ != nullptr)
      {
         if (std::optional<size_t> index = grid_sprite::compiled_index(grid(), animation_, direction))
         {
            timeline = grid_sprite::timeline(compiled_->sprites.front(), *index);
         }
      }

      views.push_back({direction, [timeline = std::move(timeline), compiled = compiled_](int64_t frame)
                                     -> std::optional<PixelImage>
      {
         if (timeline.empty())
         {
            return std::nullopt;
         }

         const grid_sprite::Shown& shown = timeline[static_cast<size_t>(frame) % timeline.size()];
         return sprite_picture::frame_image(compiled->sprites.front(), static_cast<size_t>(shown.frame), shown.flips);
      }});
   }

   walks_.show_views(std::move(views));
}

// -- edits ------------------------------------------------------------------------------------------------------------

void GridPanel::choose(size_t animation)
{
   animation_ = animation;
   build_walks();
   refresh();
}

void GridPanel::change(const std::string& label, const std::function<void(GridEdits&)>& work)
{
   edit(label, [&]
   {
      GridEdits edits(manifest(), session().rules());
      work(edits);
   });
}

void GridPanel::set_mirrored(bool is_on)
{
   size_t lost = 0;
   change("Right mirrors left", [&](GridEdits& edits) { lost = edits.set_right_mirrors_left(key_, is_on); });

   if (lost > 0)
   {
      say(message(lost, " right frame(s) differed from the left ones mirrored; undo to keep them"));
   }
}

void GridPanel::ask_row()
{
   ask_name("Add row", "Row name", "", [this, copied = picked_row()](const std::string& name)
   {
      change("Grid row", [&](GridEdits& edits) { edits.add_row(key_, name, copied); });
   });
}

void GridPanel::ask_row_name()
{
   std::string old = picked_row();
   ask_name("Rename row", "Row name", old, [this, old](const std::string& name)
   {
      change("Grid row", [&](GridEdits& edits)
      {
         edits.rename_row(key_, old, name);
         row_ = name;
      });
   });
}

void GridPanel::set(const GridEdits::Fields& fields)
{
   change("Grid animation", [&](GridEdits& edits) { edits.set_animation(key_, animation_, fields); });
}

void GridPanel::set_rows(const std::vector<std::string>& names)
{
   const json::Object* shown = chosen();
   const json::Array* durations = shown != nullptr ? shown->array(kDurations) : nullptr;
   GridEdits::Fields fields = {{"rows", json::Array::of(names)}};

   if (durations != nullptr)
   {
      // A new row takes the first one's time.
      json::Value first = durations->empty() ? json::Value(1) : (*durations)[0];
      fields.emplace_back(kDurations, filled(*durations, first, names.size()));
   }

   set(fields);
}

void GridPanel::set_durations(const std::string& text, size_t count, int64_t missing)
{
   constexpr int kDecimal = 10;
   json::Array given;

   for (const std::string& name : names_in(text))
   {
      std::optional<int64_t> number = whole_number(name, kDecimal);

      if (!number)
      {
         refresh();
         say("Durations are numbers, comma separated");
         return;
      }

      given.add(*number);
   }

   set({{kDurations, filled(given, missing, count)}});
}

void GridPanel::add_animation()
{
   json::Object added = {{"rows", json::Array::of({picked_row()})}, {kPeriod, GridEdits::kNewPeriod}};

   if (const json::Object* copied = chosen())
   {
      added = *copied;
   }
   else if (std::vector<std::string> names = grid_sprite::rows(grid()); !names.empty())
   {
      added.set("rows", json::Array::of({names.front()}));
   }

   size_t index = animation_;
   change("Grid animation", [&](GridEdits& edits) { index = edits.add_animation(key_, added); });
   choose(index);
}

} // namespace jasper
