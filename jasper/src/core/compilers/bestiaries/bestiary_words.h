/// @file
/// The words of bestiary manifests, and the checks their parts share (the engine's tools/bestiary_compiler.py).
#pragma once

#include <cstdint>
#include <set>
#include <string>
#include <vector>

#include "errors.h"
#include "json/value.h"
#include "text.h"

namespace jasper::bestiaries
{

inline constexpr const char* kSchema = "capsule.bestiary/1";

/// @name Kinds of parameters
///@{
inline constexpr const char* kNumber = "number";
inline constexpr const char* kText = "text";
inline constexpr const char* kChoice = "choice";
inline constexpr const char* kFlags = "flags";
inline constexpr const char* kSpecies = "species";
inline constexpr const char* kArea = "area";
inline constexpr const char* kList = "list";
///@}

/// @name Where a parameter's values are
///@{
inline constexpr const char* kRom = "rom";
inline constexpr const char* kSave = "save";
///@}

/// @name Kinds of functions
///@{
inline constexpr const char* kHabitat = "habitat";
inline constexpr const char* kReveal = "reveal";
inline constexpr const char* kHeldItems = "held_items";
inline constexpr const char* kResearch = "research";
///@}

inline constexpr const char* kAll = "all";                         ///< A dex of every entry.
inline constexpr const char* kResearchLevel = "research_level";
inline constexpr const char* kAtLeast = "at_least";
inline constexpr const char* kMoveUsed = "move_used";

/// @name Keys
///@{
inline constexpr const char* kName = "name";
inline constexpr const char* kKey = "key";
inline constexpr const char* kKind = "kind";
inline constexpr const char* kStorage = "storage";
inline constexpr const char* kDefault = "default";
inline constexpr const char* kOf = "of";
inline constexpr const char* kEntries = "entries";
inline constexpr const char* kDexes = "dexes";
inline constexpr const char* kParameters = "parameters";
inline constexpr const char* kAreas = "areas";
inline constexpr const char* kFunctions = "functions";
inline constexpr const char* kValues = "values";
inline constexpr const char* kScope = "scope";
inline constexpr const char* kMaps = "maps";
inline constexpr const char* kTiers = "tiers";
inline constexpr const char* kMin = "min";
inline constexpr const char* kRules = "rules";
inline constexpr const char* kWhen = "when";
inline constexpr const char* kParams = "params";
inline constexpr const char* kParam = "param";
inline constexpr const char* kTasks = "tasks";
inline constexpr const char* kLevels = "levels";
inline constexpr const char* kEvent = "event";
inline constexpr const char* kMove = "move";
inline constexpr const char* kCounter = "counter";
inline constexpr const char* kSteps = "steps";
inline constexpr const char* kPoints = "points";
inline constexpr const char* kAdd = "add";
inline constexpr const char* kRemove = "remove";
inline constexpr const char* kHidden = "hidden";
///@}

/// @name States an entry can be in
///@{
inline constexpr const char* kSeen = "seen";
inline constexpr const char* kCaught = "caught";
///@}

inline constexpr int kFunctionSubject = 0x80;   ///< The first number of a function among parameters and functions.
inline constexpr int kNoValue = UINT16_MAX;     ///< Stands for no species, and for no area.
inline constexpr int kMaxRecords = UINT16_MAX;

/// The kinds of parameters besides lists.
const std::vector<std::string>& item_kinds();
const std::vector<std::string>& storages();
const std::vector<std::string>& function_kinds();
const std::vector<std::string>& task_events();

/// The conditions that are a single word.
const std::vector<std::string>& condition_words();

template <typename... Pieces>
[[noreturn]] void refuse(const Pieces&... pieces)
{
   throw ManifestError(message(pieces...));
}

/// The keys a part of a bestiary may have: "entry", a kind of parameter and so on.
const std::set<std::string>& keys_of(const std::string& part);

/// @name Checks; they throw ManifestError
///@{
/// @param part  the part of a bestiary whose keys the value may have, such as "entry"
const json::Object& check_keys(const json::Value& value, const std::string& part, const std::string& where);

/// A name that none of some others has; it is added to them.
std::string name_in(const json::Object& from, const std::string& key, const std::string& where,
                    std::set<std::string>& taken);

int64_t integer(const json::Value& value, int64_t lowest, int64_t highest, const std::string& where);

/// A list, or an empty one for null. @param rule  what the message says it is
json::Array list_of(const json::Value& value, size_t least, size_t most, const std::string& rule);
///@}

bool is_rising(const std::vector<int64_t>& numbers);

/// Whether all entries are texts, each there once.
bool are_unique_texts(const json::Array& list);

/// Names as messages list them.
std::string listed(const std::vector<std::string>& names, const std::string& missing = "the manifest declares none");

/// Gives the problems of some work a beginning.
template <typename Work>
auto told_as(const std::string& before, Work work)
{
   try
   {
      return work();
   }
   catch (const ManifestError& error)
   {
      refuse(before, error.what());
   }
}

} // namespace jasper::bestiaries
