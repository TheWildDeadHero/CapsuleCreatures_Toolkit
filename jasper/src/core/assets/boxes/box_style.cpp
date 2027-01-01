/// @file
/// See box_style.h.
#include "assets/boxes/box_style.h"

#include <algorithm>
#include <climits>

#include "assets/boxes/box_settings.h"
#include "compilers/assets/asset_input.h"
#include "compilers/assets/text_box_compiler.h"
#include "errors.h"
#include "game_text/text_format.h"
#include "json/json_text.h"
#include "numbers.h"
#include "text.h"

namespace jasper::box_style
{

namespace
{

/// A part's text, or an empty one when it says nothing.
std::string text_in(const json::Object* part, const char* key)
{
   return part != nullptr && part->get(key).is_truthy() ? json::words(part->get(key)) : "";
}

std::optional<std::vector<std::string>> texts_in(const json::Object* part, const char* key)
{
   const json::Array* given = part != nullptr ? part->array(key) : nullptr;

   if (given == nullptr)
   {
      return std::nullopt;
   }

   std::vector<std::string> texts;
   std::ranges::transform(*given, std::back_inserter(texts), json::words);
   return texts;
}

TextPens pens_of(const json::Object& style, const std::optional<std::vector<std::string>>& stored)
{
   TextPens pens = {window(style, "ink"), window(style, "shadow"), window(style, "background")};
   std::vector<std::string> given = texts_in(&preview(style), kColors).value_or(std::vector<std::string>());

   if (stored)
   {
      // The first entry is the backdrop: it stays the preview's.
      given.resize(std::min<size_t>(given.size(), 1));

      if (given.empty())
      {
         given.push_back(pens.colors.front().text());
      }

      given.insert(given.end(), stored->begin(), stored->end());
   }

   for (size_t i = 0; i < std::min(given.size(), pens.colors.size()); i++)
   {
      try
      {
         pens.colors[i] = parse_color(given[i]);
      }
      catch (const DocumentError&)
      {
         // The entry keeps its usual color.
      }
   }

   return pens;
}

} // namespace

json::Value value(const json::Object& style, const std::string& group, const std::string& name)
{
   const BoxSetting* setting = box_settings::find(group, name);
   const json::Object* part = style.child(group);
   json::Value given = part != nullptr ? part->get(name) : json::Value();

   if (setting == nullptr)
   {
      return given.integer() != nullptr ? given : json::Value(0);
   }

   bool is_right = setting->words.empty() ? given.integer() != nullptr
                                          : given.text() != nullptr && contains(setting->words, *given.text());
   return is_right ? given : setting->missing;
}

int number(const json::Object& style, const std::string& group, const std::string& name)
{
   json::Value found = value(style, group, name);

   if (const std::string* word = found.text())
   {
      return index_of(box_settings::find(group, name)->words, *word);
   }

   if (const int64_t* given = found.integer())
   {
      return static_cast<int>(std::clamp<int64_t>(*given, INT_MIN, INT_MAX));
   }

   return name == "arrow" ? text_format::kEnd : box_settings::kLayerCharBlock;
}

int window(const json::Object& style, const std::string& name)
{
   return number(style, box_settings::kWindow, name);
}

int frame(const json::Object& style, const std::string& name)
{
   return number(style, box_settings::kFrame, name);
}

const json::Object* arrow_image(const json::Object& style)
{
   const json::Object* part = style.child(box_settings::kWindow);
   return part != nullptr ? part->child(kArrowImage) : nullptr;
}

std::string frame_image(const json::Object& style)
{
   return text_in(style.child(box_settings::kFrame), kFrameImage);
}

std::string preview_image(const json::Object& style)
{
   return text_in(&preview(style), "frame_image");
}

std::optional<CompiledArrow> compiled_arrow(const json::Object& style, const std::filesystem::path& folder)
{
   const json::Object* arrow = arrow_image(style);

   if (arrow == nullptr)
   {
      return std::nullopt;
   }

   try
   {
      AssetInput input(folder);
      return text_boxes::compile_arrow(*arrow, input, json::words(style.get("key")));
   }
   catch (const StudioError&)
   {
      return std::nullopt;
   }
}

TextWindowSettings settings(const json::Object& style, const std::filesystem::path& folder)
{
   TextWindowSettings made = {};
   made.width = window(style, "width");
   made.height = window(style, "height");
   made.left = window(style, "left");
   made.top = window(style, "top");
   made.lines = window(style, "lines");
   made.ink = window(style, "ink");
   made.shadow = window(style, "shadow");
   made.background = window(style, "background");
   made.frames_per_char = window(style, "frames_per_char");
   made.scroll_speed = window(style, "scroll_speed");
   made.arrow = window(style, "arrow");
   made.typing = static_cast<TypingMode>(window(style, "typing"));
   made.char_delay = window(style, "char_delay");
   made.speedup = static_cast<SpeedupMode>(window(style, "speedup"));
   made.lead_frames = window(style, "lead_frames");
   made.picture = compiled_arrow(style, folder);
   return made;
}

const json::Object& preview(const json::Object& style)
{
   static const json::Object kNone;
   const json::Object* editor = style.child(kEditor);
   const json::Object* found = editor != nullptr ? editor->child(kPreview) : nullptr;
   return found != nullptr ? *found : kNone;
}

std::optional<std::vector<std::string>> palette(const json::Object& style)
{
   return texts_in(&style, kPalette);
}

std::optional<std::vector<std::string>> frame_palette(const json::Object& style)
{
   return texts_in(style.child(box_settings::kFrame), kPalette);
}

TextPens pens(const json::Object& style)
{
   return pens_of(style, palette(style));
}

TextPens frame_pens(const json::Object& style)
{
   std::optional<std::vector<std::string>> own = frame_palette(style);
   return pens_of(style, own ? own : palette(style));
}

PairOf<int> frame_entries(const json::Object& style)
{
   PairOf<int> entries = kNewEntries;
   const json::Array* given = preview(style).array(kFrameEntries);

   for (size_t i = 0; given != nullptr && i < std::min(given->size(), entries.size()); i++)
   {
      if (const int64_t* entry = (*given)[i].integer())
      {
         entries[i] = static_cast<int>(*entry);
      }
   }

   return entries;
}

Rgb parse_color(const std::string& text)
{
   std::string digits = trimmed(text);
   digits.erase(0, std::min(digits.find_first_not_of('#'), digits.size()));

   if (std::optional<Rgb> color = Rgb::parse("#" + digits))
   {
      return *color;
   }

   throw DocumentError(message(json::repr(text), " is not a colour (#rrggbb)"));
}

} // namespace jasper::box_style
