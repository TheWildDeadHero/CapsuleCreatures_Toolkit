/// @file
/// What effect logic can read: the fields of a battler, the move, the field and a side.
#pragma once

#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "compilers/rulesets/formula_node.h"
#include "ordered_map.h"

namespace jasper::effects
{

/// Something that can be read.
struct RefSpec
{
   std::string name;       ///< The engine's name for it; empty for what it reads in a way of its own.
   std::string kind;       ///< What the value is: "int", "bool", "battler" or one of value_kinds().
   std::string argument;   ///< The list its argument is a name of; empty for none.
   Bounds range;
   bool writable = false;
   std::string has = {};   ///< What it asks for, for the questions (`has`); empty otherwise.
};

using RefTable = OrderedMap<RefSpec>;

/// @name Names
///@{
inline constexpr const char* kInput = "input";
inline constexpr const char* kNone = "none";
inline constexpr const char* kTransformsWith = "transforms_with";
inline constexpr const char* kStepEffect = "step_effect";
inline constexpr const char* kCombineMethod = "combine_method";
inline constexpr const char* kCombineInputs = "combine_inputs";
inline constexpr const char* kCombineItems = "combine_items";
inline constexpr const char* kBattler = "battler";
inline constexpr const char* kInt = "int";
inline constexpr const char* kBool = "bool";
inline constexpr const char* kAnything = "?";   ///< What `has` asks for when it takes the name of anything.
///@}

/// The engine's readings, in its order.
const std::vector<std::string>& ref_names();

/// The engine's questions, in its order.
const std::vector<std::string>& has_kinds();

/// The battlers every handler knows.
const std::vector<std::string>& battlers();

/// The groups of battlers a loop can go through.
const std::vector<std::string>& battler_sets();

/// @name What can be read
///@{
const RefTable& battler_refs();
const RefTable& move_refs();
const RefTable& field_refs();
const RefTable& side_refs();
const RefTable& global_refs();
///@}

/// The table for what stands before the point of a reference.
const RefTable& refs_of(std::string_view head);

/// The kinds of values that have names, with the list each is from.
const OrderedMap<std::string>& value_kinds();

/// The number that stands for none of a kind.
const OrderedMap<int>& none_values();

/// What `has` looks a name up in, in this order: the kind and its list.
const std::vector<std::pair<std::string, std::string>>& has_lists();

/// Whether a name is taken by a reading without a point.
bool is_global_ref(const std::string& name);

} // namespace jasper::effects
