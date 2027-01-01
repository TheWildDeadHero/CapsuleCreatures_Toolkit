/// @file
/// The assets of an asset manifest, and the edits of their list. Every change belongs inside the document's edit().
#pragma once

#include <cstdint>
#include <optional>
#include <string>
#include <vector>

#include "documents/document.h"
#include "json/value.h"

namespace jasper::asset_list
{

/// The assets of a kind (empty: every asset).
std::vector<const json::Object*> assets(const json::Object& manifest, const std::string& kind = {});

/// The keys of the assets of a kind, as messages show them.
std::vector<std::string> keys(const json::Object& manifest, const std::string& kind = {});

/// The asset with a key, or null.
const json::Object* find(const json::Object& manifest, const std::string& key);

/// The asset with a key; throws DocumentError when there is none.
const json::Object& get(const json::Object& manifest, const std::string& key);

/// The same, for changing it.
json::Object& edit(Document& manifest, const std::string& key);

/// Refuses a key that is malformed or stands for the same asset as another one's.
/// @param ignored  the place of an asset that may have it: the one being renamed
void check_new_key(const json::Object& manifest, const json::Value& key, std::optional<size_t> ignored = {});

/// Adds an asset, at the end or before a place.
void add(Document& manifest, json::Object asset, std::optional<size_t> index = {});

void remove(Document& manifest, const std::string& key);

/// Renames an asset; the lists that name it follow.
void rename(Document& manifest, const std::string& old, const std::string& key);

/// A key's hash, or nothing when the key is malformed.
std::optional<uint32_t> hash_of(const json::Value& key);

} // namespace jasper::asset_list
