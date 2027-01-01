/// @file
/// See box_settings.h.
#include "assets/boxes/box_settings.h"

#include <algorithm>
#include <array>

#include "compilers/assets/text_box_compiler.h"
#include "pages/engine_header.h"

namespace jasper::box_settings
{

namespace
{

/// The values of the window's settings when a style leaves them out, in the engine's order.
std::vector<std::pair<const char*, json::Value>> window_order()
{
   constexpr int kInk = 1;
   constexpr int kShadow = 2;
   return {
      {"bg", 0}, {"char_block", nullptr}, {"first_tile", 0}, {"palette_bank", 0}, {"x", 0}, {"y", 0}, {"width", 0},
      {"height", 0}, {"left", 0}, {"top", 0}, {"lines", 1}, {"ink", kInk}, {"shadow", kShadow}, {"background", 0},
      {"frames_per_char", 1}, {"scroll_speed", 1}, {"arrow", nullptr}, {"typing", text_boxes::kTyping.front()},
      {"char_delay", 0}, {"speedup", text_boxes::kSpeedup.front()}, {"lead_frames", 0},
   };
}

BoxSetting setting_of(const char* name, const json::Value& missing)
{
   for (const auto& [key, words] :
        {std::pair("typing", text_boxes::kTyping), std::pair("speedup", text_boxes::kSpeedup)})
   {
      if (std::string_view(name) == key)
      {
         return {kWindow, name, missing, 0, static_cast<int>(words.size()) - 1, words};
      }
   }

   auto range = std::ranges::find_if(text_boxes::kWindow, [&](const text_boxes::NumberSetting& setting)
   {
      return std::string_view(setting.key) == name;
   });
   return {kWindow, name, missing, range->lowest, range->highest, {}};
}

std::vector<BoxSetting> make_settings()
{
   std::vector<BoxSetting> settings;

   for (const auto& [name, missing] : window_order())
   {
      settings.push_back(setting_of(name, missing));
   }

   for (const text_boxes::NumberSetting& setting : text_boxes::kFrame)
   {
      settings.push_back({kFrame, setting.key, 0, setting.lowest, setting.highest, {}});
   }

   return settings;
}

} // namespace

const std::vector<BoxSetting>& all()
{
   static const std::vector<BoxSetting> kSettings = make_settings();
   return kSettings;
}

const BoxSetting* find(const std::string& group, const std::string& name)
{
   auto found = std::ranges::find_if(all(), [&](const BoxSetting& setting)
   {
      return setting.group == group && setting.name == name;
   });
   return found != all().end() ? &*found : nullptr;
}

std::map<std::string, std::string> remarks(const std::filesystem::path& engine, const std::string& group)
{
   return engine_header::remarks(engine, "capsule/text/window.h", group == kWindow ? "Config" : "Frame");
}

} // namespace jasper::box_settings
