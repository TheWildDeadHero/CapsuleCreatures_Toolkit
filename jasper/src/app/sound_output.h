/// @file
/// Sounds of the Studio, played by Haiku's Media Kit.
#pragma once

#include <SoundPlayer.h>

#include "panels/panel.h"

namespace jasper::app
{

/// A sound that plays from its making until it is cancelled or gone.
class SoundOutput : public WaitingWork
{
public:
   /// Starts the sound; throws FileError when there is no way to play it.
   explicit SoundOutput(PlayableSound sound);

   void cancel() override;

private:
   static media_raw_audio_format format_of(const PlayableSound& sound);

   /// Gives the next samples, in the Media Kit's own thread; silence comes after the last one.
   static void fill(void* output, void* buffer, size_t size, const media_raw_audio_format& format);

   PlayableSound sound_;
   media_raw_audio_format format_;
   size_t next_ = 0;   ///< The sample that is played next; the Media Kit's thread alone uses it once the sound runs.

   // The player's thread reads what is above, so it ends first.
   BSoundPlayer player_;
};

} // namespace jasper::app
