/// @file
/// See game_writing.h.
#include "assets/texts/game_writing.h"

#include <algorithm>
#include <functional>
#include <vector>

#include "assets/fonts/font_edits.h"
#include "compilers/assets/asset_compiler.h"
#include "compilers/assets/font_compiler.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "pages/engine_folder.h"
#include "pages/project_manifest.h"
#include "project/code_page_edits.h"
#include "text.h"

namespace jasper
{

namespace
{

using Paths = std::vector<std::filesystem::path>;

constexpr const char* kPageSuffix = ".codepage.json";
constexpr const char* kScriptsFile = "scripts.json";

/// How many folders above a table its asset manifest is looked for, and how many below one the scripts are.
constexpr size_t kOwnerLevels = 3;

/// How many folders above an asset manifest its scripts manifest and code page are looked for.
constexpr size_t kNearLevels = 2;

/// The folders a file is in, the nearest first.
Paths folders_above(const std::filesystem::path& file, size_t count)
{
   Paths found;

   for (std::filesystem::path folder = real_path(file).parent_path(); found.size() < count;
        folder = folder.parent_path())
   {
      found.push_back(folder);

      if (!folder.has_relative_path())
      {
         break;
      }
   }

   return found;
}

/// What a folder holds, sorted.
Paths entries_of(const std::filesystem::path& folder,
                 const std::function<bool(const std::filesystem::path&)>& is_wanted)
{
   Paths found;
   std::error_code unreadable;

   for (const auto& entry : std::filesystem::directory_iterator(folder, unreadable))
   {
      if (is_wanted(entry.path()))
      {
         found.push_back(entry.path());
      }
   }

   std::ranges::sort(found);
   return found;
}

Paths files_ending(const std::filesystem::path& folder, const std::string& ending)
{
   return entries_of(folder, [&](const std::filesystem::path& path)
   {
      return path.filename().string().ends_with(ending);
   });
}

Paths folders_in(const std::filesystem::path& folder)
{
   return entries_of(folder, [](const std::filesystem::path& path)
   {
      std::error_code unreadable;
      return std::filesystem::is_directory(path, unreadable);
   });
}

std::optional<json::Object> read(const std::filesystem::path& file)
{
   try
   {
      return json::load(file);
   }
   catch (const StudioError&)
   {
      return std::nullopt;
   }
}

/// The only code page beside a manifest outside a project, or nothing.
std::optional<std::filesystem::path> page_beside(const std::filesystem::path& file)
{
   for (const std::filesystem::path& folder : folders_above(file, kNearLevels))
   {
      if (Paths found = files_ending(folder, kPageSuffix); found.size() == 1)
      {
         return found.front();
      }
   }

   return std::nullopt;
}

CodePage page_of(const std::filesystem::path& file, const std::filesystem::path& engine)
{
   if (std::optional<std::filesystem::path> project = project_manifest::find(file))
   {
      std::optional<CodePage> page = project_manifest::code_page(json::load(*project), *project);
      return page ? *page : engine_folder::default_page(engine);
   }

   if (std::optional<std::filesystem::path> beside = page_beside(file))
   {
      return CodePage(json::load(*beside), beside->filename().string());
   }

   return engine_folder::default_page(engine);
}

/// The asset manifest that lists a text table or font, the file itself when it is one, or nothing.
std::optional<std::filesystem::path> owner_of(const std::filesystem::path& file)
{
   std::filesystem::path full = real_path(file);

   for (const std::filesystem::path& folder : folders_above(full, kOwnerLevels))
   {
      for (const std::filesystem::path& candidate : files_ending(folder, ".json"))
      {
         std::optional<json::Object> data = read(candidate);

         if (!data || !data->get("schema").is(assets::kSchema))
         {
            continue;
         }

         std::vector<std::string> listed = data->texts(asset_tables::kTables);

         for (const json::Object* asset : data->objects("assets"))
         {
            if (const std::string* font = asset->text("font"); font != nullptr && asset->get("kind").is("font"))
            {
               listed.push_back(*font);
            }
         }

         if (real_path(candidate) == full || std::ranges::any_of(listed, [&](const std::string& relative)
         {
            return real_path(candidate.parent_path() / relative) == full;
         }))
         {
            return real_path(candidate);
         }
      }
   }

   return std::nullopt;
}

/// The scripts manifests in a folder and up to two folders below it, the nearest first.
Paths scripts_below(const std::filesystem::path& folder)
{
   Paths found;
   Paths level = {folder};

   for (size_t depth = 0; depth < kOwnerLevels; depth++)
   {
      Paths next;

      for (const std::filesystem::path& place : level)
      {
         if (is_there(place / kScriptsFile))
         {
            found.push_back(place / kScriptsFile);
         }

         Paths inner = folders_in(place);
         next.insert(next.end(), inner.begin(), inner.end());
      }

      level = std::move(next);
   }

   return found;
}

/// The scripts manifest of the game: the project's, or one near that names the asset manifest.
std::optional<std::filesystem::path> scripts_of(const std::filesystem::path& manifest)
{
   std::filesystem::path full = real_path(manifest);

   if (std::optional<std::filesystem::path> named = project_manifest::file_of_game(full, "scripts");
       named && is_there(*named))
   {
      return named;
   }

   for (const std::filesystem::path& folder : folders_above(full, kNearLevels))
   {
      for (const std::filesystem::path& file : scripts_below(folder))
      {
         std::optional<json::Object> data = read(file);
         const std::string* relative = data ? data->text("assets") : nullptr;

         if (relative != nullptr && real_path(file.parent_path() / *relative) == full)
         {
            return file;
         }
      }
   }

   return std::nullopt;
}

} // namespace

GameWriting::GameWriting(table_texts::Writing writing, std::optional<std::filesystem::path> scripts) :
   writing_(std::move(writing)), scripts_(std::move(scripts))
{
}

GameWriting GameWriting::of_file(const std::filesystem::path& file, const std::filesystem::path& engine)
{
   table_texts::Writing writing;
   std::optional<std::filesystem::path> scripts;

   try
   {
      writing.page = std::make_shared<const CodePage>(page_of(file, engine));
      scripts = scripts_of(owner_of(file).value_or(file));
   }
   catch (const StudioError& e)
   {
      throw DocumentError(e.what());
   }

   try
   {
      if (scripts)
      {
         writing.field = FieldText::load(*scripts, writing.page);
      }
   }
   catch (const StudioError& e)
   {
      throw DocumentError(message(scripts->filename().string(), ": ", e.what()));
   }

   return GameWriting(std::move(writing), std::move(scripts));
}

const table_texts::Writing& GameWriting::settings() const
{
   return writing_;
}

const CodePage& GameWriting::page() const
{
   return *writing_.page;
}

const std::shared_ptr<const CodePage>& GameWriting::shared_page() const
{
   return writing_.page;
}

const FieldText* GameWriting::field() const
{
   return writing_.field ? &*writing_.field : nullptr;
}

const std::optional<std::filesystem::path>& GameWriting::scripts() const
{
   return scripts_;
}

void GameWriting::set_open_fonts(const asset_tables::OpenTables* fonts)
{
   open_fonts_ = fonts;
}

std::shared_ptr<const CompiledFont> GameWriting::font(const std::filesystem::path& path) const
{
   std::filesystem::path full = real_path(path);

   if (open_fonts_ != nullptr)
   {
      if (auto open = open_fonts_->find(full); open != open_fonts_->end())
      {
         return std::make_shared<const CompiledFont>(font_edits::compile(*open->second, page()));
      }
   }

   std::shared_ptr<const CompiledFont>& font = compiled_[full];

   if (font == nullptr)
   {
      try
      {
         font = std::make_shared<const CompiledFont>(fonts::compile(full, page()));
      }
      catch (const StudioError& e)
      {
         throw DocumentError(e.what());
      }
   }

   return font;
}

CodePage::Codes GameWriting::encode(const std::string& text, const std::string& where) const
{
   try
   {
      return table_texts::encode(text, where, writing_);
   }
   catch (const ManifestError& e)
   {
      throw DocumentError(e.what());
   }
}

text_picture::StandIns GameWriting::stand_ins() const
{
   text_picture::StandIns found;

   if (field() == nullptr)
   {
      return found;
   }

   for (const auto& [name, argument] : field()->placeholders)
   {
      auto term = field()->term_codes.find(argument);
      found[argument] = term != field()->term_codes.end() ? term->second : text_picture::stand_in(name, page());
   }

   return found;
}

PageFont page_font_of(const std::filesystem::path& file, const std::filesystem::path& engine)
{
   auto read_glyphs = [](const CodePage& page, const Paths& files)
   {
      return code_page_edits::font(files).cells(page);
   };

   try
   {
      if (std::optional<std::filesystem::path> project = project_manifest::find(file))
      {
         json::Object data = json::load(*project);
         std::optional<CodePage> named = project_manifest::code_page(data, *project);
         auto page = std::make_shared<const CodePage>(named ? *named : engine_folder::default_page(engine));
         return {page, read_glyphs(*page, code_page_edits::font_files(data, *project, engine))};
      }
   }
   catch (const StudioError&)
   {
      // The Project page tells what is wrong with it; the engine's font shows most texts as well.
   }

   auto page = std::make_shared<const CodePage>(engine_folder::default_page(engine));

   try
   {
      return {page, read_glyphs(*page, {engine / code_page_edits::kEngineFont})};
   }
   catch (const StudioError&)
   {
      return {page, {}};
   }
}

} // namespace jasper
