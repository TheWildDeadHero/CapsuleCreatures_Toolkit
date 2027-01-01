/// @file
/// How loud a held note is from frame to frame: the curve the instrument editor draws.
#pragma once

#include <vector>

#include "json/value.h"

namespace jasper::audio
{

/// Numbers of an envelope.
struct Envelope
{
   int attack = 0;
   int decay = 0;
   int sustain = 0;
   int release = 0;

   static Envelope of(const json::Object& voice);
};

/// The level of each frame, and the highest there can be.
struct EnvelopeCurve
{
   std::vector<int> levels;
   int highest;
};

namespace envelopes
{

/// Frames shown after the note ends.
inline constexpr int kTail = 240;

/// The curve of a voice whose note is held for some frames.
EnvelopeCurve of(const json::Object& voice, int held);

} // namespace envelopes

} // namespace jasper::audio
