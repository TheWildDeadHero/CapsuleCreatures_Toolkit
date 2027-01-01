/// @file
/// Runs an animation script frame by frame, as the engine's player does.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <vector>

#include "assets/animation/anim_scripts.h"
#include "compilers/animation/anim_bank.h"

namespace jasper
{

/// Something a script made.
struct AnimVisual
{
   std::string lane;
   std::string name;              ///< Its symbol.
   int made;                      ///< The frame it was made on.
   std::optional<int> finished;   ///< The frame it is gone on; nothing when the run ended before.
   int address;                   ///< The command that made it.
};

/// A command that ran.
struct AnimEvent
{
   int frame;
   std::string lane;
   int address;
   std::string name;
   std::string text;   ///< Its operands.
   std::string note;   ///< What it did.
};

/// The player at the end of a frame.
struct AnimState
{
   int frame;
   int64_t pc;             ///< The next command's address.
   bool is_waiting;        ///< Whether a delay is running.
   int frames_to_wait;     ///< Frames of it left (-1: as if one).
   bool is_active;         ///< Whether the script runs.
   std::vector<int> args;
   std::vector<int64_t> stack;   ///< The addresses calls return to.
   int visuals;            ///< Visuals alive.
   int sounds;             ///< Sound tasks alive.
   std::vector<int> ran;   ///< The commands that ran on this frame.
   std::string error;      ///< Why it stopped, or empty.
};

/// What a run needs to know about the game.
struct AnimRunOptions
{
   /// Frames run when nothing is said.
   static constexpr int kDefaultFrames = 600;

   AnimLifetimes lifetimes = {};
   AnimLifetime default_lifetime = {};   ///< Of the symbols without one.
   int sound_frames = 0;                 ///< Frames a sound plays.
   int most_frames = kDefaultFrames;
};

class AnimRun
{
public:
   /// Runs a script to its end or the frame limit.
   /// @param bank    only used here
   /// @param script  its place in the bank
   AnimRun(const AnimBank& bank, int script, AnimRunOptions options = {});

   /// The player at each frame; the first is before the script starts.
   const std::vector<AnimState>& states() const;

   /// Every command that ran.
   const std::vector<AnimEvent>& events() const;

   /// Everything the script made.
   const std::vector<AnimVisual>& visuals() const;

   /// What is alive at the end of a frame.
   std::vector<const AnimVisual*> alive_at(int frame) const;

private:
   friend class AnimPlayer;

   std::vector<AnimState> states_;
   std::vector<AnimEvent> events_;
   std::vector<AnimVisual> visuals_;
};

} // namespace jasper
