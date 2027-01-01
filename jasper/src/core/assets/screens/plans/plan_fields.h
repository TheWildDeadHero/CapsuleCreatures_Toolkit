/// @file
/// The fields of a screen plan's items.
#pragma once

#include <array>
#include <string>
#include <utility>
#include <vector>

#include "assets/screens/plans/plan_words.h"
#include "json/value.h"

namespace jasper
{

/// A field of a plan's items.
struct PlanField
{
   /// What it holds.
   enum class Kind
   {
      Number,
      Switch,   ///< True or false.
      Word,     ///< One of some words.
      Asset,    ///< An asset's key.
      Name,
   };

   /// The words of a field.
   enum class Words
   {
      None,
      Targets,   ///< Where a palette goes.
      Shapes,
      Modes,
      Affine,
   };

   std::string key;
   Kind kind;
   json::Value missing;            ///< Its value when an item doesn't say.
   std::string help;               ///< What it means.
   int lowest = 0;
   int highest = 0;
   Words words = Words::None;
   std::string asset_kind = {};    ///< The kind of asset it names.

   /// The words it may hold.
   std::vector<std::string> words_of(const PlanWords& known) const;
};

namespace plan_fields
{

/// @name The sections of a plan
///@{
inline constexpr const char* kLayers = "layers";
inline constexpr const char* kPalettes = "palettes";
inline constexpr const char* kWindows = "windows";
inline constexpr const char* kSheets = "sheets";
inline constexpr const char* kSprites = "sprites";
inline constexpr std::array<const char*, 5> kSections = {kLayers, kPalettes, kWindows, kSheets, kSprites};
///@}

/// The palette target that stands for the sprites' colors.
inline constexpr const char* kSpriteColors = "obj";

/// The affine word of a sprite that does not turn.
inline constexpr const char* kPlain = "off";

/// The fields of a section's items.
const std::vector<PlanField>& of(const std::string& section);

/// A field; throws DocumentError when the section has none with this key.
const PlanField& of(const std::string& section, const std::string& key);

/// A field's value in an item: as the file has it, or what a missing one means.
json::Value value(const json::Object& item, const std::string& section, const std::string& key);

/// @name A field of an item; a value of another type counts as missing
///@{
int number(const json::Object& item, const std::string& section, const std::string& key);
bool is_on(const json::Object& item, const std::string& section, const std::string& key);
std::string text(const json::Object& item, const std::string& section, const std::string& key);
///@}

/// Whether a text is a name a header can use: small letters, digits and "_".
bool is_name(const json::Value& value);

/// Checks a value, and reads it when it was typed as text; throws DocumentError when the field cannot hold it.
json::Value check(const PlanWords& words, const std::string& section, const std::string& key, const json::Value& raw);

/// An item with every field at its default and some set.
json::Object new_item(const PlanWords& words, const std::string& section,
                      const std::vector<std::pair<std::string, json::Value>>& given);

} // namespace plan_fields

} // namespace jasper
