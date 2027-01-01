/// @file
/// See sequence_format.h.
#include "sequences/sequence_format.h"

#include <algorithm>
#include <charconv>
#include <cmath>
#include <optional>

#include "compilers/colors.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"

namespace jasper
{

namespace sequence_format
{

using Numbers = std::map<std::string, int>;

const std::string& operation_name(Operation operation)
{
   static const std::vector<std::string> kNames = {
      "end", "wait", "wait_for", "fade", "video_mode", "bg_load", "bg_show", "bg_pos", "bg_scroll", "blend",
      "blend_ramp", "spr_load", "spr_show", "spr_pos", "spr_move", "spr_anim", "spr_obj_window", "spr_affine",
      "spr_blend", "emitter", "pal_anim", "pal_fade_color", "pal_fade", "scanline", "window", "window_move",
      "text_box", "text_style", "text", "text_clear", "map_show", "map_camera", "map_scroll", "song",
      "song_fade", "sfx", "jump", "if", "repeat", "for_each", "next", "goto",
   };
   return kNames[static_cast<size_t>(operation)];
}

const std::map<std::string, manifests::Keys>& command_keys()
{
   static const std::map<std::string, manifests::Keys> kKeys = {
      {"end", {}},
      {"wait", {"frames"}},
      {"wait_for", {"what", "slot", "keys", "frame", "cond"}},
      {"fade", {"dir", "color", "frames"}},
      {"video_mode", {"mode"}},
      {"bg_load", {"bg", "asset"}},
      {"bg_show", {"bg"}},
      {"bg_hide", {"bg"}},
      {"bg_pos", {"bg", "x", "y"}},
      {"bg_scroll", {"bg", "vx", "vy"}},
      {"blend", {"mode", "src", "tgt", "src_layers", "tgt_layers"}},
      {"blend_ramp", {"src", "tgt", "frames"}},
      {"spr_load", {"slot", "asset"}},
      {"spr_show", {"slot"}},
      {"spr_hide", {"slot"}},
      {"spr_pos", {"slot", "x", "y"}},
      {"spr_move", {"slot", "vx", "vy", "frames"}},
      {"spr_anim", {"slot", "anim"}},
      {"spr_obj_window", {"slot", "on"}},
      {"spr_affine", {"slot", "scale", "angle", "frames"}},
      {"spr_blend", {"slot", "on"}},
      {"emitter", {"slot", "on", "asset"}},
      {"pal_anim", {"slot", "on", "asset"}},
      {"pal_fade", {"palettes", "color", "amount", "frames"}},
      {"scanline", {"bg", "on", "asset"}},
      {"window", {"win", "flags", "x0", "y0", "x1", "y1"}},
      {"window_move", {"win", "x0", "y0", "x1", "y1", "frames"}},
      {"text_box", {"open", "x", "y", "w", "h"}},
      {"text_style", {"style"}},
      {"text", {"target", "x", "y", "align", "typed", "asset"}},
      {"text_clear", {"target", "row", "rows"}},
      {"map_show", {"asset"}},
      {"map_hide", {}},
      {"map_camera", {"x", "y"}},
      {"map_scroll", {"vx", "vy"}},
      {"song", {"asset", "fade_in"}},
      {"song_stop", {}},
      {"song_fade", {"frames"}},
      {"sfx", {"asset"}},
      {"label", {"name"}},
      {"jump", {"to"}},
      {"if", {"cond", "not", "to"}},
      {"repeat", {"count"}},
      {"for_each", {"list", "max"}},
      {"next", {}},
      {"goto", {"to"}},
   };
   return kKeys;
}

const Words& keys()
{
   static const Words kKeys = {"A", "B", "SELECT", "START", "RIGHT", "LEFT", "UP", "DOWN", "R", "L"};
   return kKeys;
}

const std::map<std::string, int>& layers()
{
   static const Numbers kLayers = {{"bg0", 1}, {"bg1", 2},  {"bg2", 4},
                                                      {"bg3", 8}, {"obj", 16}, {"backdrop", 32}};
   return kLayers;
}

const Words& blend_modes()
{
   static const Words kModes = {"off", "alpha", "brighten", "darken"};
   return kModes;
}

const Words& text_targets()
{
   static const Words kTargets = {"bg0", "bg1", "bg2", "bg3", "box"};
   return kTargets;
}

const Words& alignments()
{
   static const Words kAlignments = {"left", "center", "right"};
   return kAlignments;
}

const Words& waits()
{
   static const Words kWaits = {"fade", "sprite", "text", "input", "song_end", "song_frame", "blend", "pal_fade",
                                "window", "cond"};
   return kWaits;
}

const std::map<std::string, int>& stage_flags()
{
   static const Numbers kFlags = {{"reset_visuals", 1}, {"seed_on_press", 2},
                                                     {"exit_on_song_end", kExitOnSongEnd}};
   return kFlags;
}

} // namespace sequence_format

namespace sequence_values
{

namespace
{

[[noreturn]] void refuse_number(const json::Value& value, const std::string& where)
{
   throw ManifestError(message(where, ": ", json::words(value), " is not a number"));
}

/// A text without what Python skips in numbers, and without the sign C++ does not read.
std::string digits_of(std::string text)
{
   std::erase_if(text, [](char c) { return c == '_' || c == ' ' || (c >= '\t' && c <= '\r'); });
   return text.starts_with('+') ? text.substr(1) : text;
}

template <typename Number>
std::optional<Number> read(const std::string& text)
{
   std::string digits = digits_of(text);
   Number found = 0;
   auto [end, problem] = std::from_chars(digits.data(), digits.data() + digits.size(), found);
   bool is_whole = problem == std::errc() && end == digits.data() + digits.size();
   return is_whole ? std::optional(found) : std::nullopt;
}

/// The items of a list that may be missing. A text counts as its characters, none of which is a name here.
json::Array items(const json::Value& value, const std::string& where)
{
   if (!value.is_truthy())
   {
      return {};
   }

   if (value.text() != nullptr)
   {
      json::Array characters;

      for (uint32_t point : code_points(*value.text()))
      {
         characters.add(text_of({point}));
      }

      return characters;
   }

   if (value.array() == nullptr)
   {
      throw ManifestError(message(where, ": expected a list, got ", json::repr(value)));
   }

   return *value.array();
}

/// The first and last number of a palette specification's range ("3", "0-3" or "all"), or nothing.
std::optional<std::pair<int64_t, int64_t>> palette_range(const std::string& text)
{
   if (text == "all")
   {
      return std::pair<int64_t, int64_t>(0, sequence_format::kLastPalette);
   }

   constexpr size_t kEnds = 2;
   std::vector<std::string> ends = split(text, '-');
   std::vector<int64_t> numbers;

   for (const std::string& end : ends)
   {
      if (!end.empty() && end.find_first_not_of("0123456789") == std::string::npos)
      {
         numbers.push_back(read<int64_t>(end).value_or(INT64_MAX));
      }
   }

   if (numbers.empty() || numbers.size() != ends.size() || numbers.size() > kEnds)
   {
      return std::nullopt;
   }

   return std::pair(numbers.front(), numbers.back());
}

} // namespace

int64_t whole(const json::Value& value, const std::string& where)
{
   std::optional<int64_t> found;

   if (const bool* flag = value.flag())
   {
      found = *flag ? 1 : 0;
   }
   else if (const double* number = value.decimal())
   {
      constexpr double kLimit = 9.2e18;
      double cut = std::trunc(*number);
      found = std::abs(cut) < kLimit ? std::optional(static_cast<int64_t>(cut)) : std::nullopt;
   }
   else if (const std::string* text = value.text())
   {
      found = read<int64_t>(*text);
   }
   else if (value.integer() != nullptr)
   {
      found = *value.integer();
   }

   if (!found)
   {
      refuse_number(value, where);
   }

   return *found;
}

double number(const json::Value& value, const std::string& where)
{
   std::optional<double> found;

   if (const double* number = value.decimal())
   {
      found = *number;
   }
   else if (const std::string* text = value.text())
   {
      found = read<double>(*text);
   }
   else
   {
      found = static_cast<double>(whole(value, where));
   }

   if (!found || !std::isfinite(*found))
   {
      refuse_number(value, where);
   }

   return *found;
}

int64_t unsigned_number(const json::Value& value, int bits, const std::string& where, const std::string& name)
{
   if (value.is_null())
   {
      throw ManifestError(message(where, ": missing ", name));
   }

   int64_t found = whole(value, where);
   int64_t highest = (int64_t{1} << bits) - 1;

   if (found < 0 || found > highest)
   {
      throw ManifestError(message(where, ": ", name, " ", json::words(value), " out of range 0..", highest));
   }

   return found;
}

int64_t signed_word(const json::Value& value, const std::string& where)
{
   int64_t found = whole(value, where);

   if (found < INT16_MIN || found > INT16_MAX)
   {
      throw ManifestError(message(where, ": ", json::words(value), " out of int16 range"));
   }

   return found & sequence_format::kWordMask;
}

int64_t fixed(const json::Value& value, const std::string& where)
{
   // nearbyint() rounds halves to even numbers, as Python's round() does.
   double found = std::nearbyint(number(value, where) * sequence_format::kOne);

   if (found < INT16_MIN || found > INT16_MAX)
   {
      throw ManifestError(message(where, ": ", json::words(value), " out of Q8.8 range"));
   }

   return static_cast<int64_t>(found) & sequence_format::kWordMask;
}

uint32_t asset(const json::Value& value, const std::string& where)
{
   if (value.is(sequence_format::kItem))
   {
      return sequence_format::kItemKey;
   }

   if (value.text() == nullptr || value.text()->find(':') == std::string::npos)
   {
      throw ManifestError(message(where, ": asset reference must be 'namespace:NAME', got ", json::repr(value)));
   }

   auto [name_space, name] = split_once(*value.text(), ':');
   return manifests::asset_key(name_space, name, where);
}

int keys(const json::Value& value, const std::string& where)
{
   int mask = 0;

   for (const json::Value& name : items(value, where))
   {
      int bit = name.text() != nullptr ? index_of(sequence_format::keys(), capitals(*name.text())) : -1;

      if (bit < 0)
      {
         throw ManifestError(message(where, ": unknown key ", json::repr(name), " (expected one of ",
                                     json::repr(json::Array::of(sequence_format::keys())), ")"));
      }

      mask |= 1 << bit;
   }

   return mask;
}

int layers(const json::Value& value, const std::string& where)
{
   int mask = 0;

   for (const json::Value& name : items(value, where))
   {
      auto found = sequence_format::layers().find(name.text() != nullptr ? *name.text() : "");

      if (found == sequence_format::layers().end())
      {
         throw ManifestError(message(where, ": unknown layer ", json::repr(name)));
      }

      mask |= found->second;
   }

   return mask;
}

uint32_t palettes(const json::Value& value, const std::string& where)
{
   constexpr size_t kParts = 2;
   uint32_t mask = 0;

   for (const json::Value& item : items(value, where))
   {
      std::vector<std::string> parts = split(json::words(item), ':');
      bool is_sprites = parts.front() == "obj";
      auto range = parts.size() == kParts ? palette_range(parts.back()) : std::nullopt;

      if (!range || !(is_sprites || parts.front() == "bg"))
      {
         throw ManifestError(message(where, ": palette spec ", json::repr(item),
                                     " must look like 'bg:0-3', 'obj:5', 'bg:all'"));
      }

      if (range->first > range->second || range->second > sequence_format::kLastPalette)
      {
         throw ManifestError(message(where, ": palette range ", json::repr(item), " outside 0-15"));
      }

      for (int64_t palette = range->first; palette <= range->second; palette++)
      {
         mask |= 1U << (palette + (is_sprites ? sequence_format::kSpritePaletteBit : 0));
      }
   }

   if (mask == 0)
   {
      throw ManifestError(message(where, ": pal_fade needs at least one palette"));
   }

   return mask;
}

int color(const json::Value& value, const std::string& where)
{
   try
   {
      return Color5::parse(value, where).bgr555();
   }
   catch (const ManifestError&)
   {
      throw ManifestError(message(where, ": color must be '#rrggbb'"));
   }
}

std::string listed(std::vector<std::string> names)
{
   std::sort(names.begin(), names.end());
   return json::repr(json::Array::of(names));
}

} // namespace sequence_values

} // namespace jasper
