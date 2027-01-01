/// @file
/// See anim_scripts.h.
#include "assets/animation/anim_scripts.h"

#include <algorithm>

#include "compilers/animation/anim_assembler.h"
#include "errors.h"
#include "files.h"
#include "text.h"

namespace jasper
{

int AnimLifetime::frames_for(const std::vector<int>& args) const
{
   bool is_given = from_arg && *from_arg >= 0 && static_cast<size_t>(*from_arg) < args.size();
   return std::max(1, is_given ? args[static_cast<size_t>(*from_arg)] + offset : frames);
}

namespace anim_scripts
{

const std::vector<std::string>& lanes()
{
   static const std::vector<std::string> kLanes = {kSprites, kTasks, kSound, kLayers, kControl, kGame};
   return kLanes;
}

const AnimLifetimes& sample_lifetimes()
{
   constexpr int kFramesArgument = 2;
   constexpr int kFlashFrames = 66;
   static const AnimLifetime kFromArgument = {AnimLifetime::kDefault, kFramesArgument, -1};
   static const AnimLifetimes kLifetimes = {
      {"ball", kFromArgument}, {"ghost", kFromArgument}, {"orbit", kFromArgument}, {"flash", {kFlashFrames}}};
   return kLifetimes;
}

std::filesystem::path sample(const std::filesystem::path& engine)
{
   return engine / "apps/sandbox_anim/data/shapes.canim";
}

std::string lane_of(const AnimCommand& command)
{
   static const std::map<std::string, const char*> kCommandLanes = {
      {"create_sprite", kSprites}, {"create_task", kTasks},    {"create_sound_task", kSound}, {"play_se", kSound},
      {"wait_sound", kSound},      {"load_gfx", kLayers},      {"unload_gfx", kLayers},       {"set_blend", kLayers},
      {"blend_off", kLayers},      {"bg_show", kLayers},       {"bg_scroll", kLayers},
   };
   auto found = kCommandLanes.find(command.signature.name);
   return found != kCommandLanes.end() ? found->second : command.op >= AnimBank::kFirstGameOpcode ? kGame : kControl;
}

AnimBank load(const std::filesystem::path& path)
{
   constexpr const char* kTextEnding = ".canim";

   try
   {
      bool is_text = lowered(path.extension().string()) == kTextEnding;
      return AnimBank::read(is_text ? anim_assembler::assemble(read_text_file(path)) : read_file(path));
   }
   catch (const StudioError& e)
   {
      throw ManifestError(message(path.filename().string(), ": ", e.what()));
   }
}

std::string text_of(const AnimBank& bank, const AnimCommand& command)
{
   std::vector<std::string> texts;

   for (size_t i = 0; i < command.operands.size(); i++)
   {
      char letter = command.signature.letters[i];
      const AnimOperand& operand = command.operands[i];
      texts.push_back(letter == AnimBank::kAddress ? message("@", address_text(operand.value))
                                                   : anim_assembler::operand_text(bank, letter, operand));
   }

   return join(texts, " ");
}

std::string address_text(int64_t address)
{
   return "0x" + anim_assembler::address_digits(address);
}

} // namespace anim_scripts

} // namespace jasper
