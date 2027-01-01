/// @file
/// See project_manifest.h.
#include "pages/project_manifest.h"

#include <array>

#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::project_manifest
{

namespace
{

/// Where a game's manifest is, from the game's folder.
constexpr const char* kPlace = "reference/project.json";

/// The data files a manifest may name.
constexpr std::array<std::string_view, 6> kFileKeys = {"maps", "assets", "scripts", "battle", "audio", "bestiary"};

/// How many folders above a world's own a game may be.
constexpr int kFoldersAbove = 3;

/// A data file a project manifest names, or nothing.
std::optional<std::filesystem::path> named_file(const std::filesystem::path& project, const std::string& key)
{
   try
   {
      Files named = files(json::load(project), project);
      auto found = named.find(key);
      return found != named.end() ? std::optional(found->second) : std::nullopt;
   }
   catch (const StudioError&)
   {
      // The Project page tells what is wrong with it.
      return std::nullopt;
   }
}

} // namespace

std::filesystem::path game_folder(const std::filesystem::path& manifest)
{
   return manifest.parent_path().parent_path();
}

std::optional<std::filesystem::path> find(const std::filesystem::path& file)
{
   std::filesystem::path full = full_path(file);

   for (std::filesystem::path folder = full.parent_path();; folder = folder.parent_path())
   {
      std::error_code ignored;

      if (std::filesystem::exists(folder / kPlace, ignored))
      {
         return folder / kPlace;
      }

      if (folder == folder.root_path())
      {
         return std::nullopt;
      }
   }
}

Files files(const json::Object& data, const std::filesystem::path& manifest)
{
   Files found;

   for (std::string_view key : kFileKeys)
   {
      if (data.get(key).is_null())
      {
         continue;
      }

      const std::string* relative = data.text(key);

      if (relative == nullptr || relative->empty())
      {
         throw DocumentError(message(manifest.filename().string(), ": ", json::repr(key),
                                     " must be a path relative to the game folder"));
      }

      found.emplace(key, full_path(game_folder(manifest) / *relative));
   }

   return found;
}

std::optional<std::filesystem::path> find_of_world(const std::filesystem::path& world)
{
   std::filesystem::path full = real_path(world);
   std::filesystem::path folder = full.parent_path();

   for (int above = 0; above <= kFoldersAbove; above++)
   {
      std::optional<std::filesystem::path> named =
         is_there(folder / kPlace) ? named_file(folder / kPlace, "maps") : std::nullopt;

      if (named && real_path(*named) == full)
      {
         return folder / kPlace;
      }

      folder = folder.parent_path();
   }

   return std::nullopt;
}

std::optional<std::filesystem::path> file_of_game(const std::filesystem::path& file, const std::string& key)
{
   std::optional<std::filesystem::path> project = find(file);
   return project ? named_file(*project, key) : std::nullopt;
}

std::optional<std::filesystem::path> file_beside_world(const std::filesystem::path& world, const std::string& key)
{
   std::optional<std::filesystem::path> project = find_of_world(world);
   return project ? named_file(*project, key) : std::nullopt;
}

std::optional<std::filesystem::path> sibling(const std::filesystem::path& file, const std::string& key,
                                             const std::string& wanted)
{
   std::optional<std::filesystem::path> known = file_of_game(file, key);

   if (!known || real_path(*known) != real_path(file))
   {
      return std::nullopt;
   }

   std::optional<std::filesystem::path> other = file_of_game(file, wanted);
   return other && is_there(*other) ? other : std::nullopt;
}

std::optional<CodePage> code_page(const json::Object& data, const std::filesystem::path& manifest)
{
   const json::Object* text = data.child("text");
   std::string language = text != nullptr ? text->text_or("language", "") : "";

   if (language.empty())
   {
      return std::nullopt;
   }

   const json::Object* pages = text->child("code_pages");
   std::filesystem::path relative = pages != nullptr ? pages->text_or(language, "") : "";

   if (relative.empty())
   {
      throw DocumentError(message(manifest.filename().string(),
                                  ": text.code_pages names no code page for the language ", json::repr(language)));
   }

   return CodePage(json::load(game_folder(manifest) / relative), relative.filename().string());
}

} // namespace jasper::project_manifest
