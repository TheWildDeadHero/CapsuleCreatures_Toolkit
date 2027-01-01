/// @file
/// See build_settings.h.
#include "project/build_settings.h"

#include <algorithm>
#include <cstdio>

#include "json/json_text.h"
#include "scripts/script_characters.h"
#include "text.h"

namespace jasper
{

namespace
{

/// Letters of the longest number written, with room to spare.
constexpr size_t kNumberRoom = 32;

constexpr int kDecimal = 10;
constexpr int kHex = 16;
constexpr size_t kHexPrefix = 2;

/// Cycles of one VBlank: 68 lines of 1232 cycles.
constexpr int64_t kVBlankCycles = 68 * 1232;

/// Cycles kept for other work in each VBlank by default.
constexpr int64_t kOtherCycles = 16384;

/// The cost of the largest streaming piece: 4 KB from ROM in words of 6 cycles, and 64 to start. Four of them must fit.
constexpr int64_t kPieceCycles = 64 + 4096 / 4 * 6;
constexpr int64_t kFewestPieces = 4;

/// Slots of a ring of the VRAM queue.
constexpr int64_t kMustLandSlots = 32;
constexpr int64_t kStreamingSlots = 64;
constexpr int64_t kFewestSlots = 4;
constexpr int64_t kMostSlots = 128;

/// WAITCNT's own value, its largest, and the bits that must be 0: 13 is unused, 15 can only be read.
constexpr int64_t kWaitStatesDefault = 0x4014;
constexpr int64_t kWaitStatesMost = 0xFFFF;
constexpr int64_t kReservedWaitBits = 0xA000;

/// The screen arena, in bytes; its blocks start on words.
constexpr int64_t kKilobyte = 1024;
constexpr int64_t kArenaAlign = 4;
constexpr int64_t kArenaDefault = 32 * kKilobyte;
constexpr int64_t kArenaMost = 192 * kKilobyte;

/// The key of the memory budgets, which are no setting, and of those of single owners.
constexpr const char* kBudgets = "memory_budgets";
constexpr const char* kOwners = "owners";

/// The owner of what is in no namespace.
constexpr const char* kGlobalOwner = "(global)";

/// A region of the GBA's memory a budget may name.
struct Region
{
   const char* name;
   int64_t bytes;
};

constexpr int64_t kInternalBytes = 32 * kKilobyte;
constexpr int64_t kExternalBytes = 256 * kKilobyte;
constexpr std::array<Region, 4> kRegions = {{
   {"iwram", kInternalBytes}, {"iwram_code", kInternalBytes}, {"iwram_data", kInternalBytes}, {"ewram", kExternalBytes},
}};

std::string region_names()
{
   std::vector<std::string> names;
   std::ranges::transform(kRegions, std::back_inserter(names), &Region::name);
   return join(names, ", ");
}

/// Whether a text is C++ namespaces joined with "::", such as capsule::audio.
bool is_owner_name(const std::string& text)
{
   constexpr std::string_view kJoint = "::";
   std::string_view rest = text;

   while (true)
   {
      size_t end = std::min(rest.find(kJoint), rest.size());
      std::string_view name = rest.substr(0, end);

      if (name.empty() || script_characters::is_digit(name.front()) ||
          !std::ranges::all_of(name, script_characters::is_word_part))
      {
         return false;
      }

      if (end == rest.size())
      {
         return true;
      }

      rest.remove_prefix(end + kJoint.size());
   }
}

/// Checks one set of region budgets.
/// @param where  what the set belongs to, for errors
void check_regions(const json::Object& budgets, const std::string& where)
{
   for (const auto& [name, value] : budgets)
   {
      auto region = std::ranges::find(kRegions, name, &Region::name);

      if (region == kRegions.end())
      {
         throw SettingsError(message(where, ": unknown region ", json::repr(name), " (regions: ", region_names(), ")"));
      }

      std::string key = message(where, ".", name);
      BuildSetting{.key = key.c_str(), .standard = 0, .lowest = 0, .highest = region->bytes, .help = ""}.parse(value);
   }
}

/// Checks the memory budgets of a "build" object.
void check_budgets(const json::Value& raw)
{
   if (raw.is_null())
   {
      return;
   }

   if (raw.object() == nullptr)
   {
      throw SettingsError(message(kBudgets, " must be an object"));
   }

   json::Object regions = *raw.object();
   json::Value given = regions.get(kOwners, json::Object());
   regions.remove(kOwners);

   if (given.object() == nullptr)
   {
      throw SettingsError(message(kBudgets, ".", kOwners, " must be an object of owner -> region budgets"));
   }

   for (const auto& [owner, budgets] : *given.object())
   {
      if (owner != kGlobalOwner && !is_owner_name(owner))
      {
         throw SettingsError(message(kBudgets, ": owner ", json::repr(owner),
                                     " is not a namespace (such as capsule::audio) or ", kGlobalOwner));
      }

      std::string where = message(kBudgets, ".", kOwners, ".", owner);

      if (budgets.object() == nullptr)
      {
         throw SettingsError(message(where, " must be an object of region budgets (", region_names(), ")"));
      }

      check_regions(*budgets.object(), where);
   }

   check_regions(regions, kBudgets);
}

} // namespace

// -- one setting ------------------------------------------------------------------------------------------------------

int64_t BuildSetting::parse(const json::Value& raw) const
{
   std::optional<int64_t> value;

   if (const std::string* given = raw.text())
   {
      std::string text = trimmed(*given);
      bool has_prefix = text.starts_with("0x") || text.starts_with("0X");
      value = whole_number(text, has_prefix ? kHex : kDecimal);

      if (!value)
      {
         throw SettingsError(message(key, ": ", json::repr(raw), " is not a number"));
      }
   }
   else if (raw.integer() != nullptr)
   {
      value = *raw.integer();
   }
   else if (raw.big() != nullptr)
   {
      throw SettingsError(message(key, ": ", raw.big()->digits, " is outside ", shown(lowest), "..", shown(highest)));
   }
   else
   {
      throw SettingsError(message(key, ": expected a number, got ", json::repr(raw)));
   }

   if (*value < lowest || *value > highest)
   {
      throw SettingsError(message(key, ": ", shown(*value), " is outside ", shown(lowest), "..", shown(highest)));
   }

   // A power of two has one bit set: without its lowest one nothing is left.
   if (is_power_of_two && (*value & (*value - 1)) != 0)
   {
      throw SettingsError(message(key, ": ", *value, " is not a power of two"));
   }

   if (*value % multiple != 0)
   {
      throw SettingsError(message(key, ": ", *value, " is not a multiple of ", multiple));
   }

   if (std::string_view(key) == build_settings::kWaitStates && (*value & kReservedWaitBits) != 0)
   {
      throw SettingsError(message(key, ": bits 13 and 15 of WAITCNT must be 0 (", shown(*value), ")"));
   }

   return *value;
}

std::string BuildSetting::shown(int64_t value) const
{
   if (!is_hex)
   {
      return std::to_string(value);
   }

   // As Python's "0x%04X" does: the sign after the mark counts as a digit.
   constexpr int kDigits = 4;
   std::array<char, kNumberRoom> room{};
   std::snprintf(room.data(), room.size(), value < 0 ? "0x-%0*llX" : "0x%0*llX", value < 0 ? kDigits - 1 : kDigits,
                 static_cast<unsigned long long>(value < 0 ? -value : value));
   return room.data();
}

json::Value BuildSetting::stored(int64_t value) const
{
   return is_hex ? json::Value(shown(value)) : json::Value(value);
}

namespace build_settings
{

const std::vector<BuildSetting>& all()
{
   static const std::vector<BuildSetting> kSettings = {
      {.key = "vram_must_land_slots", .standard = kMustLandSlots, .lowest = kFewestSlots, .highest = kMostSlots,
       .help = "VRAM queue: must-land ring slots (palettes, tilemap rows; all land at the next VBlank)",
       .is_power_of_two = true},
      {.key = "vram_streaming_slots", .standard = kStreamingSlots, .lowest = kFewestSlots, .highest = kMostSlots,
       .help = "VRAM queue: streaming ring slots (tiles and large loads, 4 KB pieces while the budget lasts)",
       .is_power_of_two = true},
      {.key = "vram_budget_cycles", .standard = kVBlankCycles - kOtherCycles,
       .lowest = kFewestPieces * (kPieceCycles + 1), .highest = kVBlankCycles,
       .help = "VRAM queue: cycles of each VBlank for uploads (the rest is register and OAM copies and, later, "
               "the audio mix)"},
      {.key = kWaitStates, .standard = kWaitStatesDefault, .lowest = 0, .highest = kWaitStatesMost,
       .help = "GBA: WAITCNT at start-up (ROM and SRAM wait states, prefetch); the queue's cost table assumes "
               "the default ROM 3/1", .is_hex = true},
      {.key = kArenaBytes, .standard = kArenaDefault, .lowest = kKilobyte, .highest = kArenaMost,
       .help = "Screens: bytes of the screen arena (EWRAM on the GBA) the open screens borrow their buffers from; it "
               "holds the deepest chain of screens open at once (capsule/screen/arena.h)", .multiple = kArenaAlign},
   };
   return kSettings;
}

const BuildSetting* find(const std::string& key)
{
   auto found = std::ranges::find_if(all(), [&](const BuildSetting& setting) { return key == setting.key; });
   return found != all().end() ? &*found : nullptr;
}

Values parse(const json::Value& build)
{
   Values values;

   if (build.is_null())
   {
      return values;
   }

   if (build.object() == nullptr)
   {
      throw SettingsError("\"build\" must be an object");
   }

   for (const auto& [key, raw] : *build.object())
   {
      if (key == kBudgets)
      {
         check_budgets(raw);
         continue;
      }

      const BuildSetting* setting = find(key);

      if (setting == nullptr)
      {
         std::vector<std::string> known;
         std::ranges::transform(all(), std::back_inserter(known), &BuildSetting::key);
         known.push_back(kBudgets);
         throw SettingsError(message("unknown build setting ", json::repr(key), " (known: ", join(known, ", "), ")"));
      }

      values[key] = setting->parse(raw);
   }

   return values;
}

// -- WAITCNT ----------------------------------------------------------------------------------------------------------

const std::vector<WaitField>& wait_fields()
{
   static const std::vector<const char*> kFirst = {"4", "3", "2", "8"};
   static const std::vector<WaitField> kFields = {
      {"sram", "SRAM wait states", 0, kFirst},
      {"ws0_first", "ROM (WS0) first access", 2, kFirst},
      {"ws0_second", "ROM (WS0) sequential access", 4, {"2", "1"}},
      {"ws1_first", "WS1 first access", 5, kFirst},
      {"ws1_second", "WS1 sequential access", 7, {"4", "1"}},
      {"ws2_first", "WS2 first access", 8, kFirst},
      {"ws2_second", "WS2 sequential access", 10, {"8", "1"}},
      {"phi", "PHI terminal output", 11, {"off", "4.19 MHz", "8.38 MHz", "16.78 MHz"}, false},
      {"prefetch", "Prefetch buffer", 14, {"off", "on"}, false},
   };
   return kFields;
}

size_t wait_choice(const WaitField& field, int64_t value)
{
   // There is a choice for every value of the field's bits.
   return static_cast<size_t>(value >> field.shift) & (field.choices.size() - 1);
}

int64_t with_wait_choice(const WaitField& field, int64_t value, size_t choice)
{
   int64_t bits = static_cast<int64_t>(field.choices.size() - 1) << field.shift;
   return (value & ~bits) | static_cast<int64_t>(choice) << field.shift;
}

} // namespace build_settings

} // namespace jasper
