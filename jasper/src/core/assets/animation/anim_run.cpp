/// @file
/// See anim_run.h.
#include "assets/animation/anim_run.h"

#include <algorithm>

#include "errors.h"
#include "text.h"

namespace jasper
{

namespace
{

using namespace anim_scripts;

constexpr size_t kCallDepth = 4;
constexpr int kCommandsPerFrame = 1024;
constexpr int kWaitAsOne = -1;
constexpr int kLayerCount = 4;
constexpr int kBlendModes = 4;
constexpr int kDelayExtraFrames = 2;
constexpr const char* kBadOperand = "bad operand";
constexpr const char* kTooDeep = "call depth";

} // namespace

/// The engine's script player.
class AnimPlayer
{
public:
   AnimPlayer(const AnimBank& bank, int script, const AnimRunOptions& options, AnimRun& run)
      : bank_(bank), options_(options), run_(run), args_(AnimBank::kMaxArguments)
   {
      if (script >= 0 && static_cast<size_t>(script) < bank.scripts.size())
      {
         pc_ = bank.scripts[static_cast<size_t>(script)].address;
         is_active_ = true;
      }
      else
      {
         error_ = "bad script";
      }

      add_state();
   }

   void play()
   {
      while (is_active_ && frame_ < options_.most_frames)
      {
         step();
      }

      if (is_active_)
      {
         run_.states_.back().error = "still running at the frame limit";
      }

      for (AnimVisual& visual : run_.visuals_)
      {
         if (visual.finished > frame_)
         {
            visual.finished.reset();
         }
      }
   }

private:
   void step()
   {
      frame_++;
      ran_.clear();

      if (is_waiting_)
      {
         // The frame the count is used up only leaves the wait; commands run again the next frame.
         is_waiting_ = frames_to_wait_ > 0;
         frames_to_wait_ = is_waiting_ ? frames_to_wait_ - 1 : 0;
      }
      else
      {
         run_commands();
      }

      for (const AnimVisual& visual : run_.visuals_)
      {
         if (visual.finished == frame_)
         {
            int& count = visual.lane == kSound ? sound_count_ : visual_count_;
            count = std::max(0, count - 1);
         }
      }

      add_state();
   }

   void run_commands()
   {
      int count = 0;

      do
      {
         if (++count > kCommandsPerFrame)
         {
            fail("runaway", pc_);
            return;
         }

         if (const AnimCommand* command = decode(pc_))
         {
            ran_.push_back(command->address);
            run(*command);
         }
      }
      while (frames_to_wait_ == 0 && is_active_);
   }

   const AnimCommand* decode(int64_t address)
   {
      if (auto known = decoded_.find(address); known != decoded_.end())
      {
         return &known->second;
      }

      bool is_inside = address >= 0 && address < static_cast<int64_t>(bank_.code.size());

      if (is_inside && bank_.command_of(bank_.code[static_cast<size_t>(address)]) == nullptr)
      {
         fail("bad opcode", address);
         return nullptr;
      }

      try
      {
         return &decoded_.emplace(address, bank_.decode(address)).first->second;
      }
      catch (const ManifestError&)
      {
         fail(kBadOperand, address);
         return nullptr;
      }
   }

   void run(const AnimCommand& command)
   {
      const std::string& name = command.signature.name;
      int64_t next = command.address + command.size;

      if (command.op >= AnimBank::kFirstGameOpcode)
      {
         pc_ = next;
         note(command, kGame, "the game's command: its behaviour is the game's");
      }
      else if (name == "end")
      {
         end(command);
      }
      else if (name == "wait_visual")
      {
         wait(command, kControl, visual_count_ > 0, message("waits (", visual_count_, " visual)"));
      }
      else if (name == "wait_sound")
      {
         wait(command, kSound, sound_count_ > 0 || frame_ < busy_until_, "waits for the sound");
      }
      else if (name == "return")
      {
         go_back(command);
      }
      else
      {
         pc_ = next;
         run_next(command, name);
      }
   }

   /// Runs a command that goes on with the next one first.
   void run_next(const AnimCommand& command, const std::string& name)
   {
      int64_t first = command.operands.empty() ? 0 : command.operands.front().value;

      if (name == "delay")
      {
         is_waiting_ = true;
         frames_to_wait_ = first != 0 ? static_cast<int>(first) : kWaitAsOne;
         note(command, kControl, message("the next command runs ", first + kDelayExtraFrames, " frames later"));
      }
      else if (name == "load_gfx")
      {
         is_waiting_ = true;
         frames_to_wait_ = 1;
         note(command, kLayers, "the next command runs 3 frames later");
      }
      else if (name == "jump")
      {
         go_to(command, first, "jumps");
      }
      else if (name == "call")
      {
         call(command, first);
      }
      else if (first >= most_of(name))
      {
         refuse(command, lane_of(command), kBadOperand);
      }
      else if (name == "set_arg")
      {
         args_[static_cast<size_t>(first)] = static_cast<int>(command.operands[1].value);
         note(command, kControl);
      }
      else if (name == "jump_if_arg_eq")
      {
         jump_if(command, args_[static_cast<size_t>(first)] == command.operands[1].value);
      }
      else if (name == "create_sprite" || name == "create_task" || name == "create_sound_task")
      {
         make(command);
      }
      else if (name == "play_se")
      {
         busy_until_ = options_.sound_frames != 0 ? frame_ + options_.sound_frames : busy_until_;
         note(command, kSound);
      }
      else
      {
         note(command, lane_of(command));
      }
   }

