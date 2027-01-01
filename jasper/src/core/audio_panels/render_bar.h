/// @file
/// Renders a sound beside the user interface and plays it.
#pragma once

#include <chrono>
#include <filesystem>
#include <functional>
#include <memory>
#include <optional>
#include <string>

#include "audio/playback/sound_render.h"
#include "panels/panel.h"

namespace jasper
{

class RenderBar : public Panel
{
public:
   /// What differs from bar to bar.
   struct Options
   {
      std::string name;                    ///< Its name, also that of its WAV file.
      std::string action = "Render";       ///< The label of the button that renders.
      bool has_options = true;             ///< Whether the length and the mix can be chosen.
      bool plays_at_once = false;          ///< Whether it plays as soon as it is ready.
      std::function<void()> render;        ///< Starts a render.
      std::function<Node()> extra = {};    ///< One more control behind the button; may be empty.

      /// Told the time while the sound plays, and nothing when it ends; may be empty.
      std::function<void(std::optional<double> seconds)> tick = {};
   };

   explicit RenderBar(Options options);
   ~RenderBar() override;

   /// The folder the WAV files are written to.
   static std::filesystem::path folder();

   /// The last render, or null.
   const std::shared_ptr<const audio::SoundRender>& last() const;

   /// Its WAV file. Two running editors have files of their own.
   std::filesystem::path wav_path() const;

   /// How the next sound is rendered.
   const audio::RenderOptions& options() const;

   /// What happened last.
   const std::string& message() const;

   /// Whether a render runs.
   bool is_busy() const;
   bool is_playing() const;

   /// Shows a line below the buttons.
   void tell_below(const std::string& text);

   /// Forgets the last render, and one that still runs.
   void forget();

   /// Renders on another thread; what goes wrong is shown below the buttons.
   /// @param what  what is rendered
   /// @param work  renders; it must not touch the open documents
   /// @param done  called when the render is there; may be empty
   void start(const std::string& what, std::function<audio::SoundRender()> work, std::function<void()> done = {});

   /// Plays the last render. Without a sound device only the playhead runs.
   void play();
   void stop();

   Node view() override;

private:
   /// What a render gives from its thread to the window's.
   struct Made;

   void finish(const Made& made, const std::function<void()>& done);
   void wait();
   void advance();
   void save();

   Options given_;
   audio::RenderOptions options_;
   std::shared_ptr<const audio::SoundRender> last_;
   std::string message_;
   std::string detail_;
   bool is_busy_ = false;

   /// Counts what was started, so an answer that comes too late is dropped.
   int started_ = 0;
   std::shared_ptr<WaitingWork> sound_;
   std::shared_ptr<WaitingWork> timer_;   ///< Null while nothing plays.
   std::chrono::steady_clock::time_point began_;
};

} // namespace jasper
