/// @file
/// See code_page_edits.h.
#include "project/code_page_edits.h"

#include <algorithm>

#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"

namespace jasper::code_page_edits
{

namespace
{

/// The project's section, and its keys.
constexpr const char* kText = "text";
constexpr const char* kLanguage = "language";
constexpr const char* kPages = "code_pages";
constexpr const char* kFonts = "fonts";

/// Where a page the game gets goes.
constexpr const char* kPageFolder = "data/text/";
constexpr const char* kPageSuffix = ".codepage.json";

std::filesystem::path game_folder(const std::filesystem::path& manifest)
{
   return manifest.parent_path().parent_path();
}

const json::Object& text_section(const json::Object& project, const std::filesystem::path& manifest)
{
   static const json::Object kNone;
   const json::Value* section = project.find(kText);

   if (section == nullptr || section->is_null())
   {
      return kNone;
   }

   if (section->object() == nullptr)
   {
      throw DocumentError(message(manifest.filename().string(), ": \"text\" must be an object"));
   }

   return *section->object();
}

std::string composed(const std::string& text)
{
   return text_of(composed_form(code_points(text)));
}

/// The code a page writes, as a number or a text; -1 when it is none.
int64_t code_of(const json::Value& value)
{
   return value.text() != nullptr ? written_number(*value.text()).value_or(-1) : value.whole().value_or(-1);
}

/// Takes a code out of a page: its own entry, or its place in a range, which becomes two.
/// @return whether it had a character
bool take_out(json::Object& page, int code)
{
   json::Object* single = page.edit_child("map");

   for (const std::string& key : single != nullptr ? single->keys() : std::vector<std::string>())
   {
      if (written_number(key) == code)
      {
         return single->remove(key);
      }
   }

   json::Array* ranges = page.edit_array("ranges");

   for (size_t i = 0; ranges != nullptr && i < ranges->size(); i++)
   {
      const json::Object* range = (*ranges)[i].object();
      const std::string* listed = range != nullptr ? range->text("chars") : nullptr;
      int64_t first = range != nullptr ? code_of(range->get("first")) : -1;

      if (listed == nullptr || first < 0)
      {
         continue;
      }

      CodePoints points = code_points(*listed);

      if (code < first || code >= first + static_cast<int64_t>(points.size()))
      {
         continue;
      }

      auto place = points.begin() + (code - first);
      std::vector<json::Value> parts;

      auto add = [&](int64_t start, const CodePoints& characters)
      {
         if (!characters.empty())
         {
            parts.push_back(json::Object({{"first", CodePage::code_name(static_cast<int>(start))},
                                          {"chars", text_of(characters)}}));
         }
      };

      add(first, CodePoints(points.begin(), place));
      add(code + 1, CodePoints(place + 1, points.end()));
      std::vector<json::Value>& all = ranges->edit_all();
      auto at = all.erase(all.begin() + static_cast<ptrdiff_t>(i));
      all.insert(at, parts.begin(), parts.end());
      return true;
   }

   return false;
}

} // namespace

std::string language(const json::Object& project)
{
   const json::Object* section = project.child(kText);
   return section != nullptr ? section->text_or(kLanguage, "") : "";
}

std::optional<std::filesystem::path> page_file(const json::Object& project, const std::filesystem::path& manifest)
{
   const json::Object& section = text_section(project, manifest);
   std::string wanted = section.text_or(kLanguage, "");

   if (wanted.empty())
   {
      return std::nullopt;
   }

   const json::Object* pages = section.child(kPages);
   std::string relative = pages != nullptr ? pages->text_or(wanted, "") : "";

   if (relative.empty())
   {
      throw DocumentError(message(manifest.filename().string(),
                                  ": text.code_pages names no code page for the language ", json::repr(wanted)));
   }

   return full_path(game_folder(manifest) / relative);
}

std::vector<std::filesystem::path> font_files(const json::Object& project, const std::filesystem::path& manifest,
                                              const std::filesystem::path& engine)
{
   const json::Object& section = text_section(project, manifest);
   const json::Object* fonts = section.child(kFonts);
   json::Value given = fonts != nullptr ? fonts->get(section.text_or(kLanguage, "")) : json::Value();
   std::vector<std::string> names = given.array() != nullptr ? given.array()->texts() : std::vector<std::string>();

   if (given.text() != nullptr)
   {
      names = {*given.text()};
   }

   if (names.empty())
   {
      return {engine / kEngineFont};
   }

   std::vector<std::filesystem::path> files;
   std::ranges::transform(names, std::back_inserter(files), [&](const std::string& name)
   {
      return full_path(game_folder(manifest) / name);
   });
   return files;
}

FontSheet font(const std::vector<std::filesystem::path>& files)
{
   FontSheet font;

   for (const std::filesystem::path& file : files)
   {
      font.fill_up(FontSheet::read(file));
   }

   return font;
}

std::string font_problem(const std::vector<std::filesystem::path>& files, const CodePage& page)
{
   try
   {
      FontSheet font;

      for (const std::filesystem::path& file : files)
      {
         font.merge(FontSheet::read(file), file);
      }

      font.check(page);
      return "";
   }
   catch (const StudioError& e)
   {
      return e.what();
   }
}

CodePage check(const json::Object& page)
{
   try
   {
      return CodePage(page, page.contains("id") ? json::words(page.get("id")) : "code page");
   }
   catch (const ManifestError& e)
   {
      throw DocumentError(e.what());
   }
}

void set_code(json::Object& page, int code, const std::string& character)
{
   take_out(page, code);
   page.child_or_new("map").set(CodePage::code_name(code), composed(character));

   // The entries stand in the order of their codes.
   std::vector<json::Object::Entry> entries(page.child("map")->begin(), page.child("map")->end());
   std::ranges::stable_sort(entries, {}, [](const json::Object::Entry& entry)
   {
      return written_number(entry.first).value_or(0);
   });
   json::Object sorted;

   for (const auto& [key, value] : entries)
   {
      sorted.set(key, value);
   }

   page.set("map", sorted);
   check(page);
}

void unset_code(json::Object& page, int code)
{
   if (!take_out(page, code))
   {
      throw DocumentError(message("code ", CodePage::code_name(code), " has no character"));
   }

   check(page);
}

void set_alias(json::Object& page, const std::string& text, const std::string& target)
{
   page.child_or_new("aliases").set(composed(text), composed(target));
   check(page);
}

void remove_alias(json::Object& page, const std::string& text)
{
   std::string source = composed(text);
   json::Object* aliases = page.edit_child("aliases");

   if (aliases == nullptr || !aliases->remove(source))
   {
      throw DocumentError(message(json::repr(source), " has no alias"));
   }

   check(page);
}

void import_page(json::Object& project, const std::filesystem::path& manifest, const std::filesystem::path& source)
{
   json::Object page = json::load(source);
   std::string wanted = check(page).id();

   if (project.contains(kText) && project.child(kText) == nullptr)
   {
      throw DocumentError("the project's \"text\" must be an object");
   }

   json::Object& section = project.child_or_new(kText);
   json::Object& pages = section.child_or_new(kPages);

   if (pages.contains(wanted))
   {
      throw DocumentError(message("the project already has a code page for ", json::repr(wanted), " (",
                                  json::words(pages.get(wanted)), "); name its language to use it"));
   }

   std::string relative = kPageFolder + wanted + kPageSuffix;
   json::save(game_folder(manifest) / relative, page);
   pages.set(wanted, relative);
   section.set(kLanguage, wanted);
}

} // namespace jasper::code_page_edits
