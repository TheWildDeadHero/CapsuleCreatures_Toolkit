/// @file
/// See sound_output.h.
#include "sound_output.h"

#include <algorithm>
#include <cstring>
#include <span>

#include "errors.h"
#include "text.h"

namespace jasper::app
{

namespace
{

constexpr const char* kPlayerName = "ProjectJasper";
constexpr uint32 kSides = 2;

/// Bytes handed over at a time: short enough that the playhead and the sound agree.
constexpr size_t kBufferSize = 4096;

} // namespace

SoundOutput::SoundOutput(PlayableSound sound) :
   sound_(std::move(sound)), format_(format_of(sound_)), player_(&format_, kPlayerName, fill, nullptr, this)
{
   status_t status = player_.InitCheck();

   if (status == B_OK)
   {
      status = player_.Start();
   }

   if (status != B_OK)
   {
      throw FileError(message("no sound output (", strerror(status), ")"));
   }

   player_.SetHasData(true);
}

void SoundOutput::cancel()
{
   player_.Stop();
}

media_raw_audio_format SoundOutput::format_of(const PlayableSound& sound)
{
   media_raw_audio_format format = media_raw_audio_format::wildcard;
   format.frame_rate = static_cast<float>(sound.rate);
   format.channel_count = kSides;
   format.format = media_raw_audio_format::B_AUDIO_SHORT;
   format.byte_order = B_MEDIA_HOST_ENDIAN;
   format.buffer_size = kBufferSize;
   return format;
}

void SoundOutput::fill(void* output, void* buffer, size_t size, const media_raw_audio_format&)
{
   auto& self = *static_cast<SoundOutput*>(output);
   const std::vector<int16_t>& samples = *self.sound_.samples;
   std::span<int16_t> room(static_cast<int16_t*>(buffer), size / sizeof(int16_t));
   size_t count = std::min(room.size(), samples.size() - self.next_);
   auto end = std::copy_n(samples.begin() + static_cast<std::ptrdiff_t>(self.next_), count, room.begin());
   std::fill(end, room.end(), int16_t{0});
   self.next_ += count;
}

} // namespace jasper::app
