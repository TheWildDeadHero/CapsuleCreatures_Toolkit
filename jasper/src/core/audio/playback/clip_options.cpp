/// @file
/// See clip_options.h.
#include "audio/playback/clip_options.h"

#include <initializer_list>

#include "compilers/audio/song_format.h"

namespace jasper::audio
{

namespace
{

using namespace song_format;

constexpr int kSevenBits = 0x7F;
constexpr int kKeyShift = 8;
constexpr int kPitchRound = 0x80;
constexpr int kPanMiddle = 64;

/// @name Extended commands
///@{
constexpr int kExtRelease = 2;
constexpr int kExtHold = 3;
constexpr int kExtStart = 4;
///@}

/// The engine's own program holds a clip this long; without a hold it ends unheard.
constexpr int kUsualHold = 140;

/// Commands as the numbers they are made of.
void add(Bytes& song, std::initializer_list<int> numbers)
{
   for (int number : numbers)
   {
      song.push_back(static_cast<uint8_t>(number));
   }
}

} // namespace

PlayedSong ClipOptions::song_of(const PlayedVoice& voice) const
{
   int rounded = static_cast<int16_t>(pitch + kPitchRound);
   int key = rounded >> kKeyShift & kSevenBits;
   int tune = rounded >> 1 & kSevenBits;

   PlayedSong song;
   add(song.data, {kFineTune, tune, kJump, 0, 0});

   // The second track only tunes itself before it plays what the first one jumps to.
   int second = static_cast<int>(song.data.size());
   add(song.data, {kFineTune, (tune + chorus) & kSevenBits});
   song.data[static_cast<size_t>(second - kTargetBytes)] = static_cast<uint8_t>(song.data.size());

   add(song.data, {kProgram, 0, kVolume, volume & kSevenBits, kExtended, kExtStart});
   bytes::add(song.data, offset);
   add(song.data, {kExtended, kExtRelease, release, kPan, (pan + kPanMiddle) & kSevenBits, kNoteFirst, key, kVolumeMax,
                   kExtended, kExtHold});
   bytes::add(song.data, static_cast<uint16_t>(hold));
   add(song.data, {kNoteOff, kEnd});

   song.tracks = chorus != 0 ? std::vector<int>{0, second} : std::vector<int>{0};
   song.priority = priority;
   song.voice = voice;
   return song;
}

const std::vector<ClipField>& ClipField::all()
{
   static constexpr ClipOptions kUsual;
   static constexpr int kByteMax = std::numeric_limits<uint8_t>::max();
   static const std::vector<ClipField> fields = {
      {"volume", &ClipOptions::volume, 0, ClipOptions::kVolumeMax, kUsual.volume},
      {"pan", &ClipOptions::pan, ClipOptions::kPanLowest, ClipOptions::kPanHighest, kUsual.pan},
      {"pitch", &ClipOptions::pitch, std::numeric_limits<int16_t>::min(), std::numeric_limits<int16_t>::max(),
       kUsual.pitch},
      {"hold", &ClipOptions::hold, 0, std::numeric_limits<uint16_t>::max(), kUsualHold},
      {"release", &ClipOptions::release, 0, kByteMax, kUsual.release},
      {"chorus", &ClipOptions::chorus, 0, kByteMax, kUsual.chorus},
      {"priority", &ClipOptions::priority, 0, kByteMax, kUsual.priority},
   };
   return fields;
}

} // namespace jasper::audio
