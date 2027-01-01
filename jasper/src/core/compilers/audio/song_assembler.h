/// @file
/// Makes a song from its listing: a command per line, "@name:" labels, "#" and ";" comments.
#pragma once

#include <string>
#include <vector>

#include "bytes.h"

namespace jasper::audio
{

/// Most tracks of a song.
inline constexpr int kMaxTracks = 16;

/// A song's bytes.
struct AssembledSong
{
   Bytes data;                ///< The commands of all tracks.
   std::vector<int> tracks;   ///< Where each track starts.
};

/// Makes a song; throws ManifestError that names the wrong line.
/// @param text  the listing
/// @param name  what messages call it
AssembledSong assemble(const std::string& text, const std::string& name = "song");

/// The words of a line, without the blanks between them.
std::vector<std::string> words_in(const std::string& line);

} // namespace jasper::audio
