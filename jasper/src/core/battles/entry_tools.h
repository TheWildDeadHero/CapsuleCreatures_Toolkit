/// @file
/// Reading and changing manifests that may hold odd values: what has the wrong kind counts as missing.
///
/// Pointers for changing something are good until the document's edit() ends.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "errors.h"
#include "json/json_text.h"
#include "json/value.h"
#include "text.h"

namespace jasper::battle_edits
{

inline constexpr const char* kName = "name";       ///< The key of an entry's name.
inline constexpr const char* kLabel = "label";     ///< The key of the name players see.
inline constexpr const char* kEditor = "editor";   ///< The key the editor keeps its own notes under.
inline constexpr size_t kShownUsers = 6;           ///< How many users a refusal names.

/// What a rename gives: the new name, or nothing to only look for uses.
using NewName = std::optional<std::string>;

/// Refuses an edit with a message of several pieces.
template <typename... Pieces>
[[noreturn]] void deny(const Pieces&... pieces)
{
   throw DocumentError(message(pieces...));
}

/// The names of a list's objects.
std::vector<std::string> names(const json::Object& data, std::string_view key);

/// The object of a list with a name, or null.
const json::Object* named(const json::Object& data, std::string_view key, std::string_view name);

/// The objects of a list, for changing them.
std::vector<json::Object*> edit_objects(json::Object& data, std::string_view key);

/// The object of a list with a name, for changing it, or null.
json::Object* edit_named(json::Object& data, std::string_view key, std::string_view name);

/// The place of the object with a name in a list, or -1.
int place_of_named(const json::Array& list, std::string_view name);

/// Whether an object has a text under the key of its name.
bool has_name(const json::Object& entry);

/// A whole number within bounds; anything else is refused.
int64_t within(const json::Value& value, int64_t lowest, int64_t highest, const std::string& what);

/// Two whole numbers, when a value is a list of them.
std::optional<std::pair<int64_t, int64_t>> pair_of(const json::Value& value);

/// Whether a text holds something but spaces.
bool is_filled(std::string_view text);

/// A key's text, or nothing when it isn't text.
std::optional<std::string> text_in(const json::Object& entry, std::string_view key);

/// Gives a key a value, or takes it away for null.
void put(json::Object& data, std::string_view key, json::Value value);

/// The same for a value that may be missing.
template <typename T>
void put(json::Object& data, std::string_view key, const std::optional<T>& value)
{
   put(data, key, value ? json::Value(*value) : json::Value());
}

/// A note the editor keeps in an entry, or null.
const std::string* note(const json::Object& entry, std::string_view key);

/// Changes a note the editor keeps in an entry; nothing takes it away.
void set_note(json::Object& entry, std::string_view key, const std::optional<std::string>& value);

/// Renames a key in its place; a key that has the new name goes.
void rename_key(json::Object& data, std::string_view old, std::string_view name);

/// Puts a key in front of the others.
void put_first(json::Object& data, std::string_view key, json::Value value);

/// Exchanges an entry of a list with the one some places further.
/// @return whether there is one
bool move_entry(json::Array& list, int from, int by);

/// Takes an entry of a list to another place; the ones between close up.
void place_entry(json::Array& list, int from, int to);

/// Puts an entry into a list, at the end for no place.
/// @return its place
int insert_entry(json::Array& list, json::Value entry, std::optional<int> at = std::nullopt);

/// The entry of a list at a place, for changing it; null when it is no object or the place is outside the list.
json::Object* edit_object_at(json::Array& list, int place);

/// The place of a number or text in a list, or -1.
int place_of(const json::Array& list, const json::Value& value);

/// The first few users, each once and sorted, for a refusal.
std::string users_text(const std::vector<std::string>& found);

/// A text, or null for nothing, as a refusal quotes it.
std::string quoted(const std::optional<std::string>& text);

} // namespace jasper::battle_edits
