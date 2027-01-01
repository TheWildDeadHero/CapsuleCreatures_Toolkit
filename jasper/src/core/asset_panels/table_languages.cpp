/// @file
/// See table_languages.h.
#include "asset_panels/table_languages.h"

#include <algorithm>
#include <set>

#include "assets/tables/text_tables.h"
#include "errors.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr float kKeyWidth = 24;
constexpr float kTextWidth = 40;

/// Keys named for each language that lacks some.
constexpr size_t kKeysNamed = 8;

} // namespace

TableLanguages::TableLanguages(std::function<void()> changed, std::function<void(const std::string&)> choose) :
   changed_(std::move(changed)), choose_(std::move(choose))
{
}

void TableLanguages::read(AssetSession& session, const std::vector<asset_tables::TableFile>& tables,
                          const asset_tables::TableFile& shown)
{
   std::set<std::string> named;
   std::vector<std::filesystem::path> order;
   documents_.clear();

   for (const asset_tables::TableFile& table : tables)
   {
      if (!table.language.empty())
      {
         named.insert(table.language);
      }
   }

   for (const asset_tables::TableFile& table : named.size() > 1 ? tables : std::vector<asset_tables::TableFile>())
   {
      try
      {
         documents_[table.path] = session.table(table.path);
         order.push_back(table.path);
      }
      catch (const StudioError&)
      {
         // The Manifest tab names a table that cannot be read.
      }
   }

   if (documents_.empty())
   {
      documents_[shown.path] = session.table(shown.path);
      order.push_back(shown.path);
   }

   std::set<std::string> languages;

   for (const auto& [path, document] : documents_)
   {
      languages.insert(asset_tables::language_of(document->data()));
   }

   if (languages.size() > 1)
   {
      languages.erase("");
   }

   languages_ = {languages.begin(), languages.end()};
   matrix_ = asset_tables::key_matrix(documents_, order);
   places_ = {matrix_.begin(), matrix_.end()};
   build_ = asset_tables::build_language(session.manifest(), session.tables());
   fallback_ = asset_tables::language_setting(session.manifest(), asset_tables::kFallback);
}

std::string TableLanguages::text_of(const std::filesystem::path& path, const std::string& key) const
{
   const json::Object* texts = documents_.at(path)->data().child("texts");
   const json::Value* entry = texts != nullptr ? texts->find(key) : nullptr;
   const json::Object* whole = entry != nullptr ? entry->object() : nullptr;
   const std::string* text = whole != nullptr ? whole->text("text") : entry != nullptr ? entry->text() : nullptr;
   return text != nullptr ? join(split(*text, '\n'), "\\n") : "";
}

TableNode::Cell TableLanguages::cell(const std::string& key, const std::string& language) const
{
   const std::map<std::string, std::filesystem::path>& places = places_.at(key);

   for (const std::string& wanted : {language, std::string()})
   {
      if (auto place = places.find(wanted); place != places.end())
      {
         return {text_of(place->second, key)};
      }
   }

   if (auto other = places.find(fallback_); !fallback_.empty() && fallback_ != language && other != places.end())
   {
      return {message("(", fallback_, ") ", text_of(other->second, key)), TextStyle::Muted};
   }

   return {"(missing)", TextStyle::Error};
}

Node TableLanguages::view(AssetSession& session, const Shown& shown)
{
   TableNode table = {};
   table.columns.push_back({.title = "Key", .width = kKeyWidth});

   for (const std::string& language : languages_)
   {
      bool is_built = !language.empty() && language == build_;
      table.columns.push_back({.title = is_built ? message(language, " (build)") : language, .width = kTextWidth});
   }

   std::vector<std::string> keys;

   for (const text_tables::Row& row : text_tables::rows(*documents_.at(shown.file.path)))
   {
      const std::map<std::string, std::filesystem::path>& places = places_.at(row.key);
      bool is_complete = places.contains("") || std::ranges::all_of(languages_, [&](const std::string& language)
      {
         return places.contains(language);
      });

      if (only_missing_ && is_complete)
      {
         continue;
      }

      keys.push_back(row.key);
      std::vector<TableNode::Cell>& cells = table.rows.emplace_back();
      cells.push_back({row.key});
      std::ranges::transform(languages_, std::back_inserter(cells),
                             [&](const std::string& language) { return cell(row.key, language); });
   }

   table.selected = index_of(keys, shown.key);
   table.select = [this, keys](int row)
   {
      if (row >= 0)
      {
         choose_(keys.at(static_cast<size_t>(row)));
      }
   };

   return nodes::column({
      nodes::row({
         shown.language,
         nodes::check("Missing only", only_missing_, [this](bool is_on)
         {
            only_missing_ = is_on;
            changed_();
         }),
      }),
      Node{std::move(table)}.with({.key = kTable, .fills = true}),
      nodes::label(summary(session)).with({.key = "language summary"}),
   });
}

std::string TableLanguages::summary(AssetSession& session) const
{
   std::string named = join(languages_, ", ");
   std::string text = message("Languages: ", named.empty() ? "none" : named, "; a build takes ",
                              build_.empty() ? "no language" : build_,
                              fallback_.empty() ? "" : message(", fallback ", fallback_));

   if (std::optional<std::string> problem = asset_tables::language_problem(session.manifest(), session.tables()))
   {
      text += message("\nerror: ", *problem);
   }

   for (auto& [language, missing] : asset_tables::missing_translations(matrix_, documents_))
   {
      size_t filled = asset_tables::fallback_keys(matrix_, language, fallback_).size();
      size_t count = std::min(missing.size(), kKeysNamed);
      std::vector<std::string> first(missing.begin(), missing.begin() + static_cast<std::ptrdiff_t>(count));
      text += message("\n", language, " lacks ", missing.size(), " keys",
                      filled > 0 ? message(" (", filled, " from ", fallback_, ")") : "", ": ", join(first, ", "),
                      missing.size() > count ? "..." : "");
   }

   return text;
}

} // namespace jasper
