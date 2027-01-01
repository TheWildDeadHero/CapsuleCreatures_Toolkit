/// @file
/// See picture_player.h.
#include "asset_panels/picture_player.h"

#include "assets/sprites/sprite_steps.h"
#include "text.h"

namespace jasper
{

PicturePlayer::PicturePlayer(const Options& options) : options_(options)
{
}

void PicturePlayer::show_views(std::vector<View> views)
{
   views_ = std::move(views);
}

void PicturePlayer::show_frame(int64_t frame)
{
   frame_ = frame;

   if (part_->show)
   {
      part_->show(content());
   }
   else
   {
      refresh();
   }
}

int64_t PicturePlayer::shown() const
{
   return frame_;
}

bool PicturePlayer::is_playing() const
{
   return timer_ != nullptr;
}

void PicturePlayer::play(bool is_on)
{
   if (!is_on)
   {
      stop();
      return;
   }

   started_ = std::chrono::steady_clock::now();

   if (timer_ == nullptr)
   {
      wait();
   }

   refresh();
}

void PicturePlayer::stop()
{
   if (timer_ != nullptr)
   {
      timer_->cancel();
      timer_.reset();
      refresh();
   }
}

void PicturePlayer::wait()
{
   constexpr double kTick = 0.016;
   timer_ = later(kTick, [this] { tick(); });
}

void PicturePlayer::tick()
{
   using std::chrono::milliseconds;
   constexpr int64_t kHalfSpeed = 2;
   auto passed = std::chrono::duration_cast<milliseconds>(std::chrono::steady_clock::now() - started_);
   int64_t frame = sprite_steps::ms_to_frames(passed.count());
   wait();
   show_frame(is_slow_ ? frame / kHalfSpeed : frame);
}

Node PicturePlayer::content()
{
   std::vector<Node> pictures;

   for (const View& view : views_)
   {
      std::optional<PixelImage> picture = view.picture(frame_);
      Node shown = picture ? nodes::picture(*std::move(picture), options_.zoom).with({.key = "view"})
                           : nodes::label("").with({.key = "no view"});
      pictures.push_back(view.label.empty() ? shown : nodes::column({nodes::label(view.label), shown}));
   }

   std::optional<Node> zoom;
   std::optional<Node> speed;

   if (options_.highest_zoom > 0)
   {
      zoom = nodes::number("Zoom", options_.zoom, 1, options_.highest_zoom, [this](int64_t chosen)
      {
         options_.zoom = static_cast<int>(chosen);
         refresh();
      });
   }

   if (!options_.half_speed_tip.empty())
   {
      speed = nodes::check("Half speed", is_slow_, [this](bool is_on)
      {
         is_slow_ = is_on;
         refresh();
      }).with({.tip = options_.half_speed_tip});
   }

   return nodes::column({
      nodes::row(std::move(pictures)),
      nodes::row({nodes::button(is_playing() ? "Pause" : "Play", [this] { play(!is_playing()); })
                     .with({.key = "play"}), zoom, speed}),
      describe ? std::optional(nodes::label(describe(frame_)).with({.key = "position"})) : std::nullopt,
   });
}

Node PicturePlayer::view()
{
   return nodes::live(part_, content());
}

} // namespace jasper
