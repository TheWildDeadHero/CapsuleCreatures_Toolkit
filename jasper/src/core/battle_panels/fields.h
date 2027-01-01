/// @file
/// The controls the Battle page's panels are made of.
#pragma once

#include <functional>
#include <optional>
#include <string>
#include <vector>

#include "json/value.h"
#include "panels/node.h"

namespace jasper::battle_edits::views::fields
{

/// Names nothing, where a name can be chosen.
inline constexpr const char* kNone = "(none)";

Node note(const std::string& text);

/// A problem, or that there is none.
Node verdict(const std::optional<std::string>& problem, const std::string& fine = "Compiles.");

/// A value as text (empty for none).
std::string shown(const json::Value& value);

/// The whole number a text is, or nothing.
std::optional<int64_t> typed(const std::string& text);

/// A text; an empty one is nothing.
Node text(const std::string& label, const json::Value& value,
          const std::function<void(const std::optional<std::string>&)>& set);

/// An expression of the battle.
/// @param words    what it may name; they are shown as its tip
/// @param problem  what is wrong with it, shown under it
Node expression(const std::string& label, const json::Value& value, const std::function<void(const std::string&)>& set,
                const std::vector<std::string>& words = {}, const std::optional<std::string>& problem = std::nullopt);

/// What a number that may be missing takes.
struct OptionalNumber
{
   int64_t least;
   int64_t most;
   std::string usual = {};   ///< What holds without it, for its tip.
};

/// A whole number, or nothing when it is left empty. One outside its limits becomes the nearest inside; another text
/// changes nothing.
Node optional_number(const std::string& label, const std::optional<int64_t>& value, const OptionalNumber& limits,
                     const std::function<void(const std::optional<int64_t>&)>& set);

/// A choice by its text; one that is not among the names is added to them.
Node choice(const std::string& label, std::vector<std::string> names, const std::optional<std::string>& value,
            const std::function<void(const std::string&)>& set);

/// A choice that can be none of the names.
Node optional_choice(const std::string& label, const std::vector<std::string>& names,
                     const std::optional<std::string>& value,
                     const std::function<void(const std::optional<std::string>&)>& set,
                     const std::string& none = kNone);

/// Names with a check box each, in their order.
Node ticks(const std::string& label, const std::vector<std::string>& names, const std::vector<std::string>& ticked,
           const std::function<void(const std::vector<std::string>&)>& set);

/// Names with commas between them.
Node names(const std::string& label, const std::vector<std::string>& value,
           const std::function<void(const std::vector<std::string>&)>& set);

/// Controls side by side, on as many lines as they need.
Node row(const nodes::Items& items);

Node group(const std::string& title, nodes::Items items);

/// Everything a panel shows, one below the other; it scrolls.
Node page(nodes::Items items);

/// A text that is an error when something is wrong, and a note otherwise.
Node note_or_error(const std::string& text, bool is_wrong);

} // namespace jasper::battle_edits::views::fields
