/// @file
/// See menu_styles.h.
#include "assets/menus/menu_styles.h"

#include <algorithm>
#include <climits>

#include "assets/boxes/box_styles.h"
#include "assets/menus/menu_keys.h"
#include "assets/texts/text_picture.h"
#include "compilers/assets/asset_input.h"
#include "compilers/assets/text_box_compiler.h"
#include "errors.h"
#include "game_text/text_format.h"
#include "json/json_text.h"
#include "pages/engine_header.h"
#include "text.h"

namespace jasper::menu_styles
{

namespace
{

constexpr std::string_view kSpritePrefix = "sprite:";

MenuSetting setting_of(const std::string& name)
{
   for (const text_boxes::NumberSetting& number : text_boxes::kMenu)
   {
      if (name == number.key)
      {
         return {name, MenuSetting::Kind::Number, number.lowest, number.highest, {},
                 name == kCursor ? json::Value() : json::Value(0)};
      }
   }

   for (const text_boxes::WordSetting& setting : text_boxes::kMenuWords)
   {
      if (name == setting.key)
      {
         std::vector<std::string> words;
         std::ranges::transform(setting.words, std::back_inserter(words), [](const auto& word) { return word.first; });
         json::Value missing = words.front();
         return {name, MenuSetting::Kind::Word, 0, static_cast<int>(words.size()) - 1, std::move(words), missing};
      }
   }

   return name == kCancelKeys
             ? MenuSetting{name, MenuSetting::Kind::Keys, 0, 0, text_boxes::kPadKeys, json::Array{"B"}}
             : MenuSetting{name, MenuSetting::Kind::Sprite, 0, 0, {}, {}};
}

int number_of(const MenuSetting& setting, const json::Value& value)
{
   switch (setting.kind)
   {
   case MenuSetting::Kind::Word:
      return std::max(0, value.text() != nullptr ? index_of(setting.words, *value.text()) : 0);

   case MenuSetting::Kind::Sprite:
      return value.is_null() ? 0 : 1;

   case MenuSetting::Kind::Keys:
      return value.array() != nullptr ? menu_keys::bits(value.array()->texts()) : 0;

   case MenuSetting::Kind::Number:
      if (const int64_t* number = value.integer())
      {
         return static_cast<int>(std::clamp<int64_t>(*number, INT_MIN, INT_MAX));
      }

      break;
   }

   return setting.name == kCursor ? text_format::kEnd : 0;
}

/// A value as the style keeps it, or a refusal.
json::Value checked(const MenuSetting& setting, const json::Value& value)
{
   const std::string* word = value.text();

   switch (setting.kind)
   {
   case MenuSetting::Kind::Number:
      if (!asset_input::is_number(value, setting.lowest, setting.highest))
      {
         throw DocumentError(message("menu ", setting.name, " is ", setting.lowest, "-", setting.highest));
      }

      return value;

   case MenuSetting::Kind::Word:
      if (word == nullptr || !contains(setting.words, *word))
      {
         throw DocumentError(message("menu ", setting.name, " is one of ", join(setting.words, ", ")));
      }

      return value;

   case MenuSetting::Kind::Sprite:
      if (word == nullptr || !word->starts_with(kSpritePrefix))
      {
         throw DocumentError(message("menu ", setting.name, " names a sprite asset (sprite:NAME)"));
      }

      return value;

   case MenuSetting::Kind::Keys:
      break;
   }

   const json::Array* keys = value.array();

   if (keys == nullptr || !std::ranges::all_of(*keys, [&](const json::Value& key)
   {
      return key.text() != nullptr && contains(setting.words, *key.text());
   }))
   {
      throw DocumentError(message("menu ", setting.name, " lists keys of ", join(setting.words, ", ")));
   }

   // The pad's order, each key once.
   std::vector<std::string> ordered = setting.words;
   std::erase_if(ordered, [&](const std::string& key) { return !keys->contains(key); });
   return json::Array::of(ordered);
}

} // namespace

const std::vector<MenuSetting>& all()
{
   static const std::vector<MenuSetting> kSettings = []
   {
      std::vector<MenuSetting> settings;
      std::ranges::transform(text_boxes::kMenuOrder, std::back_inserter(settings), setting_of);
      return settings;
   }();
   return kSettings;
}

const MenuSetting* find(const std::string& name)
{
   auto found = std::ranges::find(all(), name, &MenuSetting::name);
   return found != all().end() ? &*found : nullptr;
}

std::map<std::string, std::string> remarks(const std::filesystem::path& engine)
{
   return engine_header::remarks(engine, "capsule/ui/menu.h", "MenuStyle");
}

bool has_menu(const json::Object& style)
{
   return style.child(kMenu) != nullptr;
}

json::Value value(const json::Object& style, const std::string& name)
{
   if (const json::Object* menu = style.child(kMenu); menu != nullptr && menu->contains(name))
   {
      return menu->get(name);
   }

   const MenuSetting* setting = find(name);
   return setting != nullptr ? setting->missing : json::Value();
}

Numbers numbers(const json::Object& style)
{
   Numbers found;
   std::ranges::for_each(all(), [&](const MenuSetting& setting)
   {
      found[setting.name] = number_of(setting, value(style, setting.name));
   });
   return found;
}

void set_menu(Document& manifest, const std::string& key, bool is_on)
{
   json::Object& style = box_styles::edit(manifest, key);

   if (!is_on)
   {
      style.remove(kMenu);
   }
   else if (!style.contains(kMenu))
   {
      style.set(kMenu, json::Object());
   }
}

void set_value(Document& manifest, const std::string& key, const std::string& name, const json::Value& value)
{
   const MenuSetting* setting = find(name);

   if (setting == nullptr)
   {
      throw DocumentError(message("the engine's menu style has no setting ", json::repr(name)));
   }

   json::Object& menu = box_styles::edit(manifest, key).child_or_new(kMenu);

   if (value.is_null())
   {
      menu.remove(name);
   }
   else
   {
      menu.set(name, checked(*setting, value));
   }
}

std::vector<std::string> check(const json::Object& style, const CompiledFont* font)
{
   Numbers n = numbers(style);
   std::vector<std::string> found;

   if (!has_menu(style) || n[kCursor] == text_format::kEnd)
   {
      return found;
   }

   if (font != nullptr && text_picture::advance(*font, n[kCursor]) == 0)
   {
      found.push_back(message("warning: the menu's cursor glyph ", n[kCursor],
                              " is not in the window's font (nothing is drawn)"));
   }

   if (n["cursor_width"] != 0 && n["cursor_x"] + n["cursor_width"] > n["option_x"])
   {
      found.push_back(message("warning: a cursor move clears ", n["cursor_width"], " pixels from ", n["cursor_x"],
                              ", into the options at ", n["option_x"]));
   }

   return found;
}

} // namespace jasper::menu_styles
