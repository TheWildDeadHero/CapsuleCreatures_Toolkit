/// @file
/// See anim_timeline.h.
#include "asset_panels/anim_timeline.h"

#include <algorithm>
#include <map>

#include "assets/animation/anim_scripts.h"
#include "drawing/pixel_drawing.h"
#include "numbers.h"

namespace jasper
{

namespace
{

constexpr int kLabelWidth = 72;
constexpr int kFrameWidth = 6;
constexpr int kRowHeight = 14;
constexpr int kRulerHeight = 16;
constexpr int kRulerStep = 10;
constexpr int kInset = 2;
constexpr int kTextInset = 3;

/// Frames drawn at once: a picture can only be so wide.
constexpr int kFramesShown = 2000;

constexpr Rgb kPaper = {255, 255, 255};
constexpr Rgb kInk = {32, 32, 32};
constexpr Rgb kRule = {200, 200, 200};
constexpr Rgb kError = {192, 48, 48};

using Colors = std::map<std::string, Rgb>;

const Colors kColors = {
   {anim_scripts::kSprites, {64, 128, 224}}, {anim_scripts::kTasks, {48, 168, 96}},
   {anim_scripts::kSound, {200, 120, 32}},   {anim_scripts::kLayers, {144, 80, 192}},
   {anim_scripts::kControl, {110, 110, 110}}, {anim_scripts::kGame, {200, 56, 56}}};

/// A color halfway to another.
Rgb between(Rgb color, Rgb other)
{
   auto mixed = [](uint8_t a, uint8_t b) { return static_cast<uint8_t>((a + b) / kHalves); };
   return {mixed(color.r, other.r), mixed(color.g, other.g), mixed(color.b, other.b)};
}

} // namespace

AnimTimeline::AnimTimeline(const AnimRun& run, const PageFont& font) : run_(run), font_(font)
{
   const std::vector<AnimVisual>& visuals = run.visuals();
   places_.resize(visuals.size());

   for (const std::string& lane : anim_scripts::lanes())
   {
      // Visuals of a lane that live at the same time stand in rows of their own.
      std::vector<int> ends;

      for (size_t i = 0; i < visuals.size(); i++)
      {
         if (visuals[i].lane != lane)
         {
            continue;
         }

         auto free = std::ranges::find_if(ends, [&](int end) { return end <= visuals[i].made; });
         places_[i] = {lane, static_cast<int>(free - ends.begin())};

         if (free == ends.end())
         {
            ends.push_back(end_of(visuals[i]));
         }
         else
         {
            *free = end_of(visuals[i]);
         }
      }

      for (int row = 0; row < std::max(1, static_cast<int>(ends.size())); row++)
      {
         rows_.push_back({lane, row});
      }
   }
}

int AnimTimeline::frames() const
{
   return static_cast<int>(run_.states().size());
}

int AnimTimeline::end_of(const AnimVisual& visual) const
{
   return visual.finished.value_or(frames());
}

int AnimTimeline::y_of(const Row& row) const
{
   return kRulerHeight + static_cast<int>(std::ranges::find(rows_, row) - rows_.begin()) * kRowHeight;
}

int AnimTimeline::x_of(int frame) const
{
   return kLabelWidth + (frame - first_) * kFrameWidth;
}

Node AnimTimeline::view(int frame, std::function<void(int frame)> pick)
{
   if (int first = frame / kFramesShown * kFramesShown; picture_ == nullptr || first != first_)
   {
      first_ = first;
      picture_ = std::make_shared<const PixelImage>(draw());
   }

   PictureNode shown = {.image = picture_};
   shown.frames = {{x_of(frame), 0, kFrameWidth, picture_->h}};
   shown.on_event = [this, pick = std::move(pick)](const PictureEvent& event)
   {
      bool is_on = event.kind == PictureEvent::Kind::Press || event.kind == PictureEvent::Kind::Drag;

      if (is_on && event.x >= kLabelWidth)
      {
         pick(std::min(frames() - 1, first_ + (event.x - kLabelWidth) / kFrameWidth));
      }
   };
   return Node{std::move(shown)}.with({.key = "timeline", .tip = "Click a frame to show it"});
}

PixelImage AnimTimeline::draw() const
{
   int count = std::min(kFramesShown, frames() - first_);
   PixelImage image = PixelImage::blank(kLabelWidth + (count + 1) * kFrameWidth,
                                        kRulerHeight + static_cast<int>(rows_.size()) * kRowHeight + 1);
   pixel_drawing::fill(image, {0, 0, image.w, image.h}, kPaper);

   for (int at = first_; at < first_ + count; at += kRulerStep)
   {
      pixel_drawing::write(image, font_, x_of(at), kTextInset, std::to_string(at), kInk);
   }

   for (const Row& row : rows_)
   {
      pixel_drawing::fill(image, {0, y_of(row), image.w, 1}, kRule);
   }

   draw_visuals(image);
   draw_events(image);

   for (const AnimState& state : run_.states())
   {
      if (!state.error.empty())
      {
         pixel_drawing::fill(image, {x_of(state.frame), 0, kFrameWidth, kRulerHeight}, kError);
      }
   }

   // The lanes' names last: bars from frames before the first one end under them.
   pixel_drawing::fill(image, {0, kRulerHeight + 1, kLabelWidth - 1, image.h}, kPaper);

   for (const std::string& lane : anim_scripts::lanes())
   {
      pixel_drawing::write(image, font_, 0, y_of({lane, 0}) + kTextInset, lane, kInk);
   }

   return image;
}

void AnimTimeline::draw_visuals(PixelImage& image) const
{
   for (size_t i = 0; i < run_.visuals().size(); i++)
   {
      const AnimVisual& visual = run_.visuals()[i];
      Rgb color = kColors.at(visual.lane);
      int left = x_of(visual.made);
      int right = x_of(end_of(visual) + 1);
      int top = y_of(places_[i]) + 1;
      pixel_drawing::Area area = {left, top, right - left, kRowHeight - 1};
      pixel_drawing::fill(image, area, between(color, kPaper));
      pixel_drawing::frame(image, area, between(color, {}));
      pixel_drawing::write(image, font_, left + kTextInset, top + kTextInset, visual.name, kInk, right - 1);
   }
}

void AnimTimeline::draw_events(PixelImage& image) const
{
   for (const AnimEvent& done : run_.events())
   {
      // Visuals have their bars, and a wait's mark on every frame would hide the others.
      bool has_bar = done.lane == anim_scripts::kSprites || done.lane == anim_scripts::kTasks;

      if (!has_bar && done.name != "wait_visual")
      {
         pixel_drawing::fill(image, {x_of(done.frame) + 1, y_of({done.lane, 0}) + kInset, kFrameWidth - kInset,
                                     kRowHeight - kInset}, kColors.at(done.lane));
      }
   }
}

} // namespace jasper
