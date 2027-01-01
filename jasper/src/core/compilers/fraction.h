/// @file
/// Fractions, as manifests give rates and multipliers ("1/8", "12.5%", 0.5).
#pragma once

#include <cstdint>
#include <optional>
#include <string>
#include <string_view>

namespace jasper
{

/// A fraction in lowest terms.
struct Fraction
{
   int64_t n;   ///< The number above the line.
   int64_t d;   ///< The number below it, above 0.

   /// A fraction, reduced.
   static Fraction of(int64_t n, int64_t d);

   /// The closest fraction to a decimal number with a denominator of at most `limit`; nothing for a number too large.
   static std::optional<Fraction> near(double number, int64_t limit);

   /// Reads "n/m" or "p%"; nothing when the text is neither.
   static std::optional<Fraction> read(std::string_view text);

   /// Whether it is larger than another.
   bool is_above(const Fraction& other) const;

   /// The closest fraction with a denominator of at most `limit`, by continued fractions.
   Fraction limited(int64_t limit) const;

   /// @return it as a percentage with at most two places, such as "12.5%", or as a fraction where that isn't exact
   std::string percent_text() const;
};

} // namespace jasper
