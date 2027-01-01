/// @file
/// See route_compiler.h.
#include "compilers/route_compiler.h"

#include <algorithm>
#include <climits>
#include <optional>
#include <set>

#include "json/json_text.h"
#include "text.h"
#include "unicode.h"
#include "worlds/direction.h"

namespace jasper::route_compiler
{

namespace
{

/// The step codes, in the engine's order.
enum class Operation : uint8_t
{
   End, Move, Random, Toward, Away, Forward, Backward, Jump, Wait, Face, TurnRight, TurnLeft, TurnAround, TurnRandom,
   FaceToward, FaceAway, Flag, Speed, Frequency, Option, Sprite, Visible, InPlace, FaceOriginal, Game,
};

/// Steps that take time: a repeating route needs one, or it would spin inside a frame.
const std::set<Operation> kLasting = {Operation::Move, Operation::Random, Operation::Toward, Operation::Away,
                                      Operation::Forward, Operation::Backward, Operation::Jump, Operation::Wait,
                                      Operation::InPlace};

using Choice = std::pair<std::string_view, Operation>;

constexpr Choice kSimple[] = {{"random", Operation::Random}, {"toward", Operation::Toward}, {"away", Operation::Away},
                              {"forward", Operation::Forward}, {"backward", Operation::Backward}};
const std::vector<Choice> kTurns = {{"right", Operation::TurnRight}, {"left", Operation::TurnLeft},
                                    {"around", Operation::TurnAround}, {"random", Operation::TurnRandom}};
const std::vector<Choice> kFaces = {{"toward", Operation::FaceToward}, {"away", Operation::FaceAway},
                                    {"original", Operation::FaceOriginal}};

constexpr int kRepeat = 1;
constexpr int kSkip = 2;
constexpr int kMaxBytes = 4096;
constexpr int kMaxMoveCount = 255;
constexpr int kMaxJumpDistance = 8;
constexpr int kMaxWaitFrames = 65535;
constexpr int kDefaultSpeed = 2;
constexpr int kMaxStepArgument = 255;
constexpr std::string_view kSpritePrefix = "sprite:";

/// How many words a step may have after its first.
constexpr size_t kPair = 2;

using Bytes = std::vector<uint8_t>;
using Words = std::vector<std::string>;

int read_number(const std::string& word, int lowest, int highest, const std::string& what)
{
   std::optional<int64_t> value = written_number(word);

   if (!value)
   {
      throw RouteError(message(what, " must be a number, got ", json::repr(word)));
   }

   if (*value < lowest || *value > highest)
   {
      throw RouteError(message(what, " must be ", lowest, "-", highest, ", got ", *value));
   }

   return static_cast<int>(*value);
}

/// The step a word after "turn" or "face" stands for.
Operation choice(const std::vector<Choice>& choices, const Words& arguments, const std::string& problem)
{
   auto found = std::find_if(choices.begin(), choices.end(), [&](const Choice& entry)
   {
      return arguments.size() == 1 && entry.first == arguments[0];
   });

   if (found == choices.end())
   {
      throw RouteError(problem);
   }

   return found->second;
}

std::string listed(const std::vector<Choice>& choices)
{
   Words words;

   for (const auto& [word, operation] : choices)
   {
      words.emplace_back(word);
   }

   return join(words, ", ");
}

/// A step's bytes: its code, then its arguments.
class Step
{
public:
   Step(const Words& words, const Lookup& lookup)
      : word_(words.front()), arguments_(words.begin() + 1, words.end()), lookup_(lookup)
   {
      first_ = arguments_.empty() ? "" : arguments_[0];
   }

   Bytes bytes()
   {
      if (std::optional<int> way = direction::number(word_))
      {
         require(0, 1, word_ + " takes at most a count");
         int count = arguments_.empty() ? 1 : read_number(first_, 1, kMaxMoveCount, word_ + " count");
         return made(Operation::Move, {*way, count});
      }

      for (const auto& [word, operation] : kSimple)
      {
         if (word_ == word)
         {
            require(0, 0, word_ + " takes nothing");
            return made(operation);
         }
      }

      for (const auto& [word, bit] : kOptions)
      {
         if (word_ == word)
         {
            if (arguments_.size() != 1 || (first_ != "on" && first_ != "off"))
            {
               throw RouteError(word_ + " takes on or off");
            }

            return made(Operation::Option, {bit, first_ == "on"});
         }
      }

      return named();
   }

private:
   static Bytes made(Operation operation, const std::vector<int>& arguments = {})
   {
      Bytes bytes = {static_cast<uint8_t>(operation)};
      std::transform(arguments.begin(), arguments.end(), std::back_inserter(bytes),
                     [](int value) { return static_cast<uint8_t>(value); });
      return bytes;
   }

   void require(size_t fewest, size_t most, const std::string& problem) const
   {
      if (arguments_.size() < fewest || arguments_.size() > most)
      {
         throw RouteError(problem);
      }
   }

