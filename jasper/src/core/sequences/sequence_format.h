/// @file
/// The engine's sequence commands and the words sequence manifests use for them.
#pragma once

#include <array>
#include <cstdint>
#include <map>
#include <string>
#include <string_view>
#include <vector>

#include "compilers/manifests.h"

namespace jasper::sequence_format
{

inline constexpr const char* kSchema = "capsule.sequence/1";

/// The engine's commands, in its order.
enum class Operation : int
{
   End, Wait, WaitFor, Fade, VideoMode, BgLoad, BgShow, BgPos, BgScroll, Blend, BlendRamp, SprLoad, SprShow, SprPos,
   SprMove, SprAnim, SprObjWindow, SprAffine, SprBlend, Emitter, PalAnim, PalFadeColor, PalFade, Scanline, Window,
   WindowMove, TextBox, TextStyle, Text, TextClear, MapShow, MapCamera, MapScroll, Song, SongFade, Sfx, Jump, Branch,
   Repeat, ForEach, Next, Goto,
};

/// A command's name as the engine's tools write it.
const std::string& operation_name(Operation operation);

/// The keys each command of a manifest takes. Some stand for a command of another name.
const std::map<std::string, manifests::Keys>& command_keys();

/// The console's keys, in the order of their bits.
const std::vector<std::string>& keys();

/// What blending draws on, with the engine's bits.
const std::map<std::string, int>& layers();

using Words = std::vector<std::string>;

const Words& blend_modes();
const Words& text_targets();
const Words& alignments();
const Words& waits();

inline constexpr const char* kSmallTextTarget = "bg3";
inline constexpr int kExitOnSongEnd = 4;

/// A stage's flags, with the engine's bits.
const std::map<std::string, int>& stage_flags();

/// The asset that stands for a list's current item.
inline constexpr const char* kItem = "$item";
inline constexpr uint32_t kItemKey = 0xFFFFFFFF;

/// @name Targets
///@{
inline constexpr int kNoTarget = 0xFF;
inline constexpr int kExitFlag = 0x80;
///@}

/// @name Limits
///@{
inline constexpr int kMaxStages = 128;
inline constexpr int kMaxExits = 127;
inline constexpr int kMaxConditions = 255;
inline constexpr int kMaxLists = 255;
inline constexpr int kMaxLoopDepth = 2;
inline constexpr int kMaxCombos = 255;
inline constexpr int kMaxCommands = 0xFFFF;
inline constexpr int kMaxMacroDepth = 8;
inline constexpr int kMaxWeight = 16;
inline constexpr int kMinSpeed = 2;
inline constexpr int kMaxSpeed = 16;
inline constexpr int kLastVideoMode = 2;
inline constexpr int kLastPalette = 15;
///@}

/// @name How arguments are packed
///@{
inline constexpr int kByteBits = 8;
inline constexpr int kWordBits = 16;
inline constexpr int kBgBits = 2;
inline constexpr int kWeightBits = 5;
inline constexpr int kWordMask = 0xFFFF;
inline constexpr int kFadeIn = 1;
inline constexpr int kFadeWhite = 2;
inline constexpr int kAlignShift = 3;
inline constexpr int kTypedShift = 5;
inline constexpr int kSpritePaletteBit = 16;
inline constexpr double kOne = 256.0;            ///< Fixed point numbers have eight binary places.
inline constexpr double kTurnDegrees = 360.0;
inline constexpr double kTurnUnits = 65536.0;
///@}

} // namespace jasper::sequence_format

/// Reads the numbers and names of sequence commands as the engine's tool does, which also takes numbers in texts. Each
/// throws ManifestError.
namespace jasper::sequence_values
{

/// A whole number, cut off after the point.
int64_t whole(const json::Value& value, const std::string& where);

/// A number with a part after its point.
double number(const json::Value& value, const std::string& where);

/// A number of so many bits.
int64_t unsigned_number(const json::Value& value, int bits, const std::string& where, const std::string& name);

/// The 16 bits of a signed whole number.
int64_t signed_word(const json::Value& value, const std::string& where);

/// The 16 bits of a signed fixed point number.
int64_t fixed(const json::Value& value, const std::string& where);

/// An asset's key from its reference ("kind:NAME").
uint32_t asset(const json::Value& value, const std::string& where);

/// A bit per key named.
int keys(const json::Value& value, const std::string& where);

/// A bit per blend layer named.
int layers(const json::Value& value, const std::string& where);

/// A bit per palette of specifications such as "bg:0-3", "obj:5" and "bg:all"; sprites' palettes come second.
uint32_t palettes(const json::Value& value, const std::string& where);

/// A "#rrggbb" color as the console's number.
int color(const json::Value& value, const std::string& where);

/// A sorted list of names as messages show it.
std::string listed(std::vector<std::string> names);

} // namespace jasper::sequence_values
