/// @file
/// See asset_expansion.h.
#include "compilers/assets/asset_expansion.h"

#include <algorithm>
#include <functional>
#include <set>

#include "compilers/manifests.h"
#include "files.h"
#include "json/json_text.h"

namespace jasper::asset_expansion
{

namespace
{

constexpr const char* kIncludes = "includes";
constexpr const char* kTextTables = "text_tables";

const manifests::Keys kTopKeys = {"schema", "id", "palettes", "assets", kIncludes, kTextTables, "language",
                                  "fallback_language"};

const manifests::Keys kTableKeys = {"schema", "language", "box", "fonts", "texts", "editor"};
const manifests::Keys kBoxKeys = {"font", "width", "lines"};

using ChangePath = std::function<std::string(const std::string&)>;

/// A language's name, or nothing for none.
std::optional<std::string> name_of(const json::Value& value)
{
   return value.is_null()      ? std::nullopt
          : value.is_truthy() ? std::optional<std::string>(json::words(value))
                              : std::optional<std::string>("");
}

/// The key, besides "image", under which a kind of asset names a file; empty for none.
std::string file_key(const json::Object& node)
{
   std::string kind = node.text_or("kind", "");

   if (kind == "tiles" || kind == "tilemap")
   {
      return "data";
   }

   // A text box's font is another asset's key.
   return kind == "text_box" ? "" : "font";
}

/// A copy of an asset (or a part of one) with its files' paths changed.
json::Value map_paths(const json::Value& value, const ChangePath& change)
{
   if (value.array() != nullptr)
   {
      json::Array changed;

      for (const json::Value& entry : *value.array())
      {
         changed.add(map_paths(entry, change));
      }

      return changed;
   }

   if (value.object() == nullptr)
   {
      return value;
   }

   std::string other = file_key(*value.object());
   json::Object changed;

   for (const auto& [key, entry] : *value.object())
   {
      bool is_path = entry.text() != nullptr && (key == "image" || (!other.empty() && key == other));
      changed.set(key, is_path ? json::Value(change(*entry.text())) : map_paths(entry, change));
   }

   return changed;
}

std::string relative_again(const std::string& path, const std::filesystem::path& folder)
{
   if (!manifests::is_absolute(path))
   {
      return path;
   }

   std::string relative = relative_path(path, folder);
   return relative.empty() ? path : relative;
}

std::vector<std::string> paths_of(const json::Object& manifest, const char* key)
{
   const json::Value& value = manifest.get(key);

   if (!value.is_truthy())
   {
      return {};
   }

   if (value.array() == nullptr)
   {
      throw ManifestError(message("manifest: ", key, " must be a list"));
   }

   std::vector<std::string> paths;

   for (const json::Value& entry : *value.array())
   {
      paths.push_back(json::words(entry));
   }

   return paths;
}

/// Reads a manifest and the ones it includes, each once.
class Expander
{
public:
   struct Part
   {
      json::Object manifest;
      std::vector<json::Value> included;   ///< The assets of the manifests included, their paths whole.
      std::vector<TableText> texts;
   };

   explicit Expander(FilesRead* files) : files_(files)
   {
   }

   Part expand(const json::Value& given, const std::filesystem::path& folder)
   {
      Part part;
      part.manifest = manifests::check_keys(manifests::strip(given), kTopKeys, "manifest");
      json::Value palettes = part.manifest.get("palettes", json::Object());

      if (palettes.object() == nullptr)
      {
         throw ManifestError("manifest: palettes is an object of name -> colors");
      }

      for (const std::string& relative : paths_of(part.manifest, kIncludes))
      {
         include(relative, folder, part, *palettes.edit_object());
      }

      for (const std::string& relative : paths_of(part.manifest, kTextTables))
      {
         std::vector<TableText> texts = load_table(full_path(folder / relative), files_);
         part.texts.insert(part.texts.end(), texts.begin(), texts.end());
      }

      json::Array assets = asset_input::entries(part.manifest.get("assets", json::Array()),
                                                "manifest: assets must be a list");
      part.manifest.remove(kIncludes);
      part.manifest.remove(kTextTables);
      part.manifest.set("palettes", std::move(palettes));
      part.manifest.set("assets", std::move(assets));
      return part;
   }

private:
   void include(const std::string& relative, const std::filesystem::path& folder, Part& part, json::Object& palettes)
   {
      std::filesystem::path path = full_path(folder / relative);

      if (!seen_.insert(path).second)
      {
         throw ManifestError(message("includes: ", relative, " is included twice (or includes itself)"));
      }

      json::Value content = asset_input::read_json(path, message(kIncludes, ": cannot read ", relative));

      if (files_ != nullptr)
      {
         files_->insert(path);
      }

      std::filesystem::path inner = path.parent_path();
      Part more = expand(content, inner);

      for (const auto& [name, palette] : *more.manifest.child("palettes"))
      {
         if (palettes.contains(name))
         {
            throw ManifestError(message("includes: ", relative, ": palette ", json::repr(name), " is defined twice"));
         }

         palettes.set(name, palette);
      }

      // Its own paths count from its folder; the deeper ones are whole already.
      for (const json::Value& asset : *more.manifest.array("assets"))
      {
         part.included.push_back(map_paths(asset, [&](const std::string& text)
         {
            return full_path(inner / text).string();
         }));
      }

      part.included.insert(part.included.end(), more.included.begin(), more.included.end());
      part.texts.insert(part.texts.end(), more.texts.begin(), more.texts.end());
   }

