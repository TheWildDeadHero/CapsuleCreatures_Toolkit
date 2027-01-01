/// @file
/// See song_walk.h.
#include "compilers/audio/song_walk.h"

#include <algorithm>

#include "collections.h"
#include "compilers/manifests.h"

namespace jasper::audio
{

namespace
{

using namespace song_format;

constexpr size_t kCallDepth = 3;

/// @name Extended commands with more than one byte
///@{
constexpr int kExtendedHold = 3;
constexpr int kExtendedStart = 4;
///@}

/// @name The variable command's operations: three that set, each from a number or a variable, then six jumps
///@{
constexpr int kFirstFromVariable = 3;
constexpr int kJumpKinds = 6;
///@}

/// @name The tests of the jumps
///@{
constexpr int kIsSame = 0;
constexpr int kIsOther = 1;
constexpr int kIsMore = 2;
constexpr int kIsNotLess = 3;
constexpr int kIsNotMore = 4;
///@}

constexpr size_t kMostSteps = 1 << 22;
constexpr int64_t kTickThreshold = 150;
constexpr int64_t kStartTempo = 150;
constexpr int64_t kTempoFactor = 2;

/// @name Places of a command's arguments
///@{
constexpr size_t kAddress = 1;
constexpr size_t kValue = 2;
constexpr size_t kTarget = 3;
///@}

using Arguments = std::vector<int64_t>;

class Walker
{
public:
   Walker(const Bytes& data, int start) : data_(data), position_(start)
   {
   }

   SongWalk follow(int64_t limit)
   {
      int64_t tick = 0;

      while (tick <= limit && !walk_.end_tick && !walk_.loop_tick)
      {
         tick += step(tick);

         if (walk_.steps.size() > kMostSteps)
         {
            throw ManifestError("a track repeats without waiting");
         }
      }

      return std::move(walk_);
   }

private:
   int64_t step(int64_t tick)
   {
      int at = position_;
      int command = next();

      if (command < kCommandFirst)
      {
         if (running_ == 0)
         {
            manifests::refuse("offset ", at, ": an argument without a running command");
         }

         command = running_;
         position_ = at;
      }
      else if (is_running(command))
      {
         running_ = command;
      }

      if (is_wait(command))
      {
         walk_.steps.push_back({tick, at, command, {}});
         return jasper::at(lengths(), command - kWaitFirst);
      }

      Arguments arguments = read_arguments(command);
      walk_.steps.push_back({tick, at, command, arguments});
      play(command, arguments, at, tick);
      return 0;
   }

   void play(int command, const Arguments& arguments, int at, int64_t tick)
   {
      if (command >= kReservedFirst || command == kEnd || (command == kCall && calls_.size() >= kCallDepth))
      {
         walk_.end_tick = tick;
         return;
      }

      switch (command)
      {
      case kJump:
         if (arguments[0] <= at)
         {
            walk_.loop_tick = tick;
            walk_.loop_to = static_cast<int>(arguments[0]);
         }
         else
         {
            position_ = static_cast<int>(arguments[0]);
         }

         break;

      case kCall:
         calls_.push_back(position_);
         position_ = static_cast<int>(arguments[0]);
         break;

      case kReturn:
         if (!calls_.empty())
         {
            position_ = calls_.back();
            calls_.pop_back();
         }

         break;

      case kRepeat:
         repeats_++;

         if (arguments[0] == 0 || repeats_ < arguments[0])
         {
            position_ = static_cast<int>(arguments[1]);
         }
         else
         {
            repeats_ = 0;
         }

         break;

      case kVariable:
         play_variable(arguments);
         break;
      }
   }

   Arguments read_arguments(int code)
   {
      Arguments arguments;

      if (is_note(code) || code == kNoteOff)
      {
         int most = code == kNoteOff ? 1 : kNoteArguments;

         while (count_of(arguments) < most && position_ < count_of(data_) &&
                data_[static_cast<size_t>(position_)] < kCommandFirst)
         {
            arguments.push_back(next());
         }
      }
      else if (code == kVariable)
      {
         for (int i = 0; i < kVariableFields; i++)
         {
            arguments.push_back(next());
         }

         if (arguments[0] >= kVariableFirstJump)
         {
            arguments.push_back(number(kTargetBytes));
         }
      }
      else if (code == kExtended)
      {
         int kind = next();
         int size = kind == kExtendedHold ? sizeof(uint16_t) : kind == kExtendedStart ? sizeof(uint32_t) : 1;
         arguments = {kind, number(size)};
      }
      else if (const SongCommand* one = command(code))
      {
         for (SongArgument argument : one->arguments)
         {
            arguments.push_back(number(bytes_of(argument)));
         }
      }

      return arguments;
   }

