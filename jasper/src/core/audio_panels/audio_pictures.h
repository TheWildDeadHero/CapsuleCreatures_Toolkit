/// @file
/// The colors of the Audio page's pictures, their zoom, and the pictures that stand still.
#pragma once

#include <cstdint>
#include <functional>
#include <optional>
#include <string>
#include <vector>

#include "audio/instruments.h"
#include "compilers/colors.h"
#include "compilers/images.h"
#include "panels/node.h"

namespace jasper::audio_pictures
{

/// The largest width of a picture; longer songs are drawn narrower.
inline constexpr int kWidest = 12000;

/// The width at which a song or chart is shown whole.
inline constexpr int kFitWidth = 900;

/// Pixels of a dash and of the gap after it.
inline constexpr int kDash = 4;

/// @name Colors
///@{
inline constexpr Rgb kBackground = {28, 30, 36};
inline constexpr Rgb kGrid = {58, 62, 72};
inline constexpr Rgb kText = {200, 204, 212};
inline constexpr Rgb kPlayhead = {255, 255, 255};
inline constexpr Rgb kLoop = {255, 180, 60};
inline constexpr Rgb kOther = {150, 150, 150};
inline constexpr Rgb kSteal = {255, 60, 60};
///@}

/// How strongly the color of a silent track shows.
inline constexpr int kFaint = 60;

/// The color of a track.
Rgb of_track(int64_t track);

/// A color that shines through a little only.
/// @param strength  up to 255, which leaves it as it is
Rgb faint(Rgb color, int strength = kFaint);

/// A color made darker; 100 leaves it as it is, 200 halves it.
Rgb darker(Rgb color, int percent);

/// How large a zoom slider's position shows things.
double zoom_of(int position);

/// The slider's position that shows something about so large.
int position_of(double zoom);

/// A zoom slider.
Node zoom_slider(int position, std::function<void(int position)> set);

/// An empty picture.
PixelImage empty(int w, int h);

/// Draws a dashed upright line.
void dashes(PixelImage& image, int x, int top, int bottom, Rgb color, int dash = kDash);

/// How loud a held note is in every frame.
/// @param levels   the levels; empty for a voice without an envelope
/// @param highest  the highest level there can be
/// @param held     the frames the note is held
Node envelope(const std::vector<int>& levels, int highest, int held);

/// Keys in a row, the last included.
struct Keys
{
   int first;
   int last;

   bool operator==(const Keys&) const = default;
};

/// All keys, colored by the voice each plays.
/// @param values    the voice's number for each key; empty for none
/// @param selected  the chosen keys, or nothing
/// @param pick      told the key of a click, and each key a drag comes to
Node keys(const std::vector<int>& values, const std::optional<Keys>& selected,
          std::function<void(int key, bool is_drag)> pick);

/// The banks and which part of them each instrument set reads.
Node banks(const std::vector<audio::BankWindows>& banks, const std::string& current);

} // namespace jasper::audio_pictures
