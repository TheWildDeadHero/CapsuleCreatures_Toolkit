/// @file
/// See song_format.h.
#include "compilers/audio/song_format.h"

#include <algorithm>
#include <array>
#include <cctype>
#include <optional>

#include "collections.h"
#include "compilers/manifests.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::audio::song_format
{

namespace
{

/// The octave of key 0 has the number -1.
constexpr int kLowestOctave = 1;

/// @name The table of lengths: every tick up to a place, then the multiples of some steps up to a whole note
///@{
constexpr int kShortLengths = 25;
constexpr int kWholeNote = 96;
constexpr int kFineStep = 4;
constexpr int kCoarseStep = 6;
///@}

constexpr std::array<const char*, kOctave> kKeyNames = {"c", "cs", "d", "ds", "e", "f",
                                                        "fs", "g", "gs", "a", "as", "b"};

/// The place of a natural key's letter is its number in the octave.
constexpr std::string_view kNaturalKeys = "c d ef g a b";

constexpr int kDecimal = 10;

const SongCommand* find(const std::vector<SongCommand>& all, const std::string& name)
{
   auto found = std::ranges::find_if(all, [&](const SongCommand& one) { return name == one.name; });
   return found != all.end() ? &*found : nullptr;
}

const SongCommand* find(const std::vector<SongCommand>& all, int code)
{
   auto found = std::ranges::find_if(all, [&](const SongCommand& one) { return code == one.code; });
   return found != all.end() ? &*found : nullptr;
}

/// The key a name such as "f#3" stands for (-1: one out of range), or nothing for another text.
std::optional<int64_t> named_key(const std::string& text)
{
   size_t note = text.empty() ? std::string::npos
      : kNaturalKeys.find(static_cast<char>(std::tolower(static_cast<unsigned char>(text[0]))));

   if (note == std::string::npos || text[0] == ' ')
   {
      return std::nullopt;
   }

   constexpr size_t kSharpLetters = 2;   // a key with its sharp
   bool is_sharp = text.size() > 1 && (text[1] == 's' || text[1] == '#');
   std::string octave = text.substr(is_sharp ? kSharpLetters : 1);
   std::string digits = octave.starts_with('-') ? octave.substr(1) : octave;

   if (digits.empty() || digits.find_first_not_of("0123456789") != std::string::npos)
   {
      return std::nullopt;
   }

   std::optional<int64_t> number = whole_number(octave, kDecimal);

   if (!number || *number > kMaxKey || *number < -kLowestOctave)
   {
      return -1;
   }

   return (*number + kLowestOctave) * kOctave + static_cast<int64_t>(note) + (is_sharp ? 1 : 0);
}

} // namespace

const std::vector<int>& lengths()
{
   static const std::vector<int> table = []
   {
      std::vector<int> made;

      for (int n = 0; n <= kWholeNote; n++)
      {
         if (n < kShortLengths || n % kFineStep == 0 || n % kCoarseStep == 0)
         {
            made.push_back(n);
         }
      }

      return made;
   }();
   return table;
}

int length_index(int64_t ticks)
{
   return place_of_first(lengths(), [&](int length) { return length == ticks; });
}

int note_last()
{
   return kNoteFirst + count_of(lengths()) - 1;
}

const std::vector<SongCommand>& commands()
{
   using enum SongArgument;
   static const std::vector<SongCommand> all = {
      {"END", kEnd, {}}, {"JUMP", kJump, {Target}}, {"CALL", kCall, {Target}}, {"RETURN", kReturn, {}},
      {"REPEAT", kRepeat, {Byte, Target}}, {"VAR", kVariable, {}}, {"PRIORITY", kPriority, {Byte}},
      {"TEMPO", kTempo, {Byte}}, {"TRANSPOSE", kTranspose, {SignedByte}}, {"PROGRAM", kProgram, {Byte}},
      {"VOLUME", kVolume, {Byte}}, {"PAN", kPan, {Byte}}, {"BEND", kBend, {Byte}}, {"BEND_RANGE", kBendRange, {Byte}},
      {"LFO_SPEED", kLfoSpeed, {Byte}}, {"LFO_DELAY", kLfoDelay, {Byte}}, {"MOD_DEPTH", kModDepth, {Byte}},
      {"MOD_TYPE", kModType, {Byte}}, {"FINE_TUNE", kFineTune, {Byte}},
   };
   return all;
}

const std::vector<SongCommand>& extended_commands()
{
   using enum SongArgument;

   // Each stands at the place of its byte.
   static const std::vector<SongCommand> all = []
   {
      std::vector<SongCommand> made = {
         {"ECHO_VOLUME", 0, {Byte}}, {"ECHO_LENGTH", 0, {Byte}}, {"RELEASE", 0, {Byte}}, {"HOLD", 0, {TwoBytes}},
         {"START_OFFSET", 0, {FourBytes}}, {"ATTACK", 0, {Byte}}, {"DECAY", 0, {Byte}}, {"SUSTAIN", 0, {Byte}},
         {"TONE_LENGTH", 0, {Byte}}, {"SWEEP", 0, {Byte}},
      };

      for (size_t i = 0; i < made.size(); i++)
      {
         made[i].code = static_cast<uint8_t>(i);
      }

      return made;
   }();
   return all;
}

const SongCommand* command(const std::string& name)
{
   return find(commands(), name);
}

const SongCommand* command(int code)
{
   return find(commands(), code);
}

const SongCommand* extended(const std::string& name)
{
   return find(extended_commands(), name);
}

const SongCommand* extended(int code)
{
   return find(extended_commands(), code);
}

int bytes_of(SongArgument argument)
{
   switch (argument)
   {
   case SongArgument::Byte:
   case SongArgument::SignedByte:
      return sizeof(uint8_t);

   case SongArgument::FourBytes:
      return sizeof(uint32_t);

   default:
      return sizeof(uint16_t);
   }
}

std::string key_name(int key)
{
   return message(kKeyNames[static_cast<size_t>(key % kOctave)], key / kOctave - kLowestOctave);
}

int parse_key(const std::string& text, const std::string& where)
{
   std::optional<int64_t> named = named_key(text);
   int64_t key = named ? *named : parse_number(text, where);

   if (key < 0 || key > kMaxKey)
   {
      manifests::refuse(where, ": key ", json::repr(text), " out of 0-", kMaxKey);
   }

   return static_cast<int>(key);
}

int64_t parse_number(const std::string& text, const std::string& where)
{
   std::optional<int64_t> number = written_number(text);

   if (!number)
   {
      manifests::refuse(where, ": ", json::repr(text), " is not a number");
   }

   return *number;
}

} // namespace jasper::audio::song_format
