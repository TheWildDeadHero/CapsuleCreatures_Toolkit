/// @file
/// The numbers of effect logic: written with any number of digits, computed in 32 bits.
#pragma once

#include <cstdint>
#include <optional>
#include <string>
#include <string_view>

#include "json/value.h"

namespace jasper::effects
{

/// Wide enough for every sum and product of two 64-bit numbers.
__extension__ using Wide = __int128;

/// The whole number a node is, or nothing. A number with too many digits stands for the nearest one that can be held,
/// which is far outside what any rule takes.
std::optional<Wide> number_in(const json::Value& node);

/// A number as a node.
json::Value number_node(Wide number);

/// The number a source's digits write, decimal or with 0x.
json::Value number_written(std::string_view text);

/// A number node with the other sign.
json::Value negated(const json::Value& node);

/// A number moved into 32 bits.
int64_t saturated(Wide number);

/// A decimal, such as 1.5, in 256ths, rounded to the nearest.
Wide decimal_factor(std::string_view text);

/// A decimal without needless zeros.
std::string normal_decimal(std::string_view text);

/// A shift's count as the engine holds it.
int shift_count(Wide count);

/// What an operator of two numbers gives; throws ManifestError for an unknown one.
int64_t computed(std::string_view op, int64_t a, int64_t b);

/// A number times a factor in 256ths.
int64_t times_factor(int64_t number, int64_t factor);

} // namespace jasper::effects
