/// @file
/// See manifest_panel.h.
#include "asset_panels/manifest_panel.h"

#include <algorithm>

#include "assets/tables/asset_tables.h"
#include "compilers/assets/asset_compiler.h"
#include "errors.h"
#include "text.h"

namespace jasper
{

namespace
{

/// The choice of a language setting the manifest lacks.
constexpr const char* kNotSet = "(not set)";

/// Keys named for each language that lacks some.
constexpr size_t kMissingShown = 5;

} // namespace

ManifestPanel::ManifestPanel(AssetSession& session) : AssetPanel(session)
{
}

void ManifestPanel::documents_changed()
{
   for (const char* key : {asset_tables::kIncludes, asset_tables::kTables})
   {
      if (!contains(asset_tables::entries(manifest(), key), chosen_[key]))
      {
         chosen_[key].clear();
      }
   }

   reached_ = reached_tables();
}

Node ManifestPanel::view()
{
   return nodes::split(true, {
      file_list(asset_tables::kIncludes, "Includes (asset manifests)", "Add include").with({.fills = true}),
      file_list(asset_tables::kTables, "Text tables", "Add text table").with({.fills = true}),
      nodes::column({
         nodes::group("Languages", languages_view()),
         nodes::label(reached_).with({.key = "reached"}),
         nodes::button("Check", [this] { check(); })
            .with({.tip = "Compile the whole manifest with the engine's rules (tables, fonts, includes) and fit its "
                          "authored texts"}),
         nodes::label(result_, style_of(is_refused_)).with({.key = "result"}),
      }).with({.fills = true}),
   }).with({.fills = true});
}

Node ManifestPanel::file_list(const std::string& key, const std::string& heading, const std::string& added)
{
   std::vector<ListEntry> entries;
   const std::string& chosen = chosen_[key];
   bool is_chosen = !chosen.empty();

   for (const std::string& path : asset_tables::entries(manifest(), key))
   {
      entries.push_back({path, path});
   }

   auto move = [this, key](int step)
   {
      edit("Move", [&] { asset_tables::move_entry(manifest(), key, chosen_[key], step); });
   };

   return nodes::group(heading, nodes::column({
      nodes::list(std::move(entries), chosen, [this, key](const std::string& path)
      {
         chosen_[key] = path;
         refresh();
      }).with({.key = key, .fills = true}),
      nodes::row({
         nodes::button("Add...", [this, key, added]
         {
            open_file({added, {"json"}, session().folder()}, [this, key, added](const std::filesystem::path& file)
            {
               edit(added, [&] { asset_tables::add_entry(manifest(), key, file.string()); });
            });
         }).with({.key = "add " + key}),
         nodes::button("Remove", [this, key]
         {
            edit("Remove", [&] { asset_tables::remove_entry(manifest(), key, chosen_[key]); });
         }).with({.key = "remove " + key, .enabled = is_chosen}),
         nodes::button("Up", [move] { move(-1); }).with({.key = "up " + key, .enabled = is_chosen}),
         nodes::button("Down", [move] { move(1); }).with({.key = "down " + key, .enabled = is_chosen}),
      }),
   }).with({.fills = true}));
}

Node ManifestPanel::languages_view()
{
   std::vector<std::string> known;
   std::string verdict;
   bool is_error = false;

   try
   {
      known = asset_tables::languages(manifest(), session().tables());
      std::optional<std::string> problem = asset_tables::language_problem(manifest(), session().tables());
      std::string build = problem ? "" : asset_tables::build_language(manifest(), session().tables());
      is_error = problem.has_value();
      verdict = problem ? message("error: ", *problem)
                        : build.empty() ? "The tables name no language." : message("A build takes ", build, ".");
   }
   catch (const StudioError& e)
   {
      verdict = message("error: ", e.what());
      is_error = true;
   }

   return nodes::column({
      language_choice(asset_tables::kLanguage, "Build language", known,
                      "The language a build takes (the asset compiler's --language wins); a key it lacks takes the "
                      "fallback's text"),
      language_choice(asset_tables::kFallback, "Fallback language", known,
                      "A key the build language lacks takes this language's text"),
      nodes::label(verdict, style_of(is_error)).with({.key = "language verdict"}),
   });
}

Node ManifestPanel::language_choice(const std::string& key, const std::string& label,
                                    const std::vector<std::string>& known, const std::string& tip)
{
   std::string set = asset_tables::language_setting(manifest(), key);
   std::vector<std::string> names = {kNotSet};
   names.insert(names.end(), known.begin(), known.end());
   return nodes::choice(label, names, set.empty() ? kNotSet : set, [this, key, label](const std::string& name)
   {
      std::string value = name == kNotSet ? "" : name;
      edit(label, [&] { asset_tables::set_language(manifest(), key, value, session().tables()); });
   }).with({.tip = tip, .enabled = !known.empty()});
}

std::string ManifestPanel::reached_tables() const
{
   std::string text;

   try
   {
      std::vector<asset_tables::TableFile> tables = asset_tables::table_set(manifest());
      std::vector<std::filesystem::path> order;
      std::vector<std::pair<std::string, size_t>> languages;
      size_t listed = 0;

      for (const asset_tables::TableFile& table : tables)
      {
         auto known = std::ranges::find(languages, table.language, &std::pair<std::string, size_t>::first);
         known == languages.end() ? static_cast<void>(languages.emplace_back(table.language, 1))
                                  : static_cast<void>(known->second++);
         listed += table.is_listed ? 1 : 0;
         order.push_back(table.path);
      }

      std::vector<std::string> counts;
      std::ranges::transform(languages, std::back_inserter(counts), [](const auto& language)
      {
         return message(language.second, " ", language.first.empty() ? "?" : language.first);
      });
      text = message(listed, " tables listed, ", tables.size() - listed, " translations beside them: ",
                     counts.empty() ? "none" : join(counts, ", "));

      if (languages.size() <= 1)
      {
         return text;
      }

      asset_tables::OpenTables open;
      std::ranges::for_each(order, [&](const std::filesystem::path& path) { open[path] = session().table(path); });
      asset_tables::KeyMatrix matrix = asset_tables::key_matrix(open, order);
      std::string fallback = asset_tables::language_setting(manifest(), asset_tables::kFallback);

      for (auto& [language, keys] : asset_tables::missing_translations(matrix, open))
      {
         size_t filled = asset_tables::fallback_keys(matrix, language, fallback).size();
         std::string note = filled > 0 ? message(" (", filled, " from the fallback ", fallback, ")") : "";
         std::vector<std::string> shown(keys.begin(), keys.begin() +
                                        static_cast<std::ptrdiff_t>(std::min(keys.size(), kMissingShown)));
         text += message("\n", language, " lacks ", keys.size(), " keys", note, ", e.g. ", join(shown, ", "));
      }
   }
   catch (const StudioError& e)
   {
      text += message(text.empty() ? "" : "\n", e.what());
   }

   return text;
}

void ManifestPanel::check()
{
   try
   {
      assets::Options options = {.writing = session().writing().settings(),
                                 .unsaved = &manifest().pending_images()};
      CompiledAssets compiled = assets::compile(manifest().data(), session().folder(), options);
      const FitReport& fit = compiled.fit;
      is_refused_ = false;
      result_ = message("Compiles: ", compiled.entries.size(), " assets; ", fit.checked,
                        " authored texts checked against their box: ", fit.over, " lines wider (",
                        fit.with_placeholders, " lines with placeholders measured without them).");
   }
   catch (const StudioError& e)
   {
      is_refused_ = true;
      result_ = message("Does not compile: ", e.what());
   }

   refresh();
}

} // namespace jasper
