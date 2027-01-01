/// @file
/// See listening.h.
#include "audio/playback/listening.h"

#include <functional>
#include <utility>

#include "audio/playback/sound_bank.h"
#include "audio/playback/sound_core.h"
#include "collections.h"
#include "errors.h"
#include "files.h"
#include "text.h"

namespace jasper::audio::listening
{

namespace
{

/// Keeps what a core plays.
class Recorder
{
public:
   explicit Recorder(SoundCore& core) : core_(core)
   {
      made_.rate = core.output_rate();
      made_.samples_per_frame = core.output_samples();
      made_.owners = core.owners();
   }

   int count() const
   {
      return count_of(made_.frames);
   }

   void run_frame()
   {
      size_t size = static_cast<size_t>(made_.samples_per_frame) * SoundCore::kSides;
      size_t at = made_.samples.size();
      made_.samples.resize(at + size);
      core_.run_frame(std::span(made_.samples).subspan(at, size));
      made_.frames.push_back(core_.state(count() + 1));
   }

   SoundRender finish(std::string what, const SoundEnd& end)
   {
      made_.what = std::move(what);
      made_.end = end;
      return std::move(made_);
   }

private:
   SoundCore& core_;
   SoundRender made_;
};

/// Plays until the sound has ended and faded, or for the most frames.
/// @param start  starts the sound and gives its player
SoundRender render(AudioManifest manifest, const RenderOptions& options, const std::string& what,
                   const std::function<int(SoundCore& core)>& start)
{
   SoundBank bank(std::move(manifest));
   SoundCore core(bank, options.is_mono, options.is_fine);
   Recorder recorder(core);

   // The console's first frame comes before a game can start anything.
   recorder.run_frame();
   int player = start(core);
   SoundEnd end;

   while (recorder.count() < options.frames() &&
          (!end.status_frame || recorder.count() < *end.status_frame + options.tail))
   {
      recorder.run_frame();

      if (!end.frame && !core.has_tracks(player))
      {
         end.frame = recorder.count();
      }

      if (!end.status_frame && core.has_ended(player))
      {
         end.status_frame = recorder.count();
      }
   }

   return recorder.finish(what, end);
}

/// The same for a sound of the song table.
SoundRender render(AudioManifest manifest, const RenderOptions& options, const std::string& what, int sound)
{
   return render(std::move(manifest), options, what, [sound](SoundCore& core)
   {
      core.play(sound);
      return core.player_of(sound);
   });
}

} // namespace

SoundRender play(const PreviewManifest& preview, const RenderOptions& options)
{
   return render(preview.checked(), options, preview.sounds.front().label(), 0);
}

SoundRender saved(const std::filesystem::path& path, int number, const RenderOptions& options)
{
   if (!std::filesystem::is_regular_file(path))
   {
      throw DocumentError("the whole table renders the manifest as saved: save it first");
   }

   AudioManifest manifest;

   try
   {
      manifest = AudioManifest::load(path);
   }
   catch (const StudioError& e)
   {
      throw DocumentError(e.what());
   }

   std::vector<const json::Object*> rows = manifest.data.objects("song_table");

   if (number < 0 || number >= count_of(rows))
   {
      throw DocumentError(message("sound ", number, ": the table has ", count_of(rows), " entries"));
   }

   const json::Object& row = *at(rows, number);
   std::string what = message("sound ", number, " (", row.text_or("song", "None"), ") on ", row.text_or("player", ""),
                              ", saved table");
   return render(std::move(manifest), options, what, number);
}

SoundRender clip(const PreviewManifest& preview, const std::string& what, const ClipOptions& clip,
                 const RenderOptions& options)
{
   return render(preview.checked(), options, what, [&clip](SoundCore& core) { return core.play(0, clip); });
}

SoundPair pair(const PreviewManifest& preview, ForBoth<int> numbers, int delay, int frames)
{
   SoundBank bank(preview.checked());
   SoundCore core(bank, false, false);
   Recorder recorder(core);
   recorder.run_frame();

   for (int frame = 0; frame < frames; frame++)
   {
      if (frame == 0)
      {
         core.play(0);
      }

      if (frame == delay)
      {
         core.play(1);
      }

      recorder.run_frame();
   }

   std::string what = message("sound ", numbers.first, " (", at(preview.sounds, 0).song.value_or("None"),
                              "), then sound ", numbers.second, " (", at(preview.sounds, 1).song.value_or("None"), ") ",
                              delay, " later");
   return SoundPair(numbers, {core.player_of(0), core.player_of(1)}, delay, recorder.finish(what, {}));
}

} // namespace jasper::audio::listening
