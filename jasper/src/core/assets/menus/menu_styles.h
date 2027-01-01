/// @file
/// The menu settings of text box styles and their edits.
#pragma once

#include <filesystem>
#include <map>
#include <string>
#include <vector>

#include "compilers/assets/asset_records.h"
#include "documents/document.h"
#include "json/value.h"

namespace jasper
{

/// A setting of a menu.
struct MenuSetting
{
   /// What it holds.
   enum class Kind
   {
      Number,
      Word,     ///< One of some words.
      Keys,     ///< Keys of the pad.
      Sprite,   ///< A sprite asset's key.
   };

   std::string name;
   Kind kind;
   int lowest;                       ///< A number's lowest value.
   int highest;
   std::vector<std::string> words;   ///< The words or keys it can hold.
   json::Value missing;              ///< Its value when the style leaves it out; null: none.
};

namespace menu_styles
{

/// @name Settings with a meaning of their own
///@{
inline constexpr const char* kMenu = "menu";                     ///< The style's part with the settings.
inline constexpr const char* kCancelKeys = "cancel_keys";        ///< The keys that cancel.
inline constexpr const char* kArrowSprite = "arrow_sprite";      ///< The arrows' sprite.
inline constexpr const char* kCursor = "cursor";                 ///< The cursor's glyph.
///@}

/// The engine's numbers of a menu's settings, by name.
using Numbers = std::map<std::string, int>;

/// Every setting, in the engine's order.
const std::vector<MenuSetting>& all();

/// The setting with a name, or null.
const MenuSetting* find(const std::string& name);

/// What the engine's header says about each setting.
std::map<std::string, std::string> remarks(const std::filesystem::path& engine);

bool has_menu(const json::Object& style);

/// A setting's value: a number, a word, a list of keys, a sprite's key, or null for none.
json::Value value(const json::Object& style, const std::string& name);

/// The settings as the engine's numbers; the arrows' sprite counts as 1 when there is one.
Numbers numbers(const json::Object& style);

/// Gives a style a menu with every setting left out, or takes its menu away.
void set_menu(Document& manifest, const std::string& key, bool is_on);

/// Sets a setting; null leaves it out.
void set_value(Document& manifest, const std::string& key, const std::string& name, const json::Value& value);

/// What looks wrong with a style's menu.
std::vector<std::string> check(const json::Object& style, const CompiledFont* font);

} // namespace menu_styles

} // namespace jasper
