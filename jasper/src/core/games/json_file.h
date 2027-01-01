/// @file
/// A JSON file opened only to look at, such as data of an imported game that no page edits.
#pragma once

#include <cstddef>
#include <filesystem>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "json/value.h"

namespace jasper
{

/// A value of the file, or a group of the entries of a long list or object.
class JsonPart
{
public:
   explicit JsonPart(json::Value value);

   /// How much a list or object holds, or the value itself, in a few words.
   std::string summary() const;

   /// Whether something is inside.
   bool opens() const;

   /// What is directly inside, with its name; a long list or object is split into groups.
   std::vector<std::pair<std::string, JsonPart>> inside() const;

private:
   JsonPart(json::Value value, size_t start, size_t end);

   size_t count() const;
   std::vector<std::pair<std::string, JsonPart>> entries(size_t start, size_t end) const;

   json::Value value_;
   std::optional<std::pair<size_t, size_t>> range_ = {};   ///< Of a group: its first entry and the one after it.
};

struct JsonFile
{
   std::filesystem::path path;
   json::Value data;
   size_t size;   ///< In bytes.

   /// Opens a file; throws DocumentError when it cannot be read or is no JSON.
   static JsonFile open(const std::filesystem::path& path);

   /// Whether a file can be read and is of another kind than wanted.
   static bool is_other(const std::filesystem::path& path, std::string_view wanted);

   /// What the file is, in a line.
   std::string banner() const;

   /// The name of its kind; empty without one.
   std::string schema() const;
};

} // namespace jasper
