/// @file
/// See text_box_compiler.h.
#include "compilers/assets/text_box_compiler.h"

#include <algorithm>

#include "compilers/assets/tile_packing.h"
#include "json/json_text.h"

namespace jasper::text_boxes
{

namespace
{

constexpr int kPixelBits = 4;
constexpr int kMaxByte = 255;
constexpr int kMaxCode = 254;
constexpr int kMaxSound = 65535;
constexpr int kMaxCell = 63;
constexpr int kMaxSize = 32;
constexpr int kMaxTile = 1023;
constexpr int kMaxBank = 15;
constexpr int kMaxPad = 31;
constexpr int kMaxBackground = 3;

constexpr const char* kArrowImage = "arrow_image";
constexpr const char* kCancelKeys = "cancel_keys";
constexpr const char* kArrowSprite = "arrow_sprite";

const manifests::Keys kArrowKeys = {"image", "height", "steps", "delay"};

/// The keys of some settings.
manifests::Keys keys_of(const std::vector<NumberSetting>& settings, manifests::Keys more = {})
{
   for (const NumberSetting& setting : settings)
   {
      more.insert(setting.key);
   }

   return more;
}

/// The settings without some keys, or null when they are no object.
json::Value without(const json::Value& value, const std::vector<std::string>& keys)
{
   if (value.object() == nullptr)
   {
      return {};
   }

   json::Object kept = *value.object();

   for (const std::string& key : keys)
   {
      kept.remove(key);
   }

   return kept;
}

/// The numbers among some settings.
std::map<std::string, int> numbers(const json::Value& given, const std::vector<NumberSetting>& ranges,
                                   const manifests::Keys& allowed, const std::string& where, const char* what)
{
   if (given.object() == nullptr)
   {
      throw ManifestError(message(where, ": ", what, " is an object of settings"));
   }

   manifests::check_keys(given, allowed, message(where, ": ", what));
   std::map<std::string, int> found;

   for (const auto& [key, value] : *given.object())
   {
      auto range = std::find_if(ranges.begin(), ranges.end(), [&key = key](const NumberSetting& setting)
      {
         return key == setting.key;
      });

      if (range == ranges.end())
      {
         continue;
      }

      if (!asset_input::is_number(value, range->lowest, range->highest))
      {
         throw ManifestError(message(where, ": ", what, " ", key, " must be ", range->lowest, "-", range->highest));
      }

      found[key] = static_cast<int>(*value.integer());
   }

   return found;
}

int word(const json::Object& window, const char* key, const std::vector<std::string>& words, const std::string& where)
{
   int place = manifests::place_in(words, window.get(key, words.front()));

   if (place < 0)
   {
      throw ManifestError(message(where, ": window ", key, " is one of ", join(words, ", ")));
   }

   return place;
}

uint32_t font_key(const json::Value& value, const std::string& what, const std::string& where)
{
   if (value.text() == nullptr)
   {
      throw ManifestError(message(where, ": ", what, " names a font asset (\"font:NAME\")"));
   }

   return asset_input::key_of(value, message(where, " ", what));
}

std::map<int, uint32_t> fonts_of(const json::Object& asset, const std::string& where)
{
   json::Value given = asset.get("fonts", json::Object());

   if (given.object() == nullptr)
   {
      throw ManifestError(where + ": fonts maps a Font control's number (\"0\"-\"254\") to a font asset");
   }

   std::map<int, uint32_t> fonts;

   for (const auto& [text, font] : *given.object())
   {
      constexpr int kDecimal = 10;
      bool is_number = !text.empty() && text.find_first_not_of("0123456789") == std::string::npos;
      std::optional<int64_t> number = is_number ? whole_number(text, kDecimal) : std::nullopt;

      if (!number || *number >= kMaxFonts)
      {
         throw ManifestError(message(where, ": fonts: ", json::repr(text), " is not a Font control number (0-",
                                     kMaxFonts - 1, ")"));
      }

      fonts[static_cast<int>(*number)] = font_key(font, "fonts " + text, where);
   }

   return fonts;
}

std::optional<PaletteWords> palette_of(const json::Object* from, const std::string& where)
{
   return from != nullptr && from->contains("palette")
             ? std::optional<PaletteWords>(asset_input::palette(from->get("palette"), {}, where))
             : std::nullopt;
}

TileWords compile_frame(const json::Value& value, AssetInput& input, const std::string& where)
{
   if (!asset_input::is_relative_path(value))
   {
      throw ManifestError(where + ": frame image is a relative path with '/' separators");
   }

   const IndexedImage& image = input.indices(*value.text(), where);

   if (image.w != kFramePixels || image.h != kFramePixels || !asset_input::is_4bpp(image))
   {
      throw ManifestError(message(where, ": frame image ", *value.text(), " must be ", kFramePixels, "x", kFramePixels,
                                  " pixels, indices 0-", AssetInput::kMaxPixel));
   }

   return tile_packing::pack(tile_packing::cut_all(image));
}

/// The pad keys of a menu as the bits the engine reads.
std::string cancel_keys(const json::Value& value, const std::string& where)
{
   const json::Array* keys = value.array();
   std::vector<std::string> names = keys != nullptr ? keys->texts() : std::vector<std::string>();
   bool are_known = std::all_of(names.begin(), names.end(), [](const std::string& key)
   {
      return contains(kPadKeys, key);
   });

   if (keys == nullptr || names.size() != keys->size() || !are_known)
   {
      throw ManifestError(message(where, ": menu cancel_keys lists keys of ", join(kPadKeys, ", ")));
   }

   uint32_t bits = 0;

   for (const std::string& key : names)
   {
      bits |= uint32_t{1} << index_of(kPadKeys, key);
   }

   constexpr int kDigits = 4;
   return hex_text(bits, kDigits) + "u";
}

std::map<std::string, std::string> compile_menu(const json::Value& value, const std::string& where)
{
   if (value.object() == nullptr)
   {
      throw ManifestError(where + ": menu is an object of settings");
   }

   static const manifests::Keys kMenuKeys(kMenuOrder.begin(), kMenuOrder.end());
   std::string at = where + ": menu";
   const json::Object& menu = manifests::check_keys(value, kMenuKeys, at);
   std::map<std::string, std::string> found;

   for (const NumberSetting& setting : kMenu)
   {
      if (menu.contains(setting.key))
      {
         int number = asset_input::number(menu, setting.key, {setting.lowest, setting.highest, 0},
                                          message(where, ": menu ", setting.key, " must be ", setting.lowest, "-",
                                                  setting.highest));
         found[setting.key] = std::to_string(number);
      }
   }

   for (const WordSetting& setting : kMenuWords)
   {
      if (!menu.contains(setting.key))
      {
         continue;
      }

      std::vector<std::string> words;

      for (const auto& [name, constant] : setting.words)
      {
         words.emplace_back(name);
      }

      int place = manifests::place_in(words, menu.get(setting.key));

      if (place < 0)
      {
         throw ManifestError(message(where, ": menu ", setting.key, " is one of ", join(words, ", ")));
      }

      found[setting.key] = message("ui::", setting.words[static_cast<size_t>(place)].second);
   }

   if (menu.contains(kCancelKeys))
   {
      found[kCancelKeys] = cancel_keys(menu.get(kCancelKeys), where);
   }

   if (menu.contains(kArrowSprite))
   {
      if (menu.text(kArrowSprite) == nullptr)
      {
         throw ManifestError(where + ": menu arrow_sprite names a sprite asset (\"sprite:NAME\")");
      }

      found[kArrowSprite] = message("AssetKey{", hex_text(asset_input::key_of(menu.get(kArrowSprite), where)), "u}");
   }

   return found;
}

} // namespace

const std::vector<NumberSetting> kWindow = {
   {"bg", 0, kMaxBackground},
   {"char_block", 0, kMaxBackground},
   {"first_tile", 0, kMaxTile},
   {"palette_bank", 0, kMaxBank},
   {"x", 0, kMaxCell},
   {"y", 0, kMaxCell},
   {"width", 1, kMaxSize},
   {"height", 1, kMaxSize},
   {"left", 0, kMaxByte},
   {"top", 0, kMaxByte},
   {"lines", 1, kMaxByte},
   {"ink", 0, kMaxBank},
   {"shadow", 0, kMaxBank},
   {"background", 0, kMaxBank},
   {"frames_per_char", 0, kMaxByte},
   {"scroll_speed", 0, kMaxByte},
   {"arrow", 0, kMaxCode},
   {"char_delay", 0, kMaxByte},
   {"lead_frames", 0, kMaxByte},
};

const std::vector<std::string> kTyping = {"interval", "counter"};

const std::vector<std::string> kSpeedup = {"rest", "per_frame", "none"};

const std::vector<NumberSetting> kFrame = {
   {"first_tile", 0, kMaxTile}, {"palette_bank", 0, kMaxBank}, {"pad_left", 0, kMaxPad},
   {"pad_top", 0, kMaxPad},     {"pad_right", 0, kMaxPad},     {"pad_bottom", 0, kMaxPad},
};

const std::vector<NumberSetting> kMenu = {
   {"option_x", 0, kMaxByte},
   {"cursor_x", 0, kMaxByte},
   {"top", 0, kMaxByte},
   {"row_height", 0, kMaxByte},
   {"cursor_width", 0, kMaxByte},
   {"cursor_height", 0, kMaxByte},
   {"cursor", 0, kMaxCode},
   {"wrap_above", 0, kMaxByte},
   {"input_delay", 0, kMaxByte},
   {"sound_move", 0, kMaxSound},
   {"sound_choose", 0, kMaxSound},
   {"sound_cancel", 0, kMaxSound},
   {"sound_open", 0, kMaxSound},
   {"arrow_up", 0, kMaxByte},
   {"arrow_down", 0, kMaxByte},
   {"arrow_amplitude", 0, kMaxByte},
   {"arrow_speed", 0, kMaxByte},
};

const std::vector<WordSetting> kMenuWords = {
   {"wrap", {{"never", "kWrapNever"}, {"always", "kWrapAlways"}, {"above", "kWrapAbove"}}},
   {"move_keys", {{"pressed", "kMovePressed"}, {"repeated", "kMoveRepeated"}}},
   {"move_sound", {{"when_moved", "kSoundWhenMoved"}, {"always", "kSoundAlways"}}},
   {"order", {{"one_action", "kOneAction"}, {"every_key", "kEveryKey"}}},
};

const std::vector<std::string> kPadKeys = {"A", "B", "SELECT", "START", "RIGHT", "LEFT",
                                           "UP", "DOWN", "R", "L", "X", "Y"};

const std::vector<std::string> kMenuOrder = {
   "option_x",     "cursor_x",     "top",        "row_height",      "cursor_width", "cursor_height",
   "cursor",       "wrap",         "wrap_above", "input_delay",     "move_keys",    "move_sound",
   "order",        kCancelKeys,    "sound_move", "sound_choose",    "sound_cancel", "sound_open",
   kArrowSprite,   "arrow_up",     "arrow_down", "arrow_amplitude", "arrow_speed",
};

const manifests::Keys kKeys = {"key", "kind", "font", "fonts", "window", "frame", "menu", "palette"};

CompiledTextBox compile(const json::Object& asset, AssetInput& input, const std::string& where)
{
   static const manifests::Keys kWindowKeys = keys_of(kWindow, {"typing", "speedup"});
   static const manifests::Keys kFrameKeys = keys_of(kFrame);
   json::Value window = without(asset.get("window", json::Object()), {kArrowImage});
   json::Value frame = without(asset.get("frame", json::Object()), {"image", "palette"});
   const json::Object* given_window = asset.child("window");
   const json::Object* given_frame = asset.child("frame");
   CompiledTextBox box = {};

   box.key = json::words(asset.get("key"));
   box.window = numbers(window, kWindow, kWindowKeys, where, "window");
   box.window["typing"] = word(*window.object(), "typing", kTyping, where);
   box.window["speedup"] = word(*window.object(), "speedup", kSpeedup, where);
   box.frame = numbers(frame, kFrame, kFrameKeys, where, "frame");
   box.fonts = fonts_of(asset, where);

   if (given_window != nullptr && !given_window->get(kArrowImage).is_null())
   {
      box.arrow = compile_arrow(given_window->get(kArrowImage), input, where);
   }

   if (asset.contains("menu"))
   {
      box.menu = compile_menu(asset.get("menu"), where);
   }

   box.palette = palette_of(&asset, where + " palette");
   box.frame_palette = palette_of(given_frame, where + " frame palette");

   if (given_frame != nullptr && given_frame->contains("image"))
   {
      box.frame_tiles = compile_frame(given_frame->get("image"), input, where);
   }

   box.font = font_key(asset.get("font"), "font", where);
   return box;
}

CompiledArrow compile_arrow(const json::Value& value, AssetInput& input, const std::string& where)
{
   if (value.object() == nullptr)
   {
      throw ManifestError(message(where, ": arrow_image is an object (",
                                  join({kArrowKeys.begin(), kArrowKeys.end()}, ", "), ")"));
   }

   std::string at = where + ": arrow_image";
   const json::Object& given = manifests::check_keys(value, kArrowKeys, at);

   if (!asset_input::is_relative_path(given.get("image")))
   {
      throw ManifestError(where + ": arrow_image image is a relative path with '/' separators");
   }

   const std::string& path = *given.text("image");
   const IndexedImage& image = input.indices(path, where);

   if (image.w != kArrowWidth || image.h < 1 || image.h > kMaxArrowRows || !asset_input::is_4bpp(image))
   {
      throw ManifestError(message(where, ": arrow_image ", path, " must be ", kArrowWidth, " pixels wide, 1-",
                                  kMaxArrowRows, " rows, indices 0-", AssetInput::kMaxPixel));
   }

   CompiledArrow arrow = {TileWords(static_cast<size_t>(image.h)), 0, {}, 0};

   for (size_t i = 0; i < image.indices.size(); i++)
   {
      size_t x = i % kArrowWidth;
      arrow.rows[i / kArrowWidth] |= static_cast<uint32_t>(image.indices[i]) << (x * kPixelBits);
   }

   arrow.height = asset_input::number(given, "height", {1, image.h, image.h},
                                      message(where, ": arrow_image height must be 1-", image.h));
   auto steps = asset_input::numbers(given.get("steps", json::Array{0}), 0, image.h - 1);

   if (!steps || steps->empty() || steps->size() > kMaxArrowRows)
   {
      throw ManifestError(message(where, ": arrow_image steps are 1-", kMaxArrowRows, " rows of the image (0-",
                                  image.h - 1, ")"));
   }

   arrow.steps = std::move(*steps);
   arrow.delay = asset_input::number(given, "delay", {0, kMaxArrowRows, 0},
                                     message(where, ": arrow_image delay must be 0-", kMaxArrowRows));
   return arrow;
}

} // namespace jasper::text_boxes
