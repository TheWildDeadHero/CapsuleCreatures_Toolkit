/// @file
/// Changes of the rule that says which of two sprites covers the other. Functions that change it belong inside the
/// world document's edit().
#pragma once

#include <array>
#include <string>
#include <vector>

#include "compilers/world_bindings.h"
#include "json/value.h"

namespace jasper::draw_order_edits
{

inline constexpr const char* kKey = "draw_order";
inline constexpr const char* kBase = "elevation_base";

/// The fields that are powers of two.
inline constexpr std::array<const char*, 2> kPowers = {"row_pixels", "wrap"};

/// A number of the rule.
struct Number
{
   const char* field;
   int least;
   int most;
   const char* tip;
};

/// The rule's numbers, in the order the editor shows them.
inline constexpr std::array<Number, 4> kNumbers = {{
   {"bias", DrawOrder::kLeastBias, DrawOrder::kMostBias, "Pixels added to the bottom edge first"},
   {"rows", 0, DrawOrder::kMaxByte, "Rows counted from (the row is subtracted)"},
   {"row_step", 0, DrawOrder::kMaxByte, "Sub-priority steps per row"},
   {"add", 0, DrawOrder::kMaxByte, "Added last"},
}};

/// A sprite of the preview: where it stands, and its place in the order.
struct Sprite
{
   std::string name;
   int bottom;             ///< Its bottom edge on the screen, in pixels.
   int elevation;
   int priority = 0;       ///< Against the background.
   int sub_priority = 0;   ///< Against other sprites of the same priority.

   /// What sprites are ordered by; the lowest is in front.
   int key() const;
};

/// Whether the world states a rule.
bool is_set(const json::Object& world);

/// A number of the rule: the world's, or the engine's own.
int64_t number(const json::Object& world, const std::string& field);

/// The starting value of each level.
std::vector<int64_t> bases(const json::Object& world);

/// Sets a field. What equals the default is not written; without other fields the rule goes.
void set(json::Object& world, const std::string& field, const json::Value& value);
void set_base(json::Object& world, int elevation, int64_t value);

/// Sprites from front to back, as the engine sorts them: at the same place in the order, the lower one is in front.
std::vector<Sprite> order(const json::Object& world, std::vector<Sprite> sprites);

} // namespace jasper::draw_order_edits