   Bytes named()
   {
      if (word_ == "show" || word_ == "hide")
      {
         require(0, 0, word_ + " takes nothing");
         return made(Operation::Visible, {word_ == "show"});
      }

      if (word_ == "jump")
      {
         require(kPair, kPair, "jump takes dx and dy");
         int dx = read_number(first_, -kMaxJumpDistance, kMaxJumpDistance, "jump dx");
         int dy = read_number(arguments_[1], -kMaxJumpDistance, kMaxJumpDistance, "jump dy");
         return made(Operation::Jump, {dx, dy});
      }

      if (word_ == "wait")
      {
         require(1, 1, "wait takes frames");
         int frames = read_number(first_, 1, kMaxWaitFrames, "wait frames");
         return made(Operation::Wait, {frames, frames >> CHAR_BIT});
      }

      if (word_ == "face")
      {
         if (std::optional<int> way = direction::number(first_); way && arguments_.size() == 1)
         {
            return made(Operation::Face, {*way});
         }

         return made(choice(kFaces, arguments_, message("face takes one of ", direction::kListed, ", ",
                                                        listed(kFaces))));
      }

      if (word_ == "turn")
      {
         return made(choice(kTurns, arguments_, message("turn takes one of ", listed(kTurns))));
      }

      if (word_ == "set" || word_ == "clear")
      {
         require(1, 1, word_ + " takes a flag name");
         int flag = lookup_.flag(first_);
         return made(Operation::Flag, {flag, flag >> CHAR_BIT, word_ == "set"});
      }

      if (word_ == "speed")
      {
         require(1, 1, "speed takes 1-4");
         return made(Operation::Speed, {read_number(first_, 1, kMaxSpeed, "speed")});
      }

      if (word_ == "frequency")
      {
         require(1, 1, "frequency takes 1-5");
         return made(Operation::Frequency, {read_number(first_, 1, kMaxFrequency, "frequency")});
      }

      return word_ == "sprite" ? sprite() : word_ == "in_place" ? in_place() : game_step();
   }

   Bytes sprite() const
   {
      if (arguments_.size() != 1 || !first_.starts_with(kSpritePrefix))
      {
         throw RouteError("sprite takes sprite:NAME");
      }

      uint32_t key = lookup_.sprite(first_);
      Bytes bytes = made(Operation::Sprite);

      for (size_t i = 0; i < sizeof key; i++)
      {
         bytes.push_back(static_cast<uint8_t>(key >> (i * CHAR_BIT)));
      }

      return bytes;
   }

   Bytes in_place() const
   {
      std::optional<int> way = direction::number(first_);

      if (arguments_.empty() || arguments_.size() > kPair || !way)
      {
         throw RouteError("in_place takes a direction and a speed (1-4)");
      }

      int speed = arguments_.size() > 1 ? read_number(arguments_[1], 1, kMaxSpeed, "in_place speed") : kDefaultSpeed;
      return made(Operation::InPlace, {*way, speed});
   }

   Bytes game_step() const
   {
      if (word_ != "step")
      {
         throw RouteError("unknown step " + json::repr(word_));
      }

      require(1, kPair, "step takes a game route step's name and an optional argument");

      if (!lookup_.step)
      {
         throw RouteError("game route steps need the scripts' step declarations");
      }

      int argument = arguments_.size() > 1 ? read_number(arguments_[1], 0, kMaxStepArgument, "step argument") : 0;
      return made(Operation::Game, {lookup_.step(first_), argument});
   }

   std::string word_;
   Words arguments_;
   std::string first_;   ///< The first word after the step's own, or empty.
   const Lookup& lookup_;
};

} // namespace

std::vector<std::string> words(const json::Value& step)
{
   if (step.text() == nullptr)
   {
      throw ManifestError("a step is a string, got " + json::repr(step));
   }

   std::string spaced = single_spaced(*step.text());
   return spaced.empty() ? Words() : split(spaced, ' ');
}

std::vector<uint8_t> compile(const std::vector<std::vector<std::string>>& steps, bool repeats, bool skips,
                             const Lookup& lookup)
{
   Bytes code = {static_cast<uint8_t>((repeats ? kRepeat : 0) | (skips ? kSkip : 0))};
   bool takes_time = false;

   for (size_t i = 0; i < steps.size(); i++)
   {
      try
      {
         if (steps[i].empty())
         {
            throw RouteError("empty step");
         }

         Bytes bytes = Step(steps[i], lookup).bytes();
         takes_time = takes_time || kLasting.contains(static_cast<Operation>(bytes.front()));
         code.insert(code.end(), bytes.begin(), bytes.end());
      }
      catch (const RouteError& error)
      {
         throw ManifestError(message("step ", i + 1, " (", join(steps[i], " "), "): ", error.what()));
      }
   }

   if (repeats && !takes_time)
   {
      throw ManifestError("a repeating route needs a step that takes time (a move, jump or wait)");
   }

   code.push_back(static_cast<uint8_t>(Operation::End));

   if (code.size() > static_cast<size_t>(kMaxBytes))
   {
      throw ManifestError(message("route is ", code.size(), " bytes; at most ", kMaxBytes));
   }

   return code;
}

} // namespace jasper::route_compiler
