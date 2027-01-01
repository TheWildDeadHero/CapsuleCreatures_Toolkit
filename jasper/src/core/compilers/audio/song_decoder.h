/// @file
/// Reads a song's bytes from front to back: listings and checks.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "compilers/audio/song_assembler.h"

namespace jasper::audio
{

/// A command read from a song's bytes.
struct DecodedCommand
{
   int at;                                   ///< Where it starts.
   int size;                                 ///< Its bytes.
   std::string text;                         ///< It as a listing writes it, without the target.
   std::optional<int> target = {};           ///< The place it goes to.
   std::optional<std::string> error = {};    ///< What is wrong with it.
};

/// Every command of a song.
std::vector<DecodedCommand> decode(const Bytes& data);

/// A listing the assembler reads.
std::string disassemble(const Bytes& data, const std::vector<int>& tracks);

/// What is wrong with a song.
/// @param where  what messages call it
std::vector<std::string> check_song(const AssembledSong& song, const std::string& where);

} // namespace jasper::audio
