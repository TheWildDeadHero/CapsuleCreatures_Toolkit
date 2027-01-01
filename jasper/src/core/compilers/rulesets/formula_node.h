/// @file
/// A formula's syntax tree, and the range of a value.
#pragma once

#include <cstdint>
#include <map>
#include <set>
#include <string>
#include <vector>

namespace jasper
{

/// The lowest and highest value something can have.
struct Bounds
{
   int64_t low = 0;
   int64_t high = 0;

   /// The smallest range that holds some values (one at least).
   static Bounds around(const std::vector<int64_t>& values);

   /// A value moved into the range.
   int64_t clamp(int64_t value) const;

   /// Both ends moved into the range.
   Bounds clamp(const Bounds& other) const;

   /// Whether another range lies inside this one.
   bool holds(const Bounds& other) const;

   /// The range as the messages write it.
   std::string text() const;

   bool operator==(const Bounds&) const = default;
};

/// The range of the 32-bit numbers every formula computes in.
inline constexpr Bounds kInt32Range = {INT32_MIN, INT32_MAX};

/// False and true.
inline constexpr Bounds kBoolRange = {0, 1};

using Constants = std::map<std::string, int64_t>;
using Values = std::map<std::string, int64_t>;
using Ranges = std::map<std::string, Bounds>;

/// A node of a formula's syntax tree.
struct FormulaNode
{
   enum class Kind
   {
      Number,     ///< `text` has its digits, `value` the number (the largest 64-bit number for one too large).
      Variable,   ///< An input or a variable.
      Constant,
      Unary,      ///< An operator before its value.
      Binary,     ///< An operator between two values.
      Call,       ///< A built-in function, a pipeline helper or a named formula.
   };

   Kind kind;
   std::string text;                 ///< A name, an operator or a number's digits.
   int64_t value = 0;                ///< A number's value.
   std::vector<FormulaNode> parts = {};

   /// The names of the inputs the tree reads.
   std::set<std::string> used_inputs() const;
};

} // namespace jasper
