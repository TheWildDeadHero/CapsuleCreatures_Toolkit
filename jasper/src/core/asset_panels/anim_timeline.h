/// @file
/// Draws an animation script's run: a row for each lane, a bar for each visual, a mark for each command.
#pragma once

#include <functional>
#include <memory>
#include <string>
#include <vector>

#include "assets/animation/anim_run.h"
#include "assets/texts/screen_picture.h"
#include "panels/node.h"

namespace jasper
{

class AnimTimeline
{
public:
   /// Lays a run out.
   /// @param run   the run; it must outlive this
   /// @param font  the letters' font; it must outlive this
   AnimTimeline(const AnimRun& run, const PageFont& font);

   /// The picture with a frame marked.
   /// @param pick  gets the frame the user clicks
   Node view(int frame, std::function<void(int frame)> pick);

private:
   /// A row of the picture: the lane and the row in it.
   struct Row
   {
      std::string lane;
      int row;

      bool operator==(const Row&) const = default;
   };

   int frames() const;
   int end_of(const AnimVisual& visual) const;
   int y_of(const Row& row) const;
   int x_of(int frame) const;
   PixelImage draw() const;
   void draw_visuals(PixelImage& image) const;
   void draw_events(PixelImage& image) const;

   const AnimRun& run_;
   const PageFont& font_;
   std::vector<Row> rows_;
   std::vector<Row> places_;                      ///< The row of each visual.
   int first_ = 0;                                ///< The first frame drawn.
   std::shared_ptr<const PixelImage> picture_;    ///< The frames from first_ on; null: not drawn yet.
};

} // namespace jasper
