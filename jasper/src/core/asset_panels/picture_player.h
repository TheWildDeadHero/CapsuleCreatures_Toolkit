/// @file
/// Plays pictures at the speed of the handheld's screen.
#pragma once

#include <chrono>
#include <cstdint>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "panels/panel.h"

namespace jasper
{

/// A panel with pictures side by side that run together. It is shown again alone while they run, so the page around it
/// rests.
class PicturePlayer : public Panel
{
public:
   /// One of the pictures.
   struct View
   {
      std::string label;   ///< What it shows (empty: no label).

      /// The picture in a display frame, or nothing.
      std::function<std::optional<PixelImage>(int64_t frame)> picture;
   };

   struct Options
   {
      int zoom = 1;
      int highest_zoom = 0;         ///< The largest zoom to choose (0: the zoom is fixed).
      std::string half_speed_tip;   ///< The help of the half speed (empty: there is none).
   };

   explicit PicturePlayer(const Options& options);

   /// What is said about a display frame; may be empty.
   std::function<std::string(int64_t frame)> describe;

   /// Gives the player other pictures; running ones go on.
   void show_views(std::vector<View> views);

   /// Shows a display frame.
   void show_frame(int64_t frame);

   /// The display frame on show.
   int64_t shown() const;

   bool is_playing() const;

   /// Starts or stops.
   void play(bool is_on);
   void stop();

   Node view() override;

private:
   Node content();
   void wait();
   void tick();

   Options options_;
   std::vector<View> views_;
   int64_t frame_ = 0;
   bool is_slow_ = false;
   std::shared_ptr<WaitingWork> timer_;   ///< Null while the pictures rest.
   std::chrono::steady_clock::time_point started_;
   std::shared_ptr<LivePart> part_ = std::make_shared<LivePart>();
};

} // namespace jasper
