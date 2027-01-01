/// @file
/// See style_texts.h.
#include "asset_panels/style_texts.h"

#include <algorithm>

#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr std::string_view kTextPrefix = "text:";

} // namespace

StyleTexts::StyleTexts(AssetSession& session) : session_(session)
{
   try
   {
      tables_ = asset_tables::table_set(session.manifest());
   }
   catch (const StudioError&)
   {
      // The Manifest tab names what cannot be read.
   }

   for (const asset_tables::FontFile& font : asset_tables::fonts(session.manifest()))
   {
      fonts_.emplace(font.label, font.path);
   }
}

const std::vector<asset_tables::TableFile>& StyleTexts::tables() const
{
   return tables_;
}

std::string StyleTexts::name_of(const asset_tables::TableFile& table)
{
   return table.language.empty() ? table.label : message(table.label, " [", table.language, "]");
}

const json::Object* StyleTexts::texts_of(const std::filesystem::path& path) const
{
   try
   {
      return path.empty() ? nullptr : session_.table(path)->data().child("texts");
   }
   catch (const StudioError&)
   {
      return nullptr;
   }
}

std::vector<std::string> StyleTexts::keys(const std::filesystem::path& path) const
{
   const json::Object* texts = texts_of(path);
   return texts != nullptr ? texts->keys() : std::vector<std::string>();
}

std::optional<std::string> StyleTexts::find(
   const std::string& key, const std::function<bool(const asset_tables::TableFile&)>& is_first) const
{
   std::vector<asset_tables::TableFile> asked = tables_;
   std::ranges::stable_partition(asked, is_first);

   for (const asset_tables::TableFile& table : asked)
   {
      const json::Object* texts = texts_of(table.path);

      if (const json::Value* found = texts != nullptr ? texts->find(key) : nullptr)
      {
         const json::Object* entry = found->object();
         return entry != nullptr ? entry->text_or("text", "") : json::words(*found);
      }
   }

   return {};
}

CodePage::Codes StyleTexts::option(const std::string& line) const
{
   std::optional<std::string> found;

   if (line.starts_with(kTextPrefix))
   {
      std::string table = split_once(line.substr(kTextPrefix.size()), '.').first;
      found = find(line, [&](const asset_tables::TableFile& file) { return file.path.stem() == table; });
   }

   return session_.writing().encode(found.value_or(line), "menu option");
}

StyleTexts::Font StyleTexts::font(const std::string& key) const
{
   auto found = fonts_.find(key);

   if (found == fonts_.end())
   {
      return {};
   }

   try
   {
      return {.font = session_.writing().font(found->second)};
   }
   catch (const StudioError& e)
   {
      return {.problem = e.what()};
   }
}

} // namespace jasper
