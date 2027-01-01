/// @file
/// See plan_fade.h.
#include "assets/screens/plans/plan_fade.h"

#include <algorithm>
#include <array>
#include <climits>

#include "assets/screens/map_entry.h"
#include "assets/screens/screen_colors.h"
#include "compilers/colors.h"
#include "errors.h"
#include "json/json_text.h"
#include "ordered_map.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr const char* kBlack = "#000000";
constexpr const char* kWhite = "#f8f8f8";
constexpr const char* kAll = "all";

const OrderedMap<std::optional<PlanFade>>& all_presets()
{
   static const OrderedMap<std::optional<PlanFade>> kPresets = []
   {
      auto fade = [](int from, int to, const char* color) { return PlanFade{UINT32_MAX, 0, from, to, color}; };
      OrderedMap<std::optional<PlanFade>> made;
      made.add("none", std::nullopt);
      made.add("to_black", fade(PlanFade::kClear, PlanFade::kFull, kBlack));
      made.add("from_black", fade(PlanFade::kFull, PlanFade::kClear, kBlack));
      made.add("to_white", fade(PlanFade::kClear, PlanFade::kFull, kWhite));
      made.add("from_white", fade(PlanFade::kFull, PlanFade::kClear, kWhite));
      return made;
   }();
   return kPresets;
}

uint32_t mask_of(const json::Value& value)
{
   constexpr uint32_t kBackgrounds = USHRT_MAX;

   if (const std::string* word = value.text())
   {
      if (*word == kAll)
      {
         return UINT32_MAX;
      }

      if (*word == "bg" || *word == "obj")
      {
         return *word == "bg" ? kBackgrounds : kBackgrounds << MapEntry::kBanks;
      }

      throw DocumentError("mask: one of all, bg, obj or a number");
   }

   const int64_t* number = value.integer();

   if (number == nullptr || *number < 0 || *number > UINT32_MAX)
   {
      throw DocumentError("mask: a 32-bit bank mask (bits 0-15 BG, 16-31 OBJ)");
   }

   return static_cast<uint32_t>(*number);
}

int number(const json::Object& given, const char* key, int lowest, int highest, int missing)
{
   json::Value value = given.get(key, missing);
   const int64_t* found = value.integer();

   if (found == nullptr || *found < lowest || *found > highest)
   {
      throw DocumentError(message(key, ": ", lowest, "-", highest));
   }

   return static_cast<int>(*found);
}

} // namespace

const std::vector<std::string>& PlanFade::presets()
{
   static const std::vector<std::string> kNames = all_presets().names();
   return kNames;
}

std::optional<PlanFade> PlanFade::of(const json::Value& value)
{
   static constexpr std::array<std::string_view, 5> kKeys = {"mask", "delay", "from", "to", "color"};

   if (const std::string* word = value.text())
   {
      const std::optional<PlanFade>* preset = all_presets().find(*word);

      if (preset == nullptr)
      {
         throw DocumentError(message("transition ", json::repr(value), ": one of ", join(presets(), ", "),
                                     " or a fade object"));
      }

      return *preset;
   }

   const json::Object* given = value.object();

   if (given == nullptr)
   {
      throw DocumentError("a transition is a preset word or a fade object");
   }

   std::vector<std::string> unknown = given->keys();
   std::erase_if(unknown, [](const std::string& key) { return std::ranges::find(kKeys, key) != kKeys.end(); });
   std::ranges::sort(unknown);

   if (!unknown.empty())
   {
      throw DocumentError(message("a fade has no ", join(unknown, ", ")));
   }

   PlanFade fade;
   fade.mask = mask_of(given->get("mask", kAll));
   fade.delay = number(*given, "delay", SCHAR_MIN, SCHAR_MAX, 0);
   fade.from = number(*given, "from", kClear, kFull, kClear);
   fade.to = number(*given, "to", kClear, kFull, kFull);
   fade.color = given->get("color", kBlack);
   screen_colors::number_of(fade.color);
   return fade;
}

std::vector<PlanFade::Amounts> PlanFade::frames(const FadeStyle& style) const
{
   constexpr size_t kMaxCalls = 4096;
   int step = delay < 0 ? style.step - delay : style.step;
   int wait = std::max(delay, 0);
   int amount = from;
   int background = from;
   int sprites = from;
   int waited = wait;
   int finished = 0;
   bool is_sprites_turn = false;
   bool is_finishing = false;
   std::vector<Amounts> made;

   while (made.size() < kMaxCalls)
   {
      if (is_finishing)
      {
         made.emplace_back(background, sprites);

         if (finished++ == style.finish_calls)
         {
            break;
         }

         continue;
      }

      if (!is_sprites_turn && waited < wait)
      {
         waited++;
         made.emplace_back(background, sprites);
         continue;
      }

      waited = is_sprites_turn ? waited : 0;
      background = is_sprites_turn ? background : amount;
      sprites = is_sprites_turn || !style.is_alternating ? amount : sprites;
      is_sprites_turn = style.is_alternating && !is_sprites_turn;

      if (!is_sprites_turn)
      {
         is_finishing = amount == to;
         amount = amount < to ? std::min(amount + step, to) : std::max(amount - step, to);
      }

      made.emplace_back(background, sprites);
   }

   return made;
}

int PlanFade::blend(int from, int to, int amount, const std::string& rounding)
{
   auto channel = [&](int a, int b)
   {
      int way = (b - a) * amount;
      bool is_rounded_down = rounding == FadeStyle::kFloor && way % kFull < 0;
      return a + way / kFull - (is_rounded_down ? 1 : 0);
   };
   Color5 a = Color5::from_bgr555(from);
   Color5 b = Color5::from_bgr555(to);
   return Color5{channel(a.r, b.r), channel(a.g, b.g), channel(a.b, b.b)}.bgr555();
}

} // namespace jasper
