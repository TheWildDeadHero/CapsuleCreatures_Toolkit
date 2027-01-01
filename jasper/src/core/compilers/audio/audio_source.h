/// @file
/// Writes an audio manifest as the C++ table a game is built with.
#pragma once

#include <string>
#include <vector>

#include "compilers/audio/audio_manifest.h"
#include "ordered_map.h"

namespace jasper::audio
{

/// Bytes of a part file before the next one starts.
inline constexpr int kPartBytes = 1 << 20;

/// What a manifest uses, by category, with how often.
using AudioUsage = OrderedMap<OrderedMap<int>>;

/// Compiles a manifest without problems.
/// @param name        its file's name
/// @param parts       files the samples and songs are spread over; 0 keeps them in the table's file
/// @param part_bytes  bytes of a part before the next one starts
/// @return the table's file, then the parts
std::vector<std::string> write_source(const AudioManifest& manifest, const std::string& name, int parts = 0,
                                      int part_bytes = kPartBytes);

/// What a manifest uses: sections, kinds of voices and commands of songs.
AudioUsage audio_usage(const AudioManifest& manifest);

} // namespace jasper::audio
