/// @file
/// See asset_list.h.
#include "assets/asset_list.h"

#include <algorithm>

#include "compilers/assets/asset_input.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::asset_list
{

namespace
{

constexpr const char* kAssets = "assets";
constexpr const char* kKey = "key";
constexpr const char* kKind = "kind";

/// The place of an asset in the list, whose other entries count too; throws DocumentError when there is none.
size_t place_of(const json::Object& manifest, const std::string& key)
{
   if (const json::Array* all = manifest.array(kAssets))
   {
      auto found = std::ranges::find_if(*all, [&](const json::Value& entry)
      {
         return entry.object() != nullptr && entry.object()->get(kKey).is(key);
      });

      if (found != all->end())
      {
         return static_cast<size_t>(found - all->begin());
      }
   }

   throw DocumentError(message("no asset ", json::repr(key)));
}

} // namespace

std::vector<const json::Object*> assets(const json::Object& manifest, const std::string& kind)
{
   std::vector<const json::Object*> found = manifest.objects(kAssets);

   if (!kind.empty())
   {
      std::erase_if(found, [&](const json::Object* asset) { return !asset->get(kKind).is(kind); });
   }

   return found;
}

std::vector<std::string> keys(const json::Object& manifest, const std::string& kind)
{
   std::vector<std::string> found;

   for (const json::Object* asset : assets(manifest, kind))
   {
      found.push_back(json::words(asset->get(kKey)));
   }

   return found;
}

const json::Object* find(const json::Object& manifest, const std::string& key)
{
   std::vector<const json::Object*> all = manifest.objects(kAssets);
   auto found = std::ranges::find_if(all, [&](const json::Object* asset) { return asset->get(kKey).is(key); });
   return found != all.end() ? *found : nullptr;
}

const json::Object& get(const json::Object& manifest, const std::string& key)
{
   return *(*manifest.array(kAssets))[place_of(manifest, key)].object();
}

json::Object& edit(Document& manifest, const std::string& key)
{
   size_t place = place_of(manifest.data(), key);
   return *manifest.edit_data().edit_array(kAssets)->edit(place).edit_object();
}

void check_new_key(const json::Object& manifest, const json::Value& key, std::optional<size_t> ignored)
{
   uint32_t hash = 0;

   try
   {
      hash = asset_input::key_of(key, "asset");
   }
   catch (const ManifestError& e)
   {
      throw DocumentError(e.what());
   }

   const json::Array* all = manifest.array(kAssets);

   for (size_t i = 0; all != nullptr && i < all->size(); i++)
   {
      const json::Object* other = (*all)[i].object();

      if (other != nullptr && i != ignored && hash_of(other->get(kKey)) == hash)
      {
         throw DocumentError(message(json::repr(key), " is the same key as existing ",
                                     json::repr(other->get(kKey))));
      }
   }
}

void add(Document& manifest, json::Object asset, std::optional<size_t> index)
{
   check_new_key(manifest.data(), asset.get(kKey));
   std::vector<json::Value>& all = manifest.edit_data().array_or_new(kAssets).edit_all();
   size_t place = std::min(index.value_or(all.size()), all.size());
   all.insert(all.begin() + static_cast<ptrdiff_t>(place), json::Value(std::move(asset)));
}

void remove(Document& manifest, const std::string& key)
{
   size_t place = place_of(manifest.data(), key);
   manifest.edit_data().edit_array(kAssets)->remove_at(place);
}

void rename(Document& manifest, const std::string& old, const std::string& key)
{
   size_t place = place_of(manifest.data(), old);
   check_new_key(manifest.data(), key, place);
   json::Array& all = *manifest.edit_data().edit_array(kAssets);
   all.edit(place).edit_object()->set(kKey, key);

   for (size_t i = 0; i < all.size(); i++)
   {
      const json::Object* asset = all[i].object();

      if (asset == nullptr || !asset->get(kKind).is("list"))
      {
         continue;
      }

      const json::Array* items = asset->array("items");
      json::Array changed = items != nullptr ? *items : json::Array();
      std::ranges::replace_if(changed.edit_all(), [&](const json::Value& item) { return item.is(old); },
                              json::Value(key));
      all.edit(i).edit_object()->set("items", changed);
   }
}

std::optional<uint32_t> hash_of(const json::Value& key)
{
   try
   {
      return asset_input::key_of(key, "");
   }
   catch (const ManifestError&)
   {
      return std::nullopt;
   }
}

} // namespace jasper::asset_list
