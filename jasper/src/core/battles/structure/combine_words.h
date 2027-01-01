/// @file
/// The names the combination methods use: in their slots, rules, tables and lists, and in their expressions and
/// conditions. The nurseries' and the calls' expressions read creatures in the same way, so they follow too.
#pragma once

#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"
#include "battles/entry_tools.h"
#include "battles/structure/structure_words.h"

namespace jasper::battle_edits::combine_words
{

/// @name Keys of a method
///@{
inline constexpr const char* kRole = "role";
inline constexpr const char* kRequires = "requires";
inline constexpr const char* kInputs = "inputs";
inline constexpr const char* kSlots = "slots";
inline constexpr const char* kResults = "results";
inline constexpr const char* kTables = "tables";
inline constexpr const char* kCells = "cells";
inline constexpr const char* kKey = "key";
inline constexpr const char* kRecipe = "recipe";
inline constexpr const char* kResult = "result";
inline constexpr const char* kPick = "pick";
inline constexpr const char* kOrder = "order";
inline constexpr const char* kWhen = "when";
inline constexpr const char* kValue = "value";
inline constexpr const char* kMoves = "moves";
inline constexpr const char* kSources = "sources";
inline constexpr const char* kAmounts = "amounts";
inline constexpr const char* kAmount = "amount";
///@}

/// @name The parts of a method; for changing them in a method that can be changed
///@{
std::vector<const json::Object*> slots(const json::Object& method);
std::vector<json::Object*> edit_slots(json::Object& method);
std::vector<const json::Object*> rules(const json::Object& method);
std::vector<json::Object*> edit_rules(json::Object& method);
std::vector<std::pair<std::string, const json::Object*>> tables(const json::Object& method);
std::vector<std::pair<std::string, json::Object*>> edit_tables(json::Object& method);
std::vector<const json::Object*> lists(const json::Object& method);
std::vector<json::Object*> edit_lists(json::Object& method);
std::vector<const json::Object*> sources(const json::Object& method);
std::vector<json::Object*> edit_sources(json::Object& method);
///@}

/// The roles of the slots, and those of the slots that take creatures.
std::vector<std::string> roles(const json::Object& method);
std::vector<std::string> record_roles(const json::Object& method);

/// Whether a slot takes an item.
bool is_item_slot(const json::Object& slot);

/// The items a slot takes.
std::vector<std::string> items(const json::Object& slot);

/// @name The texts of a method that hold conditions of one creature, and expressions
///@{
std::vector<WordHolder> conditions(json::Object& method);
std::vector<WordHolder> expressions(json::Object& method);
///@}

/// @name What a rename of something means for the methods
///@{
/// @param kind  a kind of entry; those the methods can't name give nothing
std::vector<std::string> follow_entry(const LiveData& data, const std::string& kind, const std::string& old,
                                      const NewName& name);
std::vector<std::string> follow_species_field(const LiveData& data, const std::string& old, const NewName& name);

/// A value of a species field that has named ones.
std::vector<std::string> follow_field_value(const LiveData& data, const std::string& field, const std::string& old,
                                            const std::string& name);
std::vector<std::string> follow_role(const LiveData& data, const std::string& old, const NewName& name);
std::vector<std::string> follow_context(const LiveData& data, const std::string& old, const NewName& name);
///@}

/// @name What a new role of a slot means for its method
///@{
std::vector<std::string> rename_slot(json::Object& method, const std::string& old, const std::string& name);
std::vector<std::string> rename_from(json::Object& method, const std::string& old, const std::string& name);
///@}

} // namespace jasper::battle_edits::combine_words
