/// @file
/// See build_usage.h.
#include "project/build_usage.h"

#include <algorithm>
#include <set>

#include "files.h"
#include "json/json_text.h"
#include "project/linked_symbols.h"
#include "scripts/script_machine.h"
#include "text.h"

namespace jasper::build_usage
{

namespace
{

constexpr const char* kReportSchema = "capsule.usage-report/1";
constexpr const char* kManifestSchema = "capsule.exclude/1";

/// The reports' folder in a build folder, and what their names end with.
constexpr const char* kFolder = "usage";
constexpr const char* kSuggestionEnd = ".exclude.json";
constexpr const char* kFindingsEnd = ".exclude-check.txt";

/// The project's key that names the manifest.
constexpr const char* kExclude = "exclude";

/// @name Keys of the manifest
///@{
constexpr const char* kSchema = "schema";
constexpr const char* kGame = "game";
constexpr const char* kSource = "generated_from";
constexpr const char* kName = "name";
constexpr const char* kReason = "reason";
///@}

/// The reason of what the build did not suggest.
constexpr const char* kOwnReason = "chosen in the studio";

/// The modules a game can leave out.
const std::vector<std::string> kExcludable = {"combine", "growth", "monster", "seq", "storage"};

/// What the report counts script operations under, and their kind in the script machine's manifest.
constexpr const char* kScriptCategory = "script.op";
constexpr const char* kGeneric = "generic";

/// The engine's header that lists what effect programs can use, and how its entries are indented.
constexpr const char* kEffectHeader = "include/capsule/battle/effect.h";
constexpr std::string_view kEntryIndent = "   ";

/// The operations nearly every effect program needs.
const std::vector<std::string> kCoreOps = {"End", "Push8", "Push16", "Load", "Store", "Jmp", "Jz", "Get"};

bool is_letter_or_digit(char c)
{
   return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9');
}

/// "EncounterMethod" as "encounter_method".
std::string with_underscores(const std::string& name)
{
   std::string found;

   for (char c : name)
   {
      bool is_start = c >= 'A' && c <= 'Z';
      found += is_start && !found.empty() ? "_" : "";
      found += is_start ? static_cast<char>(c - 'A' + 'a') : c;
   }

   return found;
}

/// The keys and lists a manifest may have.
std::vector<std::string> manifest_lists()
{
   std::vector<std::string> lists = {kModules, kScriptOps};
   std::ranges::transform(kEffectLists, std::back_inserter(lists), &EffectList::key);
   return lists;
}

bool is_item(const json::Value& value)
{
   const json::Object* item = value.object();
   return item != nullptr && item->text(kName) != nullptr && std::ranges::all_of(*item, [](const auto& entry)
   {
      return entry.first == kName || entry.first == kReason;
   });
}

/// Checks the form of a manifest.
/// @param where  its path, for the messages
void check(const json::Object& manifest, const std::string& where)
{
   if (!manifest.get(kSchema).is(kManifestSchema))
   {
      throw UsageError(message(where, ": schema must be ", kManifestSchema));
   }

   std::vector<std::string> lists = manifest_lists();
   std::set<std::string> unknown;

   for (const std::string& key : manifest.keys())
   {
      if (key != kSchema && key != kGame && key != kSource && key != "about" && !contains(lists, key))
      {
         unknown.insert(key);
      }
   }

   if (!unknown.empty())
   {
      throw UsageError(message(where, ": unknown key(s) ", join({unknown.begin(), unknown.end()}, ", ")));
   }

   for (const std::string& list : lists)
   {
      const json::Value* items = manifest.find(list);

      if (items == nullptr)
      {
         continue;
      }

      if (items->array() == nullptr)
      {
         throw UsageError(message(where, ": ", list, " must be a list"));
      }

      if (!std::ranges::all_of(*items->array(), is_item))
      {
         throw UsageError(message(where, ": ", list, ": each item is {\"name\": ..., \"reason\": ...}"));
      }
   }
}

/// Reads a JSON object; a problem names the file.
json::Object read_object(const std::filesystem::path& file)
{
   try
   {
      return json::load(file);
   }
   catch (const JsonError& e)
   {
      std::string text = e.what();
      throw UsageError(text.starts_with(file.string()) ? text : message(file.string(), ": ", text));
   }
}

json::Object read_checked(const std::filesystem::path& file)
{
   json::Object manifest = read_object(file);
   check(manifest, file.string());
   return manifest;
}

std::vector<BuildUsage::Finding> findings_in(const std::string& text)
{
   std::vector<BuildUsage::Finding> found;

   for (const std::string& line : lines_of(text))
   {
      for (std::string_view level : {"error", "warning", "note"})
      {
         std::string start = message(level, ": ");

         if (line.starts_with(start))
         {
            found.push_back({std::string(level), line.substr(start.size())});
         }
      }
   }

   return found;
}

/// The engine's modules: the folders of its sources.
std::vector<std::string> engine_modules(const std::filesystem::path& engine)
{
   std::vector<std::string> modules;
   std::error_code problem;

   for (const auto& entry : std::filesystem::directory_iterator(engine / "src", problem))
   {
      std::error_code ignored;

      if (entry.is_directory(ignored))
      {
         modules.push_back(entry.path().filename().string());
      }
   }

   return modules;
}

/// The listing of a game's GBA program in a build folder; empty when there is none.
std::filesystem::path find_listing(const std::filesystem::path& build, const std::string& game)
{
   constexpr auto kOptions = std::filesystem::directory_options::skip_permission_denied;

   std::string name = message("capsule_", game, ".nm");
   std::vector<std::filesystem::path> found;
   std::error_code problem;
   std::filesystem::recursive_directory_iterator entry(build, kOptions, problem);

   while (!problem && entry != std::filesystem::recursive_directory_iterator())
   {
      if (entry->path().filename() == name)
      {
         found.push_back(entry->path());
      }

      entry.increment(problem);
   }

   auto first = std::ranges::min_element(found);
   return first != found.end() ? *first : std::filesystem::path();
}

/// The names of a manifest's list, for looking them up.
std::set<std::string> name_set(const std::optional<json::Object>& manifest, const std::string& list)
{
   std::vector<std::string> listed = names(manifest, list);
   return {listed.begin(), listed.end()};
}

/// How often the report counts the names of a list.
std::vector<ItemUsage> items_of(const BuildUsage& usage, const std::optional<json::Object>& manifest,
                                const std::string& list, const char* category, const std::vector<std::string>& all)
{
   const json::Object* used = usage.report.child("used");
   const json::Object* counts = used != nullptr ? used->child(category) : nullptr;
   std::set<std::string> suggested = name_set(usage.suggestion, list);
   std::set<std::string> excluded = name_set(manifest, list);
   std::vector<ItemUsage> items;

   for (const std::string& name : all)
   {
      items.push_back({list, name, counts != nullptr ? counts->integer(name, 0) : 0, suggested.contains(name),
                       excluded.contains(name)});
   }

   return items;
}

/// The script machine's own operations, by their ids.
std::vector<std::string> generic_operations(const std::filesystem::path& engine)
{
   json::Object machine = read_object(engine / ScriptMachine::kManifest);
   std::vector<const json::Object*> operations;

   for (const json::Object* operation : machine.objects("ops"))
   {
      if (operation->get("kind").is(kGeneric))
      {
         operations.push_back(operation);
      }
   }

   std::ranges::stable_sort(operations, {}, [](const json::Object* operation) { return operation->integer("id", 0); });
   std::vector<std::string> found;
   std::ranges::transform(operations, std::back_inserter(found),
                          [](const json::Object* operation) { return operation->text_or(kName, ""); });
   return found;
}

/// The game's folder: the one the folder of its project manifest is in.
std::filesystem::path game_folder(const Document& project)
{
   return project.path().parent_path().parent_path();
}

} // namespace

std::vector<std::string> EffectList::names(const std::filesystem::path& engine) const
{
   std::filesystem::path header = engine / kEffectHeader;

   if (!is_there(header))
   {
      return {};
   }

   std::vector<std::string> lines = lines_of(read_text_file(header));
   auto line = std::ranges::find(lines, message("enum class ", type, " : uint8_t"));
   std::vector<std::string> found;

   for (; line != lines.end() && *line != "};"; ++line)
   {
      // An entry is a capitalized name and a comma, one level in.
      std::string_view entry = *line;
      size_t end = entry.find(',');

      if (!entry.starts_with(kEntryIndent) || end == std::string_view::npos)
      {
         continue;
      }

      std::string name(entry.substr(kEntryIndent.size(), end - kEntryIndent.size()));

      if (name.empty() || name.front() < 'A' || name.front() > 'Z' || !std::ranges::all_of(name, is_letter_or_digit))
      {
         continue;
      }

      found.push_back(is_lower_case ? with_underscores(name) : name);
   }

   return found;
}

std::string kind_of(const ItemUsage& item)
{
   auto list = std::ranges::find_if(kEffectLists, [&](const EffectList& known) { return item.list == known.key; });
   return list != kEffectLists.end() ? list->word : item.list;
}

// -- reading ----------------------------------------------------------------------------------------------------------

std::string game_name(const Document& project)
{
   std::string name = project.data().text_or(kName, "");

   if (name.empty())
   {
      throw UsageError("the project has no \"name\" (the build names its usage report after it)");
   }

   return name;
}

BuildUsage read(const std::filesystem::path& build, const std::string& game, const std::filesystem::path& engine)
{
   std::filesystem::path folder = build / kFolder;
   std::filesystem::path report = folder / (game + ".json");
   std::filesystem::path suggestion = folder / (game + kSuggestionEnd);
   std::filesystem::path findings = folder / (game + kFindingsEnd);

   if (!is_there(report))
   {
      throw UsageError(message("no usage report at ", report.string(), " (build the game: its target capsule_", game,
                               "_usage)"));
   }

   BuildUsage usage;
   usage.game = game;
   usage.report = read_object(report);

   if (!usage.report.get(kSchema).is(kReportSchema))
   {
      throw UsageError(message(report.string(), ": schema must be ", kReportSchema));
   }

   if (is_there(suggestion))
   {
      usage.suggestion = read_checked(suggestion);
   }

   if (is_there(findings))
   {
      usage.findings = findings_in(read_text_file(findings));
   }

   usage.listing = find_listing(build, game);

   if (!usage.listing.empty())
   {
      usage.linked = linked_symbols::bytes_by_module(read_text_file(usage.listing), engine_modules(engine));
   }

   return usage;
}

std::optional<std::filesystem::path> manifest_file(const Document& project)
{
   const json::Value* given = project.data().find(kExclude);

   if (given == nullptr || given->is_null())
   {
      return std::nullopt;
   }

   if (given->text() == nullptr || given->text()->empty())
   {
      throw UsageError(message("'", kExclude, "' must be a path relative to the game folder"));
   }

   return full_path(game_folder(project) / *given->text());
}

std::optional<json::Object> read_manifest(const Document& project)
{
   std::optional<std::filesystem::path> file = manifest_file(project);
   return file && is_there(*file) ? std::optional(read_checked(*file)) : std::nullopt;
}

std::vector<std::string> names(const std::optional<json::Object>& manifest, const std::string& list)
{
   std::vector<std::string> found;

   if (manifest)
   {
      for (const json::Object* item : manifest->objects(list))
      {
         found.push_back(item->text_or(kName, ""));
      }
   }

   return found;
}

// -- item by item -----------------------------------------------------------------------------------------------------

std::vector<ModuleUsage> modules(const BuildUsage& usage, const std::optional<json::Object>& manifest)
{
   std::vector<ModuleUsage> found;
   const json::Object* reported = usage.report.child(kModules);

   if (reported == nullptr)
   {
      return found;
   }

   std::set<std::string> suggested = name_set(usage.suggestion, kModules);
   std::set<std::string> excluded = name_set(manifest, kModules);
   std::vector<std::string> sorted = reported->keys();
   std::ranges::sort(sorted);

   for (const std::string& name : sorted)
   {
      const json::Object* entry = reported->child(name);
      bool is_used = entry != nullptr && entry->get("used").is_truthy();
      bool is_excludable = contains(kExcludable, name);
      bool is_suggested = suggested.contains(name);
      std::optional<int64_t> bytes;

      if (!usage.listing.empty())
      {
         auto linked = usage.linked.find(name);
         bytes = linked != usage.linked.end() ? linked->second : 0;
      }

      found.push_back({name, entry != nullptr ? entry->texts("by") : std::vector<std::string>(), is_excludable,
                       is_suggested, is_excludable && !is_used && usage.suggestion && !is_suggested,
                       excluded.contains(name), bytes});
   }

   return found;
}

std::vector<ItemUsage> script_operations(const BuildUsage& usage, const std::optional<json::Object>& manifest,
                                         const std::filesystem::path& engine)
{
   return items_of(usage, manifest, kScriptOps, kScriptCategory, generic_operations(engine));
}

std::vector<ItemUsage> effect_items(const BuildUsage& usage, const std::optional<json::Object>& manifest,
                                    const std::filesystem::path& engine)
{
   std::vector<ItemUsage> found;

   for (const EffectList& list : kEffectLists)
   {
      std::vector<ItemUsage> items = items_of(usage, manifest, list.key, list.category, list.names(engine));

      for (ItemUsage& item : items)
      {
         item.is_core = item.list == kEffectLists.front().key && contains(kCoreOps, item.name);
         found.push_back(std::move(item));
      }
   }

   return found;
}

// -- the manifest -----------------------------------------------------------------------------------------------------

json::Object make_manifest(const BuildUsage& usage, const Chosen& chosen, const std::optional<json::Object>& old)
{
   std::string source = message(kFolder, "/", usage.game, ".json");
   json::Object manifest = {{kSchema, kManifestSchema}, {kGame, usage.game},
                            {kSource, usage.suggestion ? usage.suggestion->get(kSource, source) : source}};

   for (const std::string& list : manifest_lists())
   {
      std::map<std::string, std::string> reasons;

      // The build knows better than the old manifest.
      for (const std::optional<json::Object>* known : {&old, &usage.suggestion})
      {
         for (const json::Object* item : *known ? (*known)->objects(list) : std::vector<const json::Object*>())
         {
            reasons[item->text_or(kName, "")] = item->text_or(kReason, "");
         }
      }

      auto wanted = chosen.find(list);
      json::Array items;

      for (const std::string& name : wanted != chosen.end() ? distinct(wanted->second) : std::vector<std::string>())
      {
         const std::string& reason = reasons[name];
         items.add(json::Object{{kName, name}, {kReason, reason.empty() ? kOwnReason : reason}});
      }

      manifest.set(list, items);
   }

   return manifest;
}

Saved save(Document& project, const json::Object& manifest)
{
   std::optional<std::filesystem::path> named = manifest_file(project);
   Saved saved = {named ? *named : full_path(game_folder(project) / kStandardManifest), !named};
   write_text_file(saved.file, json::format_as_tools(manifest) + "\n");

   if (saved.is_new)
   {
      project.edit("Name the exclusion manifest", [&] { project.edit_data().set(kExclude, kStandardManifest); });
   }

   return saved;
}

void keep_effect_items(const std::filesystem::path& project, const std::filesystem::path& game)
{
   json::Object data = json::load(project);
   const std::string* named = data.text(kExclude);

   if (named == nullptr || !is_there(game / *named))
   {
      return;
   }

   std::filesystem::path path = game / *named;
   json::Object manifest;

   try
   {
      manifest = json::load(path);
   }
   catch (const JsonError& e)
   {
      throw DocumentError(message(path.string(), ": ", e.what()));
   }

   bool is_changed = false;

   for (const EffectList& list : kEffectLists)
   {
      if (manifest.get(list.key).is_truthy())
      {
         manifest.set(list.key, json::Array());
         is_changed = true;
      }
   }

   if (is_changed)
   {
      write_text_file(path, json::format_as_tools(manifest) + "\n");
   }
}

} // namespace jasper::build_usage
