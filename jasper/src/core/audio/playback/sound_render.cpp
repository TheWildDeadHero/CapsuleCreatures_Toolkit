/// @file
/// See sound_render.h.
#include "audio/playback/sound_render.h"

#include <algorithm>
#include <limits>

#include "collections.h"
#include "text.h"

namespace jasper::audio
{

namespace
{

void add_text(Bytes& file, std::string_view text)
{
   file.insert(file.end(), text.begin(), text.end());
}

} // namespace

int RenderOptions::frames() const
{
   return std::max(seconds, 1) * kFramesPerSecond;
}

double SoundRender::seconds() const
{
   return static_cast<double>(samples.size()) / kSides / rate;
}

int SoundRender::frame_at(double at_seconds) const
{
   return static_cast<int>(at_seconds * rate / samples_per_frame) + 1;
}

std::string SoundRender::summary() const
{
   std::string ending =
      end.frame ? message("ends on frame ", *end.frame, " (status ", end.status_frame.value_or(0), ")") : "did not end";
   return message(what, ": ", count_of(frames), " frames, ", ending, ", ", rate, " Hz");
}

int SoundRender::tracks_running(int frame, std::optional<int> player) const
{
   const std::vector<TrackState>& tracks = at(frames, frame).tracks;
   int running = 0;

   for (size_t i = 0; i < tracks.size(); i++)
   {
      running += tracks[i].is_running && (!player || owners[i].player == *player) ? 1 : 0;
   }

   return running;
}

std::vector<std::pair<int, int>> SoundRender::peaks(int parts) const
{
   int64_t count = static_cast<int64_t>(samples.size()) / kSides;
   std::vector<std::pair<int, int>> found;

   for (int i = 0; i < parts && count > 0; i++)
   {
      int64_t from = i * count / parts;
      int64_t to = std::max((i + 1) * count / parts, from + 1);
      auto [low, high] = std::minmax_element(samples.begin() + from * kSides, samples.begin() + to * kSides);
      found.emplace_back(*low, *high);
   }

   return found;
}

Bytes SoundRender::to_wav() const
{
   return to_wav(rate, samples);
}

Bytes SoundRender::to_wav(int rate, std::span<const int16_t> samples)
{
   constexpr uint32_t kHeaderBytes = 44;
   constexpr uint32_t kChunkBytes = 8;
   constexpr uint32_t kFormatBytes = 16;
   constexpr uint16_t kPcm = 1;
   constexpr uint16_t kBlockBytes = kSides * sizeof(int16_t);
   constexpr uint16_t kSampleBits = sizeof(int16_t) * bytes::kBitsPerByte;

   uint32_t size = static_cast<uint32_t>(samples.size_bytes());
   uint32_t per_second = static_cast<uint32_t>(rate);
   Bytes file;
   file.reserve(kHeaderBytes + size);

   add_text(file, "RIFF");
   bytes::add(file, kHeaderBytes - kChunkBytes + size);
   add_text(file, "WAVEfmt ");
   bytes::add(file, kFormatBytes);
   bytes::add(file, kPcm);
   bytes::add(file, static_cast<uint16_t>(kSides));
   bytes::add(file, per_second);
   bytes::add(file, per_second * kBlockBytes);
   bytes::add(file, kBlockBytes);
   bytes::add(file, kSampleBits);
   add_text(file, "data");
   bytes::add(file, size);

   for (int16_t sample : samples)
   {
      bytes::add(file, sample);
   }

   return file;
}

} // namespace jasper::audio