   void play_variable(const Arguments& arguments)
   {
      int operation = static_cast<int>(arguments[0]);

      if (operation >= kVariableOperations)
      {
         return;
      }

      bool is_jump = operation >= kVariableFirstJump;
      bool from_variable = operation >= (is_jump ? kVariableFirstJump + kJumpKinds : kFirstFromVariable);
      int64_t right = from_variable ? variable(arguments[kValue]) : arguments[kValue];
      int64_t left = variable(arguments[kAddress]);

      if (is_jump)
      {
         bool is_taken = holds((operation - kVariableFirstJump) % kJumpKinds, left, right);
         position_ = is_taken ? static_cast<int>(arguments[kTarget]) : position_;
      }
      else if (arguments[kAddress] < kVariables)
      {
         int kind = operation % kFirstFromVariable;
         int64_t result = kind == 0 ? right : kind == 1 ? left + right : left - right;
         variables_[static_cast<size_t>(arguments[kAddress])] = static_cast<uint8_t>(result);
      }
   }

   static bool holds(int test, int64_t left, int64_t right)
   {
      switch (test)
      {
      case kIsSame:
         return left == right;

      case kIsOther:
         return left != right;

      case kIsMore:
         return left > right;

      case kIsNotLess:
         return left >= right;

      case kIsNotMore:
         return left <= right;

      default:
         return left < right;
      }
   }

   int64_t variable(int64_t index) const
   {
      return index < kVariables ? variables_[static_cast<size_t>(index)] : 0;
   }

   int next()
   {
      if (position_ >= count_of(data_))
      {
         throw ManifestError("a track runs past the song data");
      }

      return data_[static_cast<size_t>(position_++)];
   }

   int64_t number(int size)
   {
      int64_t value = 0;

      for (int i = 0; i < size; i++)
      {
         value |= int64_t{next()} << (i * bytes::kBitsPerByte);
      }

      return value;
   }

   static constexpr int kVariableFields = 3;

   const Bytes& data_;
   SongWalk walk_;
   std::vector<int> calls_;
   std::array<uint8_t, kVariables> variables_ = {};
   int position_;
   int running_ = 0;
   int repeats_ = 0;
};

} // namespace

SongWalk SongWalk::follow(const Bytes& data, int start, int64_t limit)
{
   return Walker(data, start).follow(limit);
}

std::optional<int> SongWalk::frames_to_end(const std::vector<SongWalk>& tracks)
{
   if (!std::ranges::all_of(tracks, [](const SongWalk& one) { return one.end_tick.has_value(); }))
   {
      return std::nullopt;
   }

   if (tracks.empty())
   {
      return 1;
   }

   int64_t end = 0;
   std::vector<std::pair<int64_t, int64_t>> changes;

   for (const SongWalk& track : tracks)
   {
      end = std::max(end, *track.end_tick);

      for (const SongStep& step : track.steps)
      {
         if (step.command == kTempo)
         {
            changes.emplace_back(step.tick, step.arguments[0]);
         }
      }
   }

   std::ranges::stable_sort(changes, {}, &std::pair<int64_t, int64_t>::first);
   int64_t rate = kStartTempo;
   int64_t counter = 0;
   int64_t tick = 0;
   size_t next = 0;

   for (int frame = 1;; frame++)
   {
      for (counter += rate; counter >= kTickThreshold; tick++)
      {
         counter -= kTickThreshold;

         for (; next < changes.size() && changes[next].first <= tick; next++)
         {
            rate = changes[next].second * kTempoFactor;
         }

         if (tick >= end)
         {
            return frame;
         }
      }

      if (rate == 0)
      {
         return std::nullopt;
      }
   }
}

} // namespace jasper::audio
