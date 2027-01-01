/// @file
/// See manifests.h.
#include "compilers/manifests.h"

#include <vector>

#include "errors.h"
#include "hashes.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"

namespace jasper::manifests
{

namespace
{

constexpr std::string_view kEditorKey = "editor";           ///< Editor-only data, dropped before compiling.
constexpr char kPrivateMark = '_';                          ///< First character of keys that are dropped too.
constexpr std::string_view kExtensionKey = "ext";           ///< A connector plugin's block.
constexpr std::string_view kCellExtensionKey = "cell_ext";  ///< A map's per-cell connector blocks.

/// The key that means "the current list item", which no asset may hash to.
constexpr uint32_t kItemKey = 0xFFFFFFFF;

bool is_letter(char c)
{
   return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z');
}

} // namespace

int place_in(const std::vector<std::string>& names, const json::Value& value)
{
   return value.text() != nullptr ? index_of(names, *value.text()) : -1;
}

bool flag(const json::Object& fields, std::string_view key, const std::string& where, bool missing)
{
   const json::Value* value = fields.find(key);

   if (value != nullptr && value->flag() == nullptr)
   {
      refuse(where, ": ", key, " must be true or false");
   }

   return value != nullptr ? *value->flag() : missing;
}

std::string declared(const std::vector<std::string>& names)
{
   std::string joined = join(names, ", ");
   return joined.empty() ? "none declared" : joined;
}

json::Value strip(const json::Value& value)
{
   if (const json::Object* entries = value.object())
   {
      json::Object kept;

      for (const auto& [key, entry] : *entries)
      {
         if (key != kEditorKey && !key.starts_with(kPrivateMark))
         {
            kept.set(key, strip(entry));
         }
      }

      return kept;
   }

   if (const json::Array* list = value.array())
   {
      std::vector<json::Value> kept;
      kept.reserve(list->size());

      for (const json::Value& entry : *list)
      {
         kept.push_back(strip(entry));
      }

      return json::Array(std::move(kept));
   }

   return value;
}

json::Object map_without_extensions(const json::Object& map)
{
   json::Object kept = map;
   kept.remove(kExtensionKey);
   kept.remove(kCellExtensionKey);
   json::Array* layers = kept.edit_array("layers");

   for (size_t i = 0; layers != nullptr && i < layers->size(); i++)
   {
      if (json::Object* layer = layers->edit(i).edit_object())
      {
         layer->remove(kExtensionKey);
      }
   }

   return kept;
}

const json::Object& check_keys(const json::Value& value, const Keys& allowed, const std::string& where)
{
   const json::Object* found = value.object();

   if (found == nullptr)
   {
      throw ManifestError(message(where, ": expected an object"));
   }

   std::set<std::string> unknown;

   for (const auto& [key, entry] : *found)
   {
      if (!allowed.contains(key))
      {
         unknown.insert(key);
      }
   }

   if (!unknown.empty())
   {
      throw ManifestError(message(where, ": unknown key(s) ", join({unknown.begin(), unknown.end()}, ", ")));
   }

   return *found;
}

int integer(const json::Value& value, int lowest, int highest, const std::string& where)
{
   const int64_t* number = value.integer();

   if (number == nullptr || *number < lowest || *number > highest)
   {
      throw ManifestError(message(where, ": expected an integer ", lowest, "-", highest, ", got ", json::repr(value)));
   }

   return static_cast<int>(*number);
}

json::Array list(const json::Object& from, std::string_view key, const std::string& problem)
{
   const json::Value* found = from.find(key);

   if (found == nullptr)
   {
      return {};
   }

   if (found->array() == nullptr)
   {
      throw ManifestError(problem);
   }

   return *found->array();
}

uint32_t asset_key(std::string_view name_space, const std::string& name, const std::string& where)
{
   uint32_t hash = hashes::of(message(name_space, ":", single_spaced(capitals(name))));

   if (hash == kItemKey)
   {
      throw ManifestError(message(where, ": ", json::repr(message(name_space, ":", name)),
                                  " hashes to the reserved $item key; rename the asset"));
   }

   return hash;
}

bool is_absolute(const std::string& path)
{
   bool has_root = path.starts_with('/') || path.starts_with('\\');
   bool has_drive = path.size() > 1 && is_letter(path[0]) && path[1] == ':';
   return has_root || has_drive;
}

} // namespace jasper::manifests
