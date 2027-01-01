/// @file
/// See song_assembler.h.
#include "compilers/audio/song_assembler.h"

#include <algorithm>
#include <array>
#include <cctype>
#include <limits>
#include <map>
#include <optional>

#include "collections.h"
#include "compilers/audio/song_format.h"
#include "compilers/manifests.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::audio
{

namespace
{

using namespace song_format;

constexpr size_t kLabelMarks = 2;
constexpr size_t kVariableArguments = 3;
constexpr int kByteMax = std::numeric_limits<uint8_t>::max();

using Words = std::vector<std::string>;

/// The lines of a listing; the numbers in messages count them as the engine's tools do.
Words listing_lines(const std::string& text)
{
   /// What ends a line, besides the usual ends.
   static constexpr std::array<std::string_view, 8> kEnds = {"\v", "\f", "\x1C", "\x1D", "\x1E", "\xC2\x85",
                                                             "\xE2\x80\xA8", "\xE2\x80\xA9"};
   std::string plain = text;

   for (std::string_view end : kEnds)
   {
      plain = plain.find(end) != std::string::npos ? replaced(plain, end, "\n") : plain;
   }

   return lines_of(plain);
}

std::string upper(std::string text)
{
   std::ranges::transform(text, text.begin(), [](unsigned char c) { return static_cast<char>(std::toupper(c)); });
   return text;
}

class Assembler
{
public:
   AssembledSong assemble(const std::string& text, const std::string& name)
   {
      Words lines = listing_lines(text);

      for (size_t i = 0; i < lines.size(); i++)
      {
         where_ = message(name, ":", i + 1);
         add_line(trimmed(lines[i].substr(0, lines[i].find_first_of("#;"))));
      }

      return finish(name);
   }

private:
   struct Use
   {
      size_t at;
      std::string label;
      std::string where;
   };

   AssembledSong finish(const std::string& name)
   {
      for (const Use& use : targets_)
      {
         auto label = labels_.find(use.label);

         if (label == labels_.end())
         {
            manifests::refuse(use.where, ": unknown label @", use.label);
         }

         // A song that is too long is refused below.
         bytes::put(std::span(made_).subspan(use.at, kTargetBytes), label->second);
      }

      if (tracks_.empty() && !made_.empty())
      {
         tracks_.push_back(0);
      }

      if (count_of(tracks_) > kMaxTracks)
      {
         manifests::refuse(name, ": ", tracks_.size(), " tracks (at most ", kMaxTracks, ")");
      }

      if (made_.size() > std::numeric_limits<uint16_t>::max())
      {
         manifests::refuse(name, ": ", made_.size(), " bytes (targets are u16)");
      }

      return {std::move(made_), std::move(tracks_)};
   }

   void add_line(const std::string& line)
   {
      if (line.empty())
      {
         return;
      }

      if (line.starts_with('@') && line.ends_with(':'))
      {
         std::string name = line.size() < kLabelMarks ? "" : line.substr(1, line.size() - kLabelMarks);

         if (!labels_.try_emplace(name, made_.size()).second)
         {
            fail("label @", name, " defined twice");
         }

         return;
      }

      Words words = words_in(line);
      add_command(words.front(), Words(words.begin() + 1, words.end()));
   }

   void add_command(const std::string& word, const Words& given)
   {
      std::string name = upper(word);

      if (name == "TRACK")
      {
         tracks_.push_back(count_of(made_));
         running_.reset();
      }
      else if (name == "NOTE")
      {
         add_note(given);
      }
      else if (name == "WAIT")
      {
         require(given.size() == 1, "WAIT <ticks>");
         add(kWaitFirst + index_of_length(given[0]));
      }
      else if (name == "RUN")
      {
         add_running(given);
      }
      else if (name == "BYTES")
      {
         for (const std::string& one : given)
         {
            add(number(one, 0, kByteMax));
         }
      }
      else if (name == "NOTE_OFF")
      {
         add(kNoteOff);

         if (!given.empty())
         {
            add(parse_key(given[0], where_));
         }

         running_ = kNoteOff;
      }
      else if (name == "VAR")
      {
         add_variable(given);
      }
      else
      {
         add_named(name, word, given);
      }
   }

   void add_note(const Words& given)
   {
      require(!given.empty(), "NOTE <ticks> [key [vVEL [+EXTRA]]]");
      int code = kNoteFirst + index_of_length(given[0]);
      add(code);
      add_note_arguments(Words(given.begin() + 1, given.end()));
      running_ = code;
   }

   void add_running(const Words& given)
   {
      require(running_.has_value(), "RUN with no running command before it");
      require(!given.empty(), "RUN needs arguments");

      if (is_note(*running_))
      {
         add_note_arguments(given);
      }
      else if (running_ == kNoteOff)
      {
         add(parse_key(given[0], where_));
      }
      else
      {
         for (const std::string& one : given)
         {
            add(number(one, 0, kArgumentMax));
         }
      }
   }

   void add_note_arguments(const Words& given)
   {
      for (int i = 0; i < count_of(given); i++)
      {
         require(i < kNoteArguments, "at most key, velocity and gate extra");
         const std::string& text = at(given, i);

         if (i == 0)
         {
            add(parse_key(text, where_));
            continue;
         }

         char mark = i == 1 ? 'v' : '+';
         add(number(text.starts_with(mark) ? text.substr(1) : text, 0, kArgumentMax));
      }
   }

   void add_variable(const Words& given)
   {
      bool has_target = given.size() == kVariableArguments + 1;
      require(has_target || given.size() == kVariableArguments, "VAR op addr data [@target]");
      const std::string& data = given.at(kVariableArguments - 1);
      int64_t operation = number(given[0], 0, kVariableOperations - 1);
      int64_t address = number(given[1], 0, kVariables - 1);
      int64_t value = number(data, 0, kByteMax);

      for (int64_t one : {static_cast<int64_t>(kVariable), operation, address, value})
      {
         add(one);
      }

      require((operation >= kVariableFirstJump) == has_target,
              message("VAR ops ", kVariableFirstJump, "-", kVariableOperations - 1, " (and only they) take a target"));

      if (has_target)
      {
         add_target(given[kVariableArguments]);
      }
   }

   void add_named(const std::string& name, const std::string& word, const Words& given)
   {
      if (const SongCommand* one = extended(name))
      {
         require(given.size() == 1, name + " <value>");
         add(kExtended);
         add(one->code);
         add_wide(one->arguments.front(), parse_number(given[0], where_));
         running_ = kExtended;
         return;
      }

      const SongCommand* one = command(name);

      if (one == nullptr)
      {
         fail("unknown command ", json::repr(word));
      }

      require(given.size() == one->arguments.size(), message(name, " takes ", one->arguments.size(), " argument(s)"));
      add(one->code);

      for (size_t i = 0; i < given.size(); i++)
      {
         add_argument(*one, one->arguments[i], given[i]);
      }

      if (is_running(one->code))
      {
         running_ = one->code;
      }
   }

   void add_argument(const SongCommand& one, SongArgument kind, const std::string& text)
   {
      if (kind == SongArgument::Target)
      {
         add_target(text);
      }
      else if (kind == SongArgument::SignedByte)
      {
         add(number(text, std::numeric_limits<int8_t>::min(), std::numeric_limits<int8_t>::max()));
      }
      else
      {
         add(number(text, 0, one.code == kProgram ? kArgumentMax : kByteMax));
      }
   }

   void add_wide(SongArgument kind, int64_t value)
   {
      int size = bytes_of(kind);
      int64_t highest = (int64_t{1} << (size * bytes::kBitsPerByte)) - 1;
      size_t at = made_.size();
      made_.resize(at + static_cast<size_t>(size));
      bytes::put(std::span(made_).subspan(at), static_cast<uint64_t>(in_range(value, 0, highest)));
   }

   void add_target(const std::string& text)
   {
      require(text.starts_with('@'), message("a target is @label, got ", json::repr(text)));
      targets_.push_back({made_.size(), text.substr(1), where_});
      made_.resize(made_.size() + kTargetBytes);
   }

   void add(int64_t byte)
   {
      made_.push_back(static_cast<uint8_t>(byte));
   }

   int index_of_length(const std::string& text) const
   {
      int64_t ticks = parse_number(text, where_);
      int index = length_index(ticks);
      require(index >= 0, message(ticks, " ticks is not a length (",
                                  names_joined(lengths(), [](int n) { return to_text(n); }), ")"));
      return index;
   }

   int64_t number(const std::string& text, int64_t lowest, int64_t highest) const
   {
      return in_range(parse_number(text, where_), lowest, highest);
   }

   int64_t in_range(int64_t value, int64_t lowest, int64_t highest) const
   {
      require(value >= lowest && value <= highest, message(value, " out of ", lowest, "-", highest));
      return value;
   }

   void require(bool holds, const std::string& problem) const
   {
      if (!holds)
      {
         fail(problem);
      }
   }

   template <typename... Pieces>
   [[noreturn]] void fail(const Pieces&... pieces) const
   {
      manifests::refuse(where_, ": ", pieces...);
   }

   Bytes made_;
   std::vector<int> tracks_;
   std::map<std::string, size_t> labels_;
   std::vector<Use> targets_;
   std::optional<int> running_;
   std::string where_;
};

} // namespace

AssembledSong assemble(const std::string& text, const std::string& name)
{
   return Assembler().assemble(text, name);
}

std::vector<std::string> words_in(const std::string& line)
{
   static constexpr const char* kBlanks = " \t\n\r\v\f";
   Words words;
   size_t start = line.find_first_not_of(kBlanks);

   while (start != std::string::npos)
   {
      size_t end = line.find_first_of(kBlanks, start);
      words.push_back(line.substr(start, end == std::string::npos ? end : end - start));
      start = line.find_first_not_of(kBlanks, end);
   }

   return words;
}

} // namespace jasper::audio