   /// The first operand a command refuses.
   static int64_t most_of(const std::string& name)
   {
      static const std::map<std::string, int> kLimits = {{"set_arg", AnimBank::kMaxArguments},
                                                         {"jump_if_arg_eq", AnimBank::kMaxArguments},
                                                         {"set_blend", kBlendModes},
                                                         {"bg_show", kLayerCount},
                                                         {"bg_scroll", kLayerCount}};
      auto found = kLimits.find(name);
      return found != kLimits.end() ? found->second : INT64_MAX;
   }

   void end(const AnimCommand& command)
   {
      if (visual_count_ > 0 || sound_count_ > 0)
      {
         frames_to_wait_ = 1;
         note(command, kControl, "waits for the visuals and sound tasks");
         return;
      }

      pc_ = command.address + command.size;
      is_active_ = false;
      note(command, kControl, "the script ends");
   }

   void wait(const AnimCommand& command, const std::string& lane, bool goes_on, const std::string& text)
   {
      frames_to_wait_ = goes_on ? 1 : 0;
      pc_ = goes_on ? pc_ : command.address + command.size;
      note(command, lane, goes_on ? text : "");
   }

   void jump_if(const AnimCommand& command, bool is_equal)
   {
      if (is_equal)
      {
         go_to(command, command.operands.back().value, "jumps");
      }
      else
      {
         note(command, kControl, "goes on");
      }
   }

   void call(const AnimCommand& command, int64_t address)
   {
      if (stack_.size() >= kCallDepth)
      {
         refuse(command, kControl, kTooDeep);
         return;
      }

      stack_.push_back(pc_);
      go_to(command, address, "calls");
   }

   void go_back(const AnimCommand& command)
   {
      if (stack_.empty())
      {
         fail(kTooDeep, command.address);
         note(command, kControl, "return without a call");
         return;
      }

      pc_ = stack_.back();
      stack_.pop_back();
      note(command, kControl, "returns");
   }

   void go_to(const AnimCommand& command, int64_t address, const std::string& verb)
   {
      if (address >= static_cast<int64_t>(bank_.code.size()))
      {
         refuse(command, kControl, kBadOperand);
         return;
      }

      pc_ = address;
      note(command, kControl, message(verb, " to ", address_text(address)));
   }

   void make(const AnimCommand& command)
   {
      std::string lane = lane_of(command);
      int kind = AnimBank::kind_of(command.signature.letters.front());
      auto place = static_cast<size_t>(command.operands.front().value);

      if (place >= bank_.symbols.size() || bank_.symbols[place].kind != kind)
      {
         refuse(command, lane, kBadOperand);
         return;
      }

      // Arguments past the list's end keep their values.
      std::ranges::copy(*command.operands.back().list, args_.begin());
      const std::string& name = bank_.symbols[place].name;
      auto lifetime = options_.lifetimes.find(name);
      int life = (lifetime != options_.lifetimes.end() ? lifetime->second : options_.default_lifetime)
                    .frames_for(args_);
      run_.visuals_.push_back({lane, name, frame_, frame_ + life, command.address});
      (lane == kSound ? sound_count_ : visual_count_)++;
      note(command, lane, message("lives ", life, " frames"));
   }

   void refuse(const AnimCommand& command, const std::string& lane, const char* why)
   {
      fail(why, command.address);
      note(command, lane, why);
   }

   void fail(const char* why, int64_t address)
   {
      error_ = why;
      is_active_ = false;
      pc_ = address;
   }

   void note(const AnimCommand& command, const std::string& lane, const std::string& text = "")
   {
      run_.events_.push_back({frame_, lane, command.address, command.signature.name, text_of(bank_, command), text});
   }

   void add_state()
   {
      run_.states_.push_back({frame_, pc_, is_waiting_, frames_to_wait_, is_active_, args_, stack_, visual_count_,
                              sound_count_, ran_, error_});
   }

   const AnimBank& bank_;
   const AnimRunOptions& options_;
   AnimRun& run_;
   std::map<int64_t, AnimCommand> decoded_;
   std::vector<int> args_;
   std::vector<int64_t> stack_;
   std::vector<int> ran_;
   int frame_ = 0;
   int64_t pc_ = 0;
   bool is_waiting_ = false;
   int frames_to_wait_ = 0;
   bool is_active_ = false;
   std::string error_;
   int visual_count_ = 0;
   int sound_count_ = 0;
   int busy_until_ = 0;
};

AnimRun::AnimRun(const AnimBank& bank, int script, AnimRunOptions options)
{
   AnimPlayer(bank, script, options, *this).play();
}

const std::vector<AnimState>& AnimRun::states() const
{
   return states_;
}

const std::vector<AnimEvent>& AnimRun::events() const
{
   return events_;
}

const std::vector<AnimVisual>& AnimRun::visuals() const
{
   return visuals_;
}

std::vector<const AnimVisual*> AnimRun::alive_at(int frame) const
{
   std::vector<const AnimVisual*> alive;

   for (const AnimVisual& visual : visuals_)
   {
      if (visual.made <= frame && (!visual.finished || *visual.finished > frame))
      {
         alive.push_back(&visual);
      }
   }

   return alive;
}

} // namespace jasper
