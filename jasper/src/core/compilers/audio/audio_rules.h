/// @file
/// The limits of an audio manifest and the names it uses.
#pragma once

#include <array>
#include <cstdint>
#include <optional>
#include <string>
#include <vector>

#include "json/value.h"

namespace jasper::audio::rules
{

inline constexpr const char* kSchema = "capsule.audio/1";

/// @name The mixer: its defaults and limits
///@{
inline constexpr int kDefaultRate = 13379;
inline constexpr int kDefaultChannels = 5;
inline constexpr int kMaxChannels = 12;
inline constexpr int kDefaultMasterVolume = 12;
inline constexpr int kMaxMasterVolume = 15;
inline constexpr int kDefaultDacBits = 8;
inline constexpr int kMinDacBits = 6;
inline constexpr int kMaxDacBits = 9;
///@}

inline constexpr int kMaxPlayers = 8;
inline constexpr int kMaxAllTracks = 40;   ///< Of all players together.
inline constexpr int kClipTracks = 4;      ///< Tracks the clip players use.
inline constexpr int kSetVoices = 128;     ///< Voices of an instrument set.
inline constexpr int kWaveDigits = 32;
inline constexpr int kKeys = 128;          ///< Of a key map.
inline constexpr int kDefaultKey = 60;     ///< The key a sound plays at its own speed with.
inline constexpr int kMaxPriority = 255;
inline constexpr int kMaxReverb = 127;

/// @name The largest numbers of a tone
///@{
inline constexpr int kToneEnvelopeMax = 7;   ///< Attack, decay and release.
inline constexpr int kToneSustainMax = 15;
inline constexpr int kMaxDuty = 3;
inline constexpr int kMaxToneLength = 63;
inline constexpr int kMaxNoisePeriod = 1;
///@}

/// The mixing rates.
inline constexpr std::array<int, 12> kRates = {5734, 7884, 10512, 13379, 15768, 18157,
                                               21024, 26758, 31536, 36314, 40137, 42048};

/// @name Formats of samples
///@{
inline constexpr const char* kPlain = "pcm8";         ///< Whole bytes.
inline constexpr const char* kCompressed = "dpcm4";
///@}

/// A section of the manifest and the kind of key its entries have.
struct Section
{
   const char* name;
   const char* kind;
};

inline constexpr std::array<Section, 7> kSections = {{
   {"samples", "sample"}, {"waves", "wave"}, {"keymaps", "keymap"}, {"voice_banks", "bank"},
   {"instrument_sets", "instruments"}, {"songs", "song"}, {"clips", "clip"},
}};

/// Kinds of voices, in the order of the engine's numbers.
const std::vector<std::string>& voice_kinds();

/// Kinds of voices that are made by the tone channels.
const std::vector<std::string>& tone_kinds();

/// The number in a value: true and false count as 1 and 0, as in the engine's tools.
std::optional<int64_t> whole(const json::Value& value);

/// The number in a value, a decimal without its fraction, or nothing for anything else. A number too large for 64 bits
/// becomes one that is still beyond every limit.
std::optional<int64_t> cut(const json::Value& value);

/// The place of a rate in the list, or -1.
int rate_index(const json::Value& rate);

} // namespace jasper::audio::rules
