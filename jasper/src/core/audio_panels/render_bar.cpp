/// @file
/// See render_bar.h.
#include "audio_panels/render_bar.h"

#include <unistd.h>

#include <utility>

#include "battle_panels/fields.h"
#include "collections.h"
#include "errors.h"
#include "files.h"
#include "text.h"

namespace jasper
{

namespace fields = battle_edits::views::fields;

namespace
{

constexpr const char* kFolderName = "capsule-studio-sounds";
constexpr const char* kWav = "wav";
constexpr const char* kNothingYet = "Not rendered yet";
constexpr int kLongest = 600;
constexpr double kPlayheadSeconds = 0.03;
constexpr size_t kLongestLine = 180;

} // namespace

struct RenderBar::Made
{
   std::shared_ptr<const audio::SoundRender> render;   ///< Null when it failed.
   std::string problem;
};

RenderBar::RenderBar(Options options) : given_(std::move(options)), message_(kNothingYet)
{
}

RenderBar::~RenderBar()
{
   if (sound_ != nullptr)
   {
      sound_->cancel();
   }

   if (timer_ != nullptr)
   {
      timer_->cancel();
   }
}

std::filesystem::path RenderBar::folder()
{
   return std::filesystem::temp_directory_path() / kFolderName;
}

const std::shared_ptr<const audio::SoundRender>& RenderBar::last() const
{
   return last_;
}

std::filesystem::path RenderBar::wav_path() const
{
   return folder() / jasper::message(given_.name, "-", getpid(), ".", kWav);
}

const audio::RenderOptions& RenderBar::options() const
{
   return options_;
}

const std::string& RenderBar::message() const
{
   return message_;
}

bool RenderBar::is_busy() const
{
   return is_busy_;
}

bool RenderBar::is_playing() const
{
   return timer_ != nullptr;
}

void RenderBar::tell_below(const std::string& text)
{
   message_ = text.size() > kLongestLine ? text.substr(0, kLongestLine) + "\u2026" : text;
   detail_ = text;
   refresh();
}

void RenderBar::forget()
{
   stop();
   started_++;
   is_busy_ = false;
   last_.reset();
   tell_below(kNothingYet);
}

void RenderBar::start(const std::string& what, std::function<audio::SoundRender()> work, std::function<void()> done)
{
   if (is_busy_)
   {
      return;
   }

   stop();
   is_busy_ = true;
   tell_below(jasper::message("Rendering ", what, "\u2026"));

   auto made = std::make_shared<Made>();
   auto run = [made, work = std::move(work), path = wav_path()]
   {
      try
      {
         auto render = std::make_shared<const audio::SoundRender>(work());
         std::filesystem::create_directories(path.parent_path());
         write_file(path, render->to_wav());
         made->render = std::move(render);
      }
      catch (const std::exception& e)
      {
         // A work beside the window may not throw, whatever goes wrong.
         made->problem = e.what();
      }
   };
   work_beside(run, [this, made, number = ++started_, done = std::move(done)]
   {
      // The bar may have been told to forget it meanwhile.
      if (number == started_)
      {
         finish(*made, done);
      }
   });
}

void RenderBar::finish(const Made& made, const std::function<void()>& done)
{
   is_busy_ = false;

   if (made.render == nullptr)
   {
      tell_below("Render failed: " + made.problem);
      return;
   }

   last_ = made.render;
   message_ = last_->summary();
   detail_ = message_ + "\n" + wav_path().string();
   refresh();

   if (done)
   {
      done();
   }

   if (given_.plays_at_once)
   {
      play();
   }
}

void RenderBar::play()
{
   if (last_ == nullptr)
   {
      return;
   }

   stop();

   try
   {
      sound_ = play_sound({last_->rate, {last_, &last_->samples}});
   }
   catch (const StudioError& e)
   {
      tell_below(std::string("Playhead without sound; ") + e.what());
   }

   began_ = std::chrono::steady_clock::now();
   wait();
}

void RenderBar::stop()
{
   if (std::shared_ptr<WaitingWork> sound = std::exchange(sound_, nullptr))
   {
      sound->cancel();
   }

   if (std::shared_ptr<WaitingWork> timer = std::exchange(timer_, nullptr))
   {
      timer->cancel();

      if (given_.tick)
      {
         given_.tick(std::nullopt);
      }
   }
}

void RenderBar::wait()
{
   timer_ = later(kPlayheadSeconds, [this] { advance(); });
}

void RenderBar::advance()
{
   double seconds = std::chrono::duration<double>(std::chrono::steady_clock::now() - began_).count();

   if (last_ == nullptr || seconds >= last_->seconds())
   {
      stop();
      return;
   }

   wait();

   if (given_.tick)
   {
      given_.tick(seconds);
   }
}

void RenderBar::save()
{
   save_file({.title = "Save WAV", .extensions = {kWav}, .name = "render.wav"},
             [this](const std::filesystem::path& path)
   {
      try
      {
         copy_whole_file(wav_path(), path);
         tell_below("Saved " + path.filename().string());
      }
      catch (const StudioError& e)
      {
         tell_below(e.what());
      }
   });
}

Node RenderBar::view()
{
   bool has_sound = last_ != nullptr && !is_busy_;
   std::vector<Node> controls = {
      nodes::button(given_.action, given_.render).with({.key = "render", .tip = "Render it as the game plays it",
                                                        .enabled = !is_busy_}),
   };

   if (given_.extra)
   {
      controls.push_back(given_.extra());
   }

   append(controls, std::vector<Node>
   {
      nodes::button("Play", [this] { play(); }).with({.tip = "Play the sound", .enabled = has_sound}),
      nodes::button("Stop", [this] { stop(); }).with({.enabled = has_sound}),
      nodes::button("Open in player", [this]
      {
         attempt("Open in player", [this] { open_outside(wav_path()); });
      }).with({.tip = "Open the WAV in the system's player", .enabled = has_sound}),
      nodes::button("Save WAV as\u2026", [this] { save(); }).with({.enabled = has_sound}),
   });

   if (given_.has_options)
   {
      auto set = [this](auto member)
      {
         return [this, member](auto value)
         {
            options_.*member = static_cast<std::remove_reference_t<decltype(options_.*member)>>(value);
            refresh();
         };
      };
      append(controls, std::vector<Node>
      {
         nodes::number("Length (s)", options_.seconds, 1, kLongest, set(&audio::RenderOptions::seconds))
            .with({.tip = "Render at most this long (a looping song renders this long)"}),
         nodes::check("Mono", options_.is_mono, set(&audio::RenderOptions::is_mono)),
         nodes::check("HQ", options_.is_fine, set(&audio::RenderOptions::is_fine))
            .with({.tip = "The optional high-quality desktop mix (4x the samples, 16-bit sums); the GBA and parity "
                          "runs use the normal mix"}),
      });
   }

   return nodes::column({fields::row(std::move(controls)),
                         nodes::label(message_).with({.key = "render status", .tip = detail_})});
}

} // namespace jasper
