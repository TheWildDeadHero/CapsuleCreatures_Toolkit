/// @file
/// See wav_file.h.
#include "compilers/audio/wav_file.h"

#include <algorithm>
#include <bit>
#include <map>
#include <optional>
#include <span>
#include <string>
#include <tuple>

#include "compilers/audio/song_format.h"
#include "compilers/manifests.h"

namespace jasper::audio
{

namespace
{

constexpr size_t kNameBytes = 4;
constexpr size_t kChunkHead = 8;

/// @name Places in the "fmt " chunk
///@{
constexpr size_t kFormatChannels = 2;
constexpr size_t kFormatRate = 4;
constexpr size_t kFormatAlign = 12;
constexpr size_t kFormatBits = 14;
///@}

/// @name Places in the "smpl" chunk
///@{
constexpr size_t kSamplerKey = 12;
constexpr size_t kSamplerFraction = 16;
constexpr size_t kSamplerLoops = 28;
constexpr size_t kSamplerLoopType = 40;
constexpr size_t kSamplerLoopStart = 44;
constexpr size_t kSamplerLoopEnd = 48;
///@}

/// The tuning is a part of a key in 32 bits.
constexpr double kFractionScale = 4294967296.0 * 100.0;
constexpr double kByteZero = 128;
constexpr int kFloatingPoint = 3;   ///< The tag of samples that are decimals.

using Raw = std::span<const uint8_t>;
using Chunks = std::map<std::string, Bytes>;

/// The kind of samples: the format's tag, bytes and bits of each.
using Kind = std::tuple<int, int, int>;

/// A whole number of 1 to 4 bytes with a sign, from -1 to 1.
double signed_sample(Raw raw)
{
   int unused = static_cast<int>(sizeof(uint32_t) - raw.size()) * bytes::kBitsPerByte;
   return static_cast<int32_t>(bytes::number(raw) << unused) / -static_cast<double>(INT32_MIN);
}

double unsigned_byte(Raw raw)
{
   return (raw[0] - kByteZero) / kByteZero;
}

double float_sample(Raw raw)
{
   return std::bit_cast<float>(bytes::number(raw));
}

double double_sample(Raw raw)
{
   uint64_t low = bytes::number(raw.first(sizeof(uint32_t)));
   uint64_t high = bytes::number(raw.last(sizeof(uint32_t)));
   return std::bit_cast<double>(high << (sizeof(uint32_t) * bytes::kBitsPerByte) | low);
}

/// The kinds that are read, and how.
using Readers = std::map<Kind, double (*)(Raw)>;

const Readers& kinds()
{
   static const Readers kReaders = {
      {{1, 1, 8}, unsigned_byte}, {{1, 2, 16}, signed_sample}, {{1, 3, 24}, signed_sample},
      {{1, 4, 32}, signed_sample}, {{kFloatingPoint, 4, 32}, float_sample}, {{kFloatingPoint, 8, 64}, double_sample},
   };
   return kReaders;
}

template <typename T>
T number_at(const Bytes& data, size_t at)
{
   if (at + sizeof(T) > data.size())
   {
      throw ManifestError("a chunk is too short");
   }

   return static_cast<T>(bytes::number(std::span(data).subspan(at, sizeof(T))));
}

uint32_t word(const Bytes& data, size_t at)
{
   return number_at<uint32_t>(data, at);
}

std::string name_at(const Bytes& data, size_t at)
{
   auto start = data.begin() + static_cast<std::ptrdiff_t>(at);
   return std::string(start, start + kNameBytes);
}

Kind check_format(const Bytes& format)
{
   if (number_at<uint16_t>(format, kFormatChannels) != 1)
   {
      throw ManifestError("not mono");
   }

   int tag = number_at<uint16_t>(format, 0);
   int align = number_at<uint16_t>(format, kFormatAlign);
   int bits = number_at<uint16_t>(format, kFormatBits);

   if (!kinds().contains({tag, align, bits}))
   {
      manifests::refuse("unsupported sample format (tag, align, bits) (", tag, ", ", align, ", ", bits, ")");
   }

   return {tag, align, bits};
}

Chunks chunks_of(const Bytes& data)
{
   if (data.size() < kChunkHead + kNameBytes || name_at(data, 0) != "RIFF")
   {
      throw ManifestError("not a RIFF file");
   }

   if (uint64_t{word(data, kNameBytes)} + kChunkHead != data.size())
   {
      throw ManifestError("the RIFF length does not match the file");
   }

   if (name_at(data, kChunkHead) != "WAVE")
   {
      throw ManifestError("not a WAVE file");
   }

   Chunks chunks;
   size_t position = kChunkHead + kNameBytes;

   while (position + kChunkHead <= data.size())
   {
      std::string name = name_at(data, position);
      size_t size = word(data, position + kNameBytes);
      size_t start = position + kChunkHead;

      if (size > data.size() - start)
      {
         manifests::refuse("a chunk runs past the end of the file (offset ", position, ")");
      }

      auto first = data.begin() + static_cast<std::ptrdiff_t>(start);
      Bytes body(first, first + static_cast<std::ptrdiff_t>(size));

      if (name == "fmt ")
      {
         // A wrong one is refused where it stands, before what follows it.
         check_format(body);
      }

      if (!name.starts_with("agb") || size >= sizeof(uint32_t))
      {
         chunks[name] = std::move(body);
      }

      // A chunk of an odd size has a byte after it.
      position = start + size + (size & 1);
   }

   return chunks;
}

uint32_t stored(const Chunks& chunks, const std::string& name)
{
   auto chunk = chunks.find(name);
   return chunk != chunks.end() ? word(chunk->second, 0) : 0;
}

void read_sampler(const Bytes& sampler, WavFile& file)
{
   file.key = static_cast<int>(std::min<uint32_t>(word(sampler, kSamplerKey), song_format::kMaxKey));
   file.tune = word(sampler, kSamplerFraction) / kFractionScale;
   uint32_t loops = word(sampler, kSamplerLoops);

   if (loops > 1)
   {
      throw ManifestError("more than one loop in the smpl chunk");
   }

   if (loops == 0)
   {
      return;
   }

   if (word(sampler, kSamplerLoopType) != 0)
   {
      throw ManifestError("an unsupported loop type");
   }

   file.loop_start = word(sampler, kSamplerLoopStart);
   uint32_t end = word(sampler, kSamplerLoopEnd) + 1;
   file.loop_end = static_cast<int>(std::min<size_t>(end, file.values.size()));
   file.loop = true;
}

} // namespace

WavFile WavFile::read(const Bytes& data)
{
   Chunks chunks = chunks_of(data);
   auto format = chunks.find("fmt ");

   if (format == chunks.end())
   {
      throw ManifestError("no fmt chunk");
   }

   Kind kind = check_format(format->second);
   WavFile file;
   file.rate = word(format->second, kFormatRate);
   auto raw = chunks.find("data");

   if (raw == chunks.end())
   {
      throw ManifestError("no data chunk");
   }

   auto sample = kinds().at(kind);
   auto width = static_cast<size_t>(std::get<1>(kind));

   for (size_t at = 0; at + width <= raw->second.size(); at += width)
   {
      file.values.push_back(sample(std::span(raw->second).subspan(at, width)));
   }

   file.loop_end = static_cast<int>(file.values.size());
   file.stored_pitch = stored(chunks, "agbp");
   file.stored_length = stored(chunks, "agbl");

   if (auto sampler = chunks.find("smpl"); sampler != chunks.end())
   {
      read_sampler(sampler->second, file);
   }

   return file;
}

} // namespace jasper::audio
