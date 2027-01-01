/// @file
/// The bytes of a song: lengths, commands and the names a listing gives them.
#pragma once

#include <cstdint>
#include <string>
#include <vector>

namespace jasper::audio
{

/// What follows a command of a song.
enum class SongArgument
{
   Byte,
   SignedByte,
   Target,      ///< A place in the song, two bytes.
   TwoBytes,
   FourBytes,
};

/// A command with a name.
struct SongCommand
{
   const char* name;
   uint8_t code;                          ///< Its byte (of an extended command, the byte after the first).
   std::vector<SongArgument> arguments;
};

namespace song_format
{

inline constexpr int kArgumentMax = 0x7F;    ///< Largest argument that may stand without its command.
inline constexpr int kCommandFirst = 0x80;   ///< First byte that is a command.
inline constexpr int kNoteFirst = 0x80;
inline constexpr int kWaitFirst = 0xB1;

/// @name The commands
///@{
inline constexpr int kEnd = 0xE2;
inline constexpr int kJump = 0xE3;
inline constexpr int kCall = 0xE4;
inline constexpr int kReturn = 0xE5;
inline constexpr int kRepeat = 0xE6;
inline constexpr int kVariable = 0xE7;
inline constexpr int kPriority = 0xE8;
inline constexpr int kTempo = 0xE9;
inline constexpr int kTranspose = 0xEA;
inline constexpr int kProgram = 0xEB;    ///< Also the first command whose byte may be left out when repeated.
inline constexpr int kVolume = 0xEC;
inline constexpr int kPan = 0xED;
inline constexpr int kBend = 0xEE;
inline constexpr int kBendRange = 0xEF;
inline constexpr int kLfoSpeed = 0xF0;
inline constexpr int kLfoDelay = 0xF1;
inline constexpr int kModDepth = 0xF2;
inline constexpr int kModType = 0xF3;
inline constexpr int kFineTune = 0xF4;
inline constexpr int kExtended = 0xF5;   ///< Starts an extended command.
inline constexpr int kNoteOff = 0xF6;    ///< Ends a held note.
inline constexpr int kReservedFirst = 0xF7;
///@}

inline constexpr int kVariableOperations = 18;
inline constexpr int kVariableFirstJump = 6;   ///< The first operation that jumps.
inline constexpr int kVariables = 16;          ///< Of a player.
inline constexpr int kNoteArguments = 3;       ///< Most arguments of a note: key, velocity, extra ticks.
inline constexpr int kTargetBytes = 2;
inline constexpr int kMaxKey = 127;
inline constexpr int kOctave = 12;             ///< Keys of an octave.

/// Ticks of each note and waiting command.
const std::vector<int>& lengths();

/// The place of a length in the table, or -1.
int length_index(int64_t ticks);

/// The last note command.
int note_last();

/// The commands with a byte of their own. The variable command's arguments are read by hand.
const std::vector<SongCommand>& commands();

const std::vector<SongCommand>& extended_commands();

/// @name A command by its name or byte, or null
///@{
const SongCommand* command(const std::string& name);
const SongCommand* command(int code);
const SongCommand* extended(const std::string& name);
const SongCommand* extended(int code);
///@}

constexpr bool is_note(int code)
{
   return code >= kNoteFirst && code < kWaitFirst;
}

constexpr bool is_wait(int code)
{
   return code >= kWaitFirst && code < kEnd;
}

/// Whether a command's byte may be left out when it comes again.
constexpr bool is_running(int code)
{
   return is_note(code) || (code >= kProgram && code < kReservedFirst);
}

/// Bytes of an argument.
int bytes_of(SongArgument argument);

/// A key as a listing writes it: 60 is c4.
std::string key_name(int key);

/// A key from its name ("c4", "f#3", "as2") or number; throws ManifestError.
int parse_key(const std::string& text, const std::string& where);

/// A number of a listing; throws ManifestError.
int64_t parse_number(const std::string& text, const std::string& where);

} // namespace song_format

} // namespace jasper::audio
