/// @file
/// See affine_run.h.
#include "assets/animation/affine_run.h"

#include <cstdint>

#include "errors.h"
#include "text.h"

namespace jasper::affine_run
{

namespace
{

constexpr int kMaxChain = 256;

/// A command the animation doesn't have, or a loop that never ends.
class Stuck : public StudioError
{
public:
   using StudioError::StudioError;
};

/// The engine's state of a sprite's affine animation. Its counters have the engine's sizes, so they wrap as there.
class Player
{
public:
   explicit Player(const std::vector<AffineCommand>& commands) : commands_(commands)
   {
   }

   AffineStep step(int number)
   {
      if (problem_.empty())
      {
         try
         {
            is_beginning_ ? begin() : go_on(1);
         }
         catch (const Stuck& e)
         {
            problem_ = e.what();
         }
      }

      AffineMatrix matrix = affine_math::matrix(affine_math::inverse(x_scale_), affine_math::inverse(y_scale_),
                                                rotation_);
      return {number, place_, delay_, loop_, x_scale_, y_scale_, rotation_, matrix, is_ended_, problem_};
   }

private:
   const AffineCommand& at(uint8_t place) const
   {
      if (place >= commands_.size())
      {
         throw Stuck(message("command ", int{place}, " is past the animation's ", commands_.size(), " commands"));
      }

      return commands_[place];
   }

   void begin()
   {
      if (at(0).a == AffineCommand::kEnd)
      {
         return;
      }

      is_beginning_ = false;
      delay_ = apply(at(0));
   }

   void go_on(int chain)
   {
      if (chain > kMaxChain)
      {
         throw Stuck("the loop never reaches a frame (the engine would not return from this step)");
      }

      if (delay_ != 0)
      {
         delay_--;
         change(at(place_));
         return;
      }

      place_++;
      const AffineCommand& command = at(place_);

      switch (command.a)
      {
      case AffineCommand::kLoop:
         loop_ = loop_ != 0 ? static_cast<uint8_t>(loop_ - 1) : static_cast<uint8_t>(command.b);
         walk_to_loop_top();
         go_on(chain + 1);
         break;

      case AffineCommand::kJump:
         place_ = static_cast<uint8_t>(command.b);
         delay_ = apply(at(place_));
         break;

      case AffineCommand::kEnd:
         is_ended_ = true;
         place_--;
         break;

      default:
         delay_ = apply(command);
         break;
      }
   }

   void walk_to_loop_top()
   {
      if (loop_ == 0)
      {
         return;
      }

      place_--;

      while (place_ != 0 && at(static_cast<uint8_t>(place_ - 1)).a != AffineCommand::kLoop)
      {
         place_--;
      }

      // One before: the next step lands on the command after the marker.
      place_--;
   }

   void change(const AffineCommand& command)
   {
      // A turn is a whole step of the angle's top byte.
      constexpr int kLowByte = 0xFF;
      x_scale_ = static_cast<int16_t>(x_scale_ + command.a);
      y_scale_ = static_cast<int16_t>(y_scale_ + command.b);
      rotation_ = static_cast<uint16_t>((rotation_ + (command.c << affine_math::kRotationShift)) & ~kLowByte);
   }

   int apply(const AffineCommand& command)
   {
      if (command.d != 0)
      {
         change(command);
         return command.d - 1;
      }

      x_scale_ = static_cast<int16_t>(command.a);
      y_scale_ = static_cast<int16_t>(command.b);
      rotation_ = static_cast<uint16_t>(command.c << affine_math::kRotationShift);
      return 0;
   }

   const std::vector<AffineCommand>& commands_;
   uint8_t place_ = 0;
   uint8_t loop_ = 0;
   int delay_ = 0;
   int16_t x_scale_ = affine_math::kScaleOne;
   int16_t y_scale_ = affine_math::kScaleOne;
   uint16_t rotation_ = 0;
   bool is_ended_ = false;
   bool is_beginning_ = true;
   std::string problem_;
};

} // namespace

std::vector<AffineStep> run(const std::vector<AffineCommand>& commands, int steps)
{
   if (commands.empty())
   {
      throw DocumentError("the animation has no commands");
   }

   Player player(commands);
   std::vector<AffineStep> made;

   for (int number = 1; number <= steps; number++)
   {
      made.push_back(player.step(number));
   }

   return made;
}

} // namespace jasper::affine_run