   FilesRead* files_;
   std::set<std::filesystem::path> seen_;
};

/// One text of a table.
TableText read_text(const std::string& key, const json::Value& value, const std::shared_ptr<const TextTable>& table)
{
   std::string at = message(table->file, ": ", key);
   const json::Object* settings = value.object();
   const std::string* text = settings != nullptr ? settings->text("text") : value.text();

   if (text == nullptr)
   {
      throw ManifestError(at + ": a text or {\"text\": ...}");
   }

   json::Value wrap = settings != nullptr ? settings->get("wrap", kWrapAuto) : json::Value(kWrapAuto);

   if (!wrap.is(kWrapOriginal) && !wrap.is(kWrapAuto))
   {
      throw ManifestError(message(at, ": wrap is one of ", kWrapOriginal, ", ", kWrapAuto));
   }

   json::Value font = settings != nullptr && settings->contains("font") ? settings->get("font")
                      : table->box                                      ? table->box->get("font")
                                                                        : json::Value();

   if (!font.is_null() && (font.text() == nullptr || !table->fonts.contains(*font.text())))
   {
      throw ManifestError(message(at, ": font ", json::repr(font), " is not one of the table's fonts"));
   }

   return {key, *text, wrap.is(kWrapAuto),
           font.text() != nullptr ? std::optional<std::string>(*font.text()) : std::nullopt, table};
}

} // namespace

Expanded expand(const json::Object& manifest, const std::filesystem::path& folder, FilesRead* files)
{
   Expander::Part part = Expander(files).expand(manifest, folder);
   json::Array* assets = part.manifest.edit_array("assets");

   for (const json::Value& asset : part.included)
   {
      assets->add(map_paths(asset, [&](const std::string& path) { return relative_again(path, folder); }));
   }

   return {std::move(part.manifest), std::move(part.texts)};
}

std::vector<TableText> select(const std::vector<TableText>& texts, const json::Object& manifest,
                              const std::string& language)
{
   std::set<std::string> languages;

   for (const TableText& text : texts)
   {
      if (text.table->language)
      {
         languages.insert(*text.table->language);
      }
   }

   std::string known = join({languages.begin(), languages.end()}, ", ");
   std::optional<std::string> chosen = language.empty() ? name_of(manifest.get("language")) : language;

   if (!chosen && languages.size() > 1)
   {
      throw ManifestError(message("text_tables of several languages (", known, "): name the build's language (the ",
                                  "manifest's \"language\" or --language)"));
   }

   if (!chosen || chosen->empty())
   {
      chosen = languages.empty() ? std::nullopt : std::optional<std::string>(*languages.begin());
   }

   if (chosen && !languages.empty() && !languages.contains(*chosen))
   {
      throw ManifestError(message("no text table is in language ", json::repr(*chosen), " (", known, ")"));
   }

   std::vector<TableText> kept;
   std::set<std::string> have;

   for (const TableText& text : texts)
   {
      if (!text.table->language || text.table->language == chosen)
      {
         kept.push_back(text);
         have.insert(text.key);
      }
   }

   std::optional<std::string> fallback = name_of(manifest.get("fallback_language"));

   if (!fallback || fallback == chosen)
   {
      return kept;
   }

   if (!languages.contains(*fallback))
   {
      throw ManifestError(message("fallback_language ", json::repr(*fallback), " names no text table's language"));
   }

   std::copy_if(texts.begin(), texts.end(), std::back_inserter(kept), [&](const TableText& text)
   {
      return text.table->language == fallback && !have.contains(text.key);
   });

   return kept;
}

std::vector<TableText> load_table(const std::filesystem::path& path, FilesRead* files)
{
   json::Value content = asset_input::read_json(path, message(kTextTables, ": cannot read ", path.filename().string()));

   if (files != nullptr)
   {
      files->insert(path);
   }

   return table_texts(content, path);
}

std::vector<TableText> table_texts(const json::Value& content, const std::filesystem::path& path)
{
   std::string where = path.filename().string();

   if (content.object() == nullptr || !content.object()->get("schema").is(kTableSchema))
   {
      throw ManifestError(message(where, ": schema must be '", kTableSchema, "'"));
   }

   const json::Object& data = manifests::check_keys(content, kTableKeys, where);
   auto table = std::make_shared<TextTable>();
   table->file = where;
   table->language = name_of(data.get("language"));

   if (!data.get("box").is_null())
   {
      if (data.child("box") == nullptr)
      {
         throw ManifestError(where + ": box is {\"font\", \"width\", \"lines\"}");
      }

      table->box = manifests::check_keys(data.get("box"), kBoxKeys, where + ": box");
   }

   if (const json::Object* fonts = data.child("fonts"))
   {
      for (const auto& [name, file] : *fonts)
      {
         table->fonts[name] = full_path(path.parent_path() / json::words(file));
      }
   }

   if (data.child("texts") == nullptr)
   {
      throw ManifestError(where + ": texts is an object of key -> text");
   }

   std::vector<TableText> texts;

   for (const auto& [key, value] : *data.child("texts"))
   {
      texts.push_back(read_text(key, value, table));
   }

   return texts;
}

} // namespace jasper::asset_expansion
