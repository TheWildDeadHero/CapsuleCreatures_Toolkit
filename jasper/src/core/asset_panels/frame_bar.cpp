/// @file
/// See frame_bar.h.
#include "asset_panels/frame_bar.h"

#include <algorithm>

#include "assets/sprites/sprite_steps.h"

namespace jasper
{

FrameBar::FrameBar(std::function<Node()> content, std::string word) : shown_(std::move(content)), word_(std::move(word))
{
}

int FrameBar::frame() const
{
   return frame_;
}

int FrameBar::first() const
{
   return first_;
}

int FrameBar::last() const
{
   return last_;
}

bool FrameBar::is_playing() const
{
   return timer_ != nullptr;
}

void FrameBar::set_range(int first, int last)
{
   first_ = first;
   last_ = std::max(first, last);
   frame_ = std::clamp(frame_, first_, last_);
}

void FrameBar::set_range(int first, int last, int frame)
{
   frame_ = frame;
   set_range(first, last);
}

void FrameBar::go_to(int number)
{
   int next = std::clamp(number, first_, last_);

   if (next == frame_)
   {
      return;
   }

   frame_ = next;

   // Running frames go on from here.
   started_at_ = frame_;
   started_ = std::chrono::steady_clock::now();
   show_again();
}

void FrameBar::show_again()
{
   if (part_->show)
   {
      part_->show(content());
   }

   if (on_frame)
   {
      on_frame();
   }
   else if (!part_->show)
   {
      refresh();
   }
}

void FrameBar::stop()
{
   if (timer_ != nullptr)
   {
      timer_->cancel();
      timer_.reset();
   }
}

void FrameBar::play(bool is_on)
{
   stop();

   if (is_on)
   {
      if (frame_ >= last_)
      {
         go_to(first_);
      }

      started_at_ = frame_;
      started_ = std::chrono::steady_clock::now();
      wait();
   }

   refresh();
}

void FrameBar::wait()
{
   constexpr double kTick = 0.016;
   timer_ = later(kTick, [this] { tick(); });
}

void FrameBar::tick()
{
   using std::chrono::milliseconds;
   auto passed = std::chrono::duration_cast<milliseconds>(std::chrono::steady_clock::now() - started_);
   int64_t next = started_at_ + sprite_steps::ms_to_frames(passed.count());

   if (next > last_)
   {
      go_to(last_);
      stop();
      refresh();
      return;
   }

   wait();

   if (next != frame_)
   {
      // The start stays, so late frames are left out instead of slowing the rest down.
      frame_ = static_cast<int>(next);
      show_again();
   }
}

Node FrameBar::content()
{
   auto step = [this](const char* label, const char* tip, int to)
   {
      return nodes::button(label, [this, to] { go_to(to); }).with({.tip = tip});
   };

   return nodes::column({
      nodes::row({
         step("|<", "First one", first_),
         step("<", "The one before", frame_ - 1),
         step(">", "The next one", frame_ + 1),
         nodes::button(is_playing() ? "Pause" : "Play", [this] { play(!is_playing()); })
            .with({.key = kPlay, .tip = "Play them in turn"}),
         nodes::slider(frame_, first_, last_, [this](int64_t number) { go_to(static_cast<int>(number)); })
            .with({.key = kFrames, .enabled = last_ > first_, .fills = true}),
         nodes::number(word_, frame_, first_, last_, [this](int64_t number) { go_to(static_cast<int>(number)); })
            .with({.key = kFrame}),
      }),
      shown_(),
   }).with({.fills = true});
}

Node FrameBar::view()
{
   return nodes::live(part_, content()).with({.fills = true});
}

} // namespace jasper
