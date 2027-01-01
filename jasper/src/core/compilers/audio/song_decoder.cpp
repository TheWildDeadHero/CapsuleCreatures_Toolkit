/// @file
/// See song_decoder.h.
#include "compilers/audio/song_decoder.h"

#include <algorithm>
#include <limits>
#include <set>

#include "collections.h"
#include "compilers/audio/song_format.h"
#include "text.h"

namespace jasper::audio
{

namespace
{

using namespace song_format;

constexpr int kByteDigits = 2;
constexpr const char* kRun = "RUN ";

class Decoder
{
public:
   explicit Decoder(const Bytes& data) : data_(data)
   {
   }

   std::vector<DecodedCommand> decode()
   {
      while (position_ < data_.size())
      {
         read_command();
      }

      return std::move(commands_);
   }

private:
   void read_command()
   {
      size_t start = position_;
      int command = data_[position_];
      bool is_run = command < kCommandFirst;
      target_.reset();
      error_.reset();

      if (is_run && !running_)
      {
         commands_.push_back({static_cast<int>(start), 1, message("BYTES ", command), std::nullopt,
                              "argument byte with no running command"});
         position_++;
         return;
      }

      if (is_run)
      {
         command = *running_;
      }
      else
      {
         position_++;
         running_ = is_running(command) ? std::optional(command) : running_;
      }

      std::string text = command_text(command, is_run);

      if (position_ > data_.size() && !error_)
      {
         error_ = "the command runs past the data's end";
      }

      int size = static_cast<int>(std::min(position_, data_.size()) - start);
      commands_.push_back({static_cast<int>(start), size, trimmed(text), target_, error_});
   }

   std::string command_text(int code, bool is_run)
   {
      if (is_note(code))
      {
         return (is_run ? kRun : message("NOTE ", at(lengths(), code - kNoteFirst), " ")) + note_text();
      }

      if (is_wait(code))
      {
         return message("WAIT ", at(lengths(), code - kWaitFirst));
      }

      if (code == kNoteOff)
      {
         std::string key = has_argument() ? key_name(data_[position_++]) : "";
         return (is_run ? kRun : "NOTE_OFF ") + key;
      }

      if (code == kExtended)
      {
         return extended_text(is_run);
      }

      if (code == kVariable)
      {
         return variable_text();
      }

      if (const SongCommand* one = command(code))
      {
         return (is_run ? kRun : message(one->name, " ")) + arguments_text(*one);
      }

      error_ = message("reserved command byte ", hex_text(static_cast<uint32_t>(code), kByteDigits));
      return message("BYTES ", code);
   }

   bool has_argument() const
   {
      return position_ < data_.size() && data_[position_] < kCommandFirst;
   }

   std::string note_text()
   {
      std::vector<std::string> parts;

      while (count_of(parts) < kNoteArguments && has_argument())
      {
         int value = data_[position_++];
         parts.push_back(parts.empty() ? key_name(value) : message(parts.size() == 1 ? "v" : "+", value));
      }

      return join(parts, " ");
   }

   std::string extended_text(bool is_run)
   {
      std::optional<int> code = position_ < data_.size() ? std::optional<int>(data_[position_]) : std::nullopt;
      const SongCommand* one = code ? extended(*code) : nullptr;
      position_++;

      if (one == nullptr)
      {
         std::string shown = code ? to_text(*code) : "None";
         error_ = "unknown EXT sub-command " + shown;
         return message("BYTES ", kExtended, " ", shown);
      }

      uint32_t value = number(bytes_of(one->arguments.front()));

      if (is_run)
      {
         error_ = "EXT by running status is not written by the assembler";
      }

      return message(one->name, " ", int64_t{value});
   }

   std::string variable_text()
   {
      int operation = static_cast<int>(number(1));
      int address = static_cast<int>(number(1));
      int value = static_cast<int>(number(1));

      if (operation >= kVariableOperations)
      {
         error_ = message("VAR operation ", operation, " (0-", kVariableOperations - 1, ")");
      }
      else if (address >= kVariables)
      {
         error_ = message("VAR address ", address, " (0-", kVariables - 1, ")");
      }
      else if (operation >= kVariableFirstJump)
      {
         target_ = static_cast<int>(number(kTargetBytes));
      }

      return message("VAR ", operation, " ", address, " ", value);
   }

   std::string arguments_text(const SongCommand& one)
   {
      std::vector<std::string> values;
      int64_t first = 0;

      for (SongArgument argument : one.arguments)
      {
         uint32_t value = number(bytes_of(argument));

         if (argument == SongArgument::Target)
         {
            target_ = static_cast<int>(value);
            continue;
         }

         int64_t shown = argument == SongArgument::SignedByte ? int64_t{static_cast<int8_t>(value)} : int64_t{value};
         first = values.empty() ? shown : first;
         values.push_back(to_text(shown));
      }

      if (one.code == kProgram && first > kArgumentMax)
      {
         error_ = message("PROGRAM ", first, " (0-", kArgumentMax, ")");
      }

      return join(values, " ");
   }

   /// Bytes past the end count as 0; the caller sees that the position went too far.
   uint32_t number(int size)
   {
      uint32_t value = 0;

      for (int i = 0; i < size; i++, position_++)
      {
         value |= position_ < data_.size() ? uint32_t{data_[position_]} << (i * bytes::kBitsPerByte) : 0;
      }

      return value;
   }

   const Bytes& data_;
   std::vector<DecodedCommand> commands_;
   size_t position_ = 0;
   std::optional<int> running_;
   std::optional<int> target_;
   std::optional<std::string> error_;
};

} // namespace

std::vector<DecodedCommand> decode(const Bytes& data)
{
   return Decoder(data).decode();
}

std::string disassemble(const Bytes& data, const std::vector<int>& tracks)
{
   std::vector<DecodedCommand> commands = decode(data);
   std::set<int> starts(tracks.begin(), tracks.end());
   std::set<int> labels;
   std::vector<std::string> lines;

   for (const DecodedCommand& one : commands)
   {
      if (one.target)
      {
         labels.insert(*one.target);
      }
   }

   for (const DecodedCommand& one : commands)
   {
      if (starts.contains(one.at))
      {
         lines.emplace_back("TRACK");
      }

      if (labels.contains(one.at))
      {
         lines.push_back(message("@l", one.at, ":"));
      }

      lines.push_back(one.target ? replaced(message(one.text, " @l", *one.target), "  ", " ") : one.text);
   }

   return join(lines, "\n") + "\n";
}

std::vector<std::string> check_song(const AssembledSong& song, const std::string& where)
{
   std::vector<std::string> problems;
   int size = count_of(song.data);

   if (count_of(song.tracks) > kMaxTracks)
   {
      problems.push_back(message(where, ": ", song.tracks.size(), " tracks (0-", kMaxTracks, ")"));
   }

   for (int track : song.tracks)
   {
      if (track < 0 || track >= size)
      {
         problems.push_back(message(where, ": track offset ", track, " outside the ", size, " bytes"));
      }
      else if (song.data[static_cast<size_t>(track)] < kCommandFirst)
      {
         problems.push_back(message(where, ": track at ", track, " starts with an argument byte"));
      }
   }

   for (const DecodedCommand& one : decode(song.data))
   {
      if (one.error)
      {
         problems.push_back(message(where, ": at ", one.at, ": ", *one.error));
      }

      if (one.target && *one.target >= size)
      {
         problems.push_back(message(where, ": at ", one.at, ": target ", *one.target, " outside the data"));
      }
   }

   return problems;
}

} // namespace jasper::audio
