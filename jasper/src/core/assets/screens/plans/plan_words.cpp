/// @file
/// See plan_words.h.
#include "assets/screens/plans/plan_words.h"

#include <algorithm>
#include <cctype>
#include <regex>
#include <span>

#include "assets/screens/plans/plan_exit.h"
#include "pages/engine_folder.h"
#include "pages/engine_header.h"
#include "text.h"

namespace jasper
{

namespace
{

/// @name The engine's headers
///@{
constexpr const char* kScreen = "capsule/screen/screen.h";
constexpr const char* kSprites = "capsule/screen/sprites.h";
constexpr const char* kFade = "capsule/screen/fade.h";
constexpr const char* kVideo = "capsule/hal/video.h";
constexpr const char* kPalette = "capsule/gfx/palette.h";
///@}

constexpr std::string_view kShapePrefix = "OBJ_";
constexpr std::string_view kAffinePrefix = "kAffine";

using Texts = std::vector<std::string>;

/// "CopyTilemaps" as "copy_tilemaps".
std::string snake(std::string_view name)
{
   std::string made;

   for (size_t i = 0; i < name.size(); i++)
   {
      auto letter = static_cast<unsigned char>(name[i]);
      bool is_boundary = i > 0 && std::isupper(letter) != 0 &&
                         (std::islower(static_cast<unsigned char>(name[i - 1])) != 0 ||
                          std::isdigit(static_cast<unsigned char>(name[i - 1])) != 0);
      made += is_boundary ? "_" : "";
      made += static_cast<char>(std::tolower(letter));
   }

   return made;
}

PlanWords::Names named(const Texts& names, std::string_view prefix)
{
   PlanWords::Names found;

   for (const std::string& name : names)
   {
      found.add(snake(std::string_view(name).substr(prefix.size())), name);
   }

   return found;
}

/// The names of a list in braces behind a start, without what stands before "::"; none when the text has none.
Texts names_in(const std::string& text, const char* start)
{
   std::smatch match;
   Texts names;

   if (!std::regex_search(text, match, std::regex(message(start, R"(\s*=\s*\{([^}]*)\})"))))
   {
      return names;
   }

   for (const std::string& part : split(match[1].str(), ','))
   {
      std::string name = trimmed(part);

      if (size_t scope = name.rfind("::"); scope != std::string::npos)
      {
         name = name.substr(scope + std::string_view("::").size());
      }

      if (!name.empty())
      {
         names.push_back(name);
      }
   }

   return names;
}

Texts affine_names(const std::string& text)
{
   static const std::regex kName(R"(constexpr\s+uint8_t\s+(kAffine\w+)\s*=)");
   Texts names;

   for (std::sregex_iterator match(text.begin(), text.end(), kName); match != std::sregex_iterator(); ++match)
   {
      names.push_back((*match)[1]);
   }

   return names.empty() ? Texts{"kAffineOff", "kAffineNormal", "kAffineDouble"} : names;
}

FadeStyle handheld_style(const std::string& text)
{
   constexpr size_t kValues = 4;
   constexpr int kDecimal = 10;
   Texts values = names_in(text, "kHandheldFade");

   if (values.size() != kValues)
   {
      return {};
   }

   auto value = values.begin();
   std::optional<int64_t> step = whole_number(*value++, kDecimal);
   std::optional<int64_t> finish = whole_number(*value++, kDecimal);

   if (!step || !finish)
   {
      return {};
   }

   bool is_alternating = *value++ == "true";
   return {static_cast<int>(*step), static_cast<int>(*finish), is_alternating, snake(*value)};
}

} // namespace

PlanWords PlanWords::of(const std::filesystem::path& engine)
{
   constexpr int kMostSprites = 64;
   constexpr int kMostSteps = 8;
   auto words = [&](const char* header, const char* name, std::string_view prefix, const Texts& known)
   {
      Texts found = engine_header::values(engine, header, name);
      return named(found.empty() ? known : found, prefix);
   };
   auto constant = [&](const char* header, const char* name, int missing)
   {
      return engine.empty() ? missing
                            : static_cast<int>(engine_folder::header_constant(engine, header, name, missing));
   };
   std::string screen = engine_header::text_of(engine, kScreen);
   auto has = [&](const std::string& pattern)
   {
      return screen.empty() || std::regex_search(screen, std::regex(pattern));
   };
   PlanWords made;
   made.steps = words(kScreen, "Step", "", {"Tasks", "Animate", "BuildOam", "CopyTilemaps", "Fade", "Main"});
   made.shapes = words(kVideo, "ObjShape", kShapePrefix, {"OBJ_SQUARE", "OBJ_WIDE", "OBJ_TALL"});
   made.modes = words(kVideo, "ObjMode", "", {"Normal", "SemiTransparent", "Window"});
   made.affine = named(affine_names(engine_header::text_of(engine, kSprites)), kAffinePrefix);
   made.roundings = words(kPalette, "Rounding", "", {"Truncate", "Floor"});

   for (const auto& [word, name] : {std::pair("none", "kNoTransition"), std::pair("to_black", "kFadeToBlack"),
                                    std::pair("from_black", "kFadeFromBlack")})
   {
      if (has(message(R"(\b)", name, R"(\b)")))
      {
         made.presets.add(word, name);
      }
   }

   Texts order = names_in(screen, R"(kDefaultSteps\[\])");

   if (order.empty())
   {
      order = {"Tasks", "Animate", "BuildOam", "CopyTilemaps", "Fade"};
   }

   std::ranges::transform(order, std::back_inserter(made.default_steps), snake);

   for (const char* call : PlanExit::kCalls)
   {
      if (has(message(R"(\bvoid\s+)", call, R"(\s*\()")))
      {
         made.exits.emplace_back(call);
      }
   }

   made.handheld = handheld_style(engine_header::text_of(engine, kFade));
   made.max_sprites = constant(kSprites, "kMaxSprites", kMostSprites);
   made.max_steps = constant(kScreen, "kMaxSteps", kMostSteps);
   return made;
}

} // namespace jasper
