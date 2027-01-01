/// @file
/// The runtime build settings of a game: the "build" object of its reference/project.json. The engine's own copy of
/// these rules is tools/build_settings.py; both must agree.
#pragma once

#include <array>
#include <cstdint>
#include <map>
#include <string>
#include <vector>

#include "errors.h"
#include "json/value.h"

namespace jasper
{

/// A setting that is unknown or out of range.
class SettingsError : public StudioError
{
public:
   using StudioError::StudioError;
};

/// One build setting.
struct BuildSetting
{
   const char* key;       ///< Its key in the "build" object.
   int64_t standard;      ///< The engine's own value.
   int64_t lowest;
   int64_t highest;
   const char* help;      ///< One line on what it does.
   bool is_power_of_two = false;
   bool is_hex = false;   ///< Whether it is shown and stored as a text such as 0x4014.
   int64_t multiple = 1;  ///< Its value is a multiple of this.

   /// Checks a value of a manifest: a number, or a text with a decimal or a 0x number. Throws SettingsError.
   int64_t parse(const json::Value& raw) const;

   /// A value as manifests write it.
   std::string shown(int64_t value) const;

   /// A value as it is stored in the manifest.
   json::Value stored(int64_t value) const;
};

/// A part of WAITCNT, the GBA's wait states: some bits that choose from a list.
struct WaitField
{
   const char* name;
   const char* label;
   int shift;                            ///< Its lowest bit.
   std::vector<const char*> choices;     ///< By the value of its bits.
   bool is_cycles = true;                ///< Whether the choices are numbers of cycles.
};

namespace build_settings
{

using Values = std::map<std::string, int64_t>;

/// @name Keys the editors treat apart
///@{
inline constexpr const char* kWaitStates = "gba_waitcnt";
inline constexpr const char* kArenaBytes = "screen_arena_bytes";
///@}

/// Every setting, in the order they are shown.
const std::vector<BuildSetting>& all();

/// A setting by its key, or null.
const BuildSetting* find(const std::string& key);

/// Checks a "build" object, its memory budgets included; throws SettingsError.
/// @return the settings it gives
Values parse(const json::Value& build);

/// @name WAITCNT
///@{
const std::vector<WaitField>& wait_fields();

/// The place of a field's choice in a value.
size_t wait_choice(const WaitField& field, int64_t value);

/// A value with another choice in a field.
int64_t with_wait_choice(const WaitField& field, int64_t value, size_t choice);
///@}

} // namespace build_settings

} // namespace jasper
