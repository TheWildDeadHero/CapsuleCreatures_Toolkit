/// @file
/// See asset_tables.h.
#include "assets/tables/asset_tables.h"

#include <algorithm>
#include <set>

#include "assets/asset_list.h"
#include "compilers/assets/asset_compiler.h"
#include "compilers/assets/asset_input.h"
#include "compilers/manifests.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::asset_tables
{

namespace
{

using Paths = std::set<std::filesystem::path>;

std::filesystem::path folder_of(const Document& manifest)
{
   return manifest.path().parent_path();
}

/// The schema of the files in a list; throws DocumentError for a key that is no list.
std::string schema_of(const std::string& key)
{
   if (key == kIncludes)
   {
      return assets::kSchema;
   }

   if (key == kTables)
   {
      return asset_expansion::kTableSchema;
   }

   throw DocumentError(message(json::repr(key), " is not one of ", kIncludes, ", ", kTables));
}

/// A file's object, or nothing when it cannot be read or holds something else.
std::optional<json::Object> read(const std::filesystem::path& path)
{
   try
   {
      return json::load(path);
   }
   catch (const StudioError&)
   {
      return std::nullopt;
   }
}

/// The files a manifest's list names.
std::vector<std::filesystem::path> listed(const json::Object& data, const std::string& key,
                                          const std::filesystem::path& owner)
{
   std::vector<std::filesystem::path> found;

   if (const json::Array* paths = data.array(key))
   {
      std::ranges::transform(*paths, std::back_inserter(found), [&](const json::Value& relative)
      {
         return real_path(owner.parent_path() / json::words(relative));
      });
   }

   return found;
}

/// Whether a manifest includes another one, directly or not.
bool reaches(const std::filesystem::path& path, const std::filesystem::path& target, Paths& seen)
{
   if (path == target)
   {
      return true;
   }

   if (!seen.insert(path).second)
   {
      return false;
   }

   std::optional<json::Object> data = read(path);
   return data && std::ranges::any_of(listed(*data, kIncludes, path), [&](const std::filesystem::path& inner)
   {
      return reaches(inner, target, seen);
   });
}

void collect(const json::Object& data, const std::filesystem::path& owner, const std::filesystem::path& folder,
             std::vector<TableFile>& found, Paths& seen)
{
   for (const std::filesystem::path& path : listed(data, kTables, owner))
   {
      std::optional<json::Object> table = read(path);
      found.push_back({path, relative_path(path, folder), table ? language_of(*table) : "", owner});
   }

   std::vector<std::filesystem::path> included = listed(data, kIncludes, owner);
   std::erase_if(included, [&](const std::filesystem::path& path) { return !seen.insert(path).second; });

   for (const std::filesystem::path& path : included)
   {
      if (std::optional<json::Object> inner = read(path))
      {
         collect(*inner, path, folder, found, seen);
      }
   }
}

/// The translations beside a table.
std::vector<TableFile> translations(const TableFile& table, const std::filesystem::path& folder)
{
   std::filesystem::path above = table.path.parent_path().parent_path();
   std::vector<std::filesystem::path> folders;
   std::error_code unreadable;

   for (const auto& entry : std::filesystem::directory_iterator(above, unreadable))
   {
      std::error_code gone;

      if (entry.is_directory(gone))
      {
         folders.push_back(entry.path());
      }
   }

   std::ranges::sort(folders);
   std::vector<TableFile> found;

   for (const std::filesystem::path& beside : folders)
   {
      std::filesystem::path candidate = beside / table.path.filename();

      if (!is_there(candidate) || real_path(candidate) == table.path)
      {
         continue;
      }

      std::filesystem::path path = real_path(candidate);
      std::optional<json::Object> data = read(path);

      if (!data || !data->get("schema").is(asset_expansion::kTableSchema))
      {
         continue;
      }

      if (std::string language = language_of(*data); !language.empty() && language != table.language)
      {
         found.push_back({path, relative_path(path, folder), language, table.owner, false});
      }
   }

   return found;
}

/// The keys of every table with their languages, as far as choosing a build's texts needs them.
std::vector<TableText> table_texts(const Document& manifest, const OpenTables& open)
{
   std::vector<TableText> found;

   for (const TableFile& file : tables(manifest))
   {
      auto shown = open.find(file.path);
      std::optional<json::Object> data = shown != open.end() ? shown->second->data() : read(file.path);
      const json::Object* texts = data ? data->child("texts") : nullptr;

      if (texts == nullptr)
      {
         continue;
      }

      auto table = std::make_shared<TextTable>();

      if (const json::Value& language = data->get(kLanguage); !language.is_null())
      {
         table->language = json::words(language);
      }

      for (const std::string& key : texts->keys())
      {
         found.push_back({key, "", false, std::nullopt, table});
      }
   }

   return found;
}

json::Object language_settings(const json::Object& manifest)
{
   json::Object settings;

   for (const char* key : {kLanguage, kFallback})
   {
      if (const json::Value* value = manifest.find(key))
      {
         settings.set(key, *value);
      }
   }

   return settings;
}

std::optional<std::string> problem_with(const std::vector<TableText>& texts, const json::Object& settings)
{
   try
   {
      asset_expansion::select(texts, settings, "");
      return std::nullopt;
   }
   catch (const ManifestError& e)
   {
      return e.what();
   }
}

size_t place_of(const std::vector<std::string>& have, const std::string& key, const std::string& path)
{
   int place = index_of(have, path);

   if (place < 0)
   {
      throw DocumentError(message(path, " is not in ", key));
   }

   return static_cast<size_t>(place);
}

/// The schema a file names; throws DocumentError when it cannot be read.
json::Value schema_in(const std::filesystem::path& file, const std::string& relative)
{
   try
   {
      json::Value found = json::parse(read_text_file(file));
      return found.object() != nullptr ? found.object()->get("schema") : json::Value();
   }
   catch (const StudioError& e)
   {
      throw DocumentError(message("cannot read ", relative, ": ", asset_input::reason_of(file, e)));
   }
}

} // namespace

std::vector<std::string> entries(const Document& manifest, const std::string& key)
{
   schema_of(key);
   std::vector<std::string> found;

   if (const json::Array* paths = manifest.data().array(key))
   {
      std::ranges::transform(*paths, std::back_inserter(found), json::words);
   }

   return found;
}

std::string add_entry(Document& manifest, const std::string& key, const std::string& path)
{
   std::string schema = schema_of(key);
   std::string relative = path;

   if (manifests::is_absolute(path))
   {
      relative = relative_path(real_path(path), real_path(folder_of(manifest)));
   }
   else
   {
      std::ranges::replace(relative, '\\', '/');
   }

   std::vector<std::string> have = entries(manifest, key);

   if (contains(have, relative))
   {
      throw DocumentError(message(relative, " is in ", key, " already"));
   }

   std::filesystem::path file = folder_of(manifest) / relative;

   if (!schema_in(file, relative).is(schema))
   {
      throw DocumentError(message(relative, " is not a ", schema, " file"));
   }

   if (Paths seen; key == kIncludes && reaches(real_path(file), real_path(manifest.path()), seen))
   {
      throw DocumentError(message("includes: ", relative, " includes this manifest (a cycle)"));
   }

   have.push_back(relative);
   manifest.edit_data().set(key, json::Array::of(have));
   expanded(manifest);
   return relative;
}

void remove_entry(Document& manifest, const std::string& key, const std::string& path)
{
   std::vector<std::string> have = entries(manifest, key);
   have.erase(have.begin() + static_cast<ptrdiff_t>(place_of(have, key, path)));

   if (have.empty())
   {
      manifest.edit_data().remove(key);
   }
   else
   {
      manifest.edit_data().set(key, json::Array::of(have));
   }
}

void move_entry(Document& manifest, const std::string& key, const std::string& path, int step)
{
   std::vector<std::string> have = entries(manifest, key);
   auto from = static_cast<ptrdiff_t>(place_of(have, key, path));
   have.erase(have.begin() + from);
   have.insert(have.begin() + std::clamp<ptrdiff_t>(from + step, 0, static_cast<ptrdiff_t>(have.size())), path);
   manifest.edit_data().set(key, json::Array::of(have));
}

asset_expansion::Expanded expanded(const Document& manifest)
{
   try
   {
      return asset_expansion::expand(manifest.data(), folder_of(manifest));
   }
   catch (const ManifestError& e)
   {
      throw DocumentError(e.what());
   }
}

std::vector<TableFile> tables(const Document& manifest)
{
   std::vector<TableFile> found;
   std::filesystem::path path = real_path(manifest.path());
   Paths seen = {path};
   collect(manifest.data(), path, path.parent_path(), found, seen);
   return found;
}

std::vector<TableFile> table_set(const Document& manifest)
{
   std::vector<TableFile> found = tables(manifest);
   Paths seen;
   std::ranges::transform(found, std::inserter(seen, seen.end()), &TableFile::path);
   std::filesystem::path folder = real_path(folder_of(manifest));

   for (size_t i = 0, listed_count = found.size(); i < listed_count; i++)
   {
      for (TableFile& translation : translations(found[i], folder))
      {
         if (seen.insert(translation.path).second)
         {
            found.push_back(std::move(translation));
         }
      }
   }

   return found;
}

KeyMatrix key_matrix(const OpenTables& tables, const std::vector<std::filesystem::path>& order)
{
   KeyMatrix matrix;
   std::map<std::string, size_t> places;

   for (const std::filesystem::path& path : order)
   {
      auto table = tables.find(path);
      const json::Object* texts = table != tables.end() ? table->second->data().child("texts") : nullptr;

      if (texts == nullptr)
      {
         continue;
      }

      for (const std::string& key : texts->keys())
      {
         auto [place, is_new] = places.emplace(key, matrix.size());

         if (is_new)
         {
            matrix.push_back({key, {}});
         }

         matrix[place->second].second[language_of(table->second->data())] = path;
      }
   }

   return matrix;
}

std::map<std::string, std::vector<std::string>> missing_translations(const KeyMatrix& matrix,
                                                                     const OpenTables& tables)
{
   std::map<std::string, std::vector<std::string>> missing;

   for (const auto& [path, table] : tables)
   {
      std::string language = language_of(table->data());

      if (language.empty() || missing.contains(language))
      {
         continue;
      }

      std::vector<std::string>& keys = missing[language];

      for (const auto& [key, places] : matrix)
      {
         if (!places.contains(language) && !places.contains(""))
         {
            keys.push_back(key);
         }
      }

      std::ranges::sort(keys);
   }

   std::erase_if(missing, [](const auto& entry) { return entry.second.empty(); });
   return missing;
}

std::vector<std::string> fallback_keys(const KeyMatrix& matrix, const std::string& language,
                                       const std::string& fallback)
{
   std::vector<std::string> keys;

   if (fallback.empty() || fallback == language)
   {
      return keys;
   }

   for (const auto& [key, places] : matrix)
   {
      if (places.contains(fallback) && !places.contains(language) && !places.contains(""))
      {
         keys.push_back(key);
      }
   }

   std::ranges::sort(keys);
   return keys;
}

std::string language_of(const json::Object& table)
{
   const json::Value* language = table.find(kLanguage);
   return language != nullptr ? json::words(*language) : "";
}

std::string language_setting(const Document& manifest, const std::string& key)
{
   if (key != kLanguage && key != kFallback)
   {
      throw DocumentError(message(json::repr(key), " is not one of ", kLanguage, ", ", kFallback));
   }

   return manifest.data().text_or(key, "");
}

std::vector<std::string> languages(const Document& manifest, const OpenTables& open)
{
   std::set<std::string> found;

   for (const TableText& text : table_texts(manifest, open))
   {
      if (text.table->language)
      {
         found.insert(*text.table->language);
      }
   }

   return {found.begin(), found.end()};
}

std::optional<std::string> language_problem(const Document& manifest, const OpenTables& open)
{
   return problem_with(table_texts(manifest, open), language_settings(manifest.data()));
}

std::string build_language(const Document& manifest, const OpenTables& open)
{
   std::vector<std::string> known = languages(manifest, open);
   std::string chosen = language_setting(manifest, kLanguage);

   if (chosen.empty() && known.size() == 1)
   {
      chosen = known.front();
   }

   return contains(known, chosen) ? chosen : "";
}

void set_language(Document& manifest, const std::string& key, const std::string& value, const OpenTables& open)
{
   language_setting(manifest, key);

   if (value.empty())
   {
      manifest.edit_data().remove(key);
      return;
   }

   json::Object wanted = language_settings(manifest.data());
   wanted.set(key, value);

   if (std::optional<std::string> problem = problem_with(table_texts(manifest, open), wanted))
   {
      throw DocumentError(*problem);
   }

   manifest.edit_data().set(key, value);
}

std::vector<FontFile> fonts(const Document& manifest)
{
   json::Object merged = manifest.data();

   try
   {
      merged = expanded(manifest).manifest;
   }
   catch (const DocumentError&)
   {
      // The Manifest tab tells what is wrong; the manifest's own fonts are known without the others.
   }

   std::vector<FontFile> found;
   Paths seen;

   auto add = [&](const std::string& label, const std::filesystem::path& file)
   {
      if (std::filesystem::path path = real_path(file); seen.insert(path).second)
      {
         found.push_back({label, path});
      }
   };

   for (const json::Object* asset : asset_list::assets(merged, "font"))
   {
      if (const std::string* file = asset->text("font"))
      {
         add(json::words(asset->get("key")), folder_of(manifest) / *file);
      }
   }

   for (const TableFile& table : tables(manifest))
   {
      std::optional<json::Object> data = read(table.path);
      const json::Object* named = data ? data->child("fonts") : nullptr;

      for (const auto& [name, file] : named != nullptr ? *named : json::Object())
      {
         add(message("table font ", name), table.path.parent_path() / json::words(file));
      }
   }

   return found;
}

} // namespace jasper::asset_tables
