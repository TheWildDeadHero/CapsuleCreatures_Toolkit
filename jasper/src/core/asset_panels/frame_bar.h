/// @file
/// Buttons and a slider that go through the frames of a picture, also by themselves.
#pragma once

#include <chrono>
#include <functional>
#include <memory>
#include <string>

#include "panels/panel.h"

namespace jasper
{

/// The bar with what it changes below. Both are shown again alone while the frames run, so the page around them rests.
class FrameBar : public Panel
{
public:
   /// @name The keys of its controls
   ///@{
   static constexpr const char* kPlay = "play";
   static constexpr const char* kFrames = "frames";
   static constexpr const char* kFrame = "frame";
   ///@}

   /// @param word     what a frame is called
   /// @param content  what is shown below the bar for the frame
   explicit FrameBar(std::function<Node()> content, std::string word = "Frame");

   /// Called when another frame is shown and the page around the bar must follow; may be empty.
   std::function<void()> on_frame;

   int frame() const;
   int first() const;
   int last() const;
   bool is_playing() const;

   /// Sets the frames there are; the one shown stays when it is among them. Nothing is shown again.
   void set_range(int first, int last);

   /// Sets the frames there are and the one to show.
   void set_range(int first, int last, int frame);

   /// Shows a frame, or the nearest one there is.
   void go_to(int number);

   /// Shows the bar and its content again.
   void show_again();

   void stop();

   Node view() override;

private:
   void play(bool is_on);
   void wait();
   void tick();
   Node content();

   std::function<Node()> shown_;
   std::string word_;
   int frame_ = 0;
   int first_ = 0;
   int last_ = 0;

   std::shared_ptr<WaitingWork> timer_;   ///< Null while the frames rest.
   int started_at_ = 0;                   ///< The frame it started to run from.
   std::chrono::steady_clock::time_point started_;
   std::shared_ptr<LivePart> part_ = std::make_shared<LivePart>();
};

} // namespace jasper
