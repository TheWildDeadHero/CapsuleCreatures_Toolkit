/// @file
/// See bestiary.h.
#include "bestiaries/bestiary.h"

#include <algorithm>

#include "collections.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "compilers/species.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "pages/project_manifest.h"
#include "text.h"
#include "worlds/map_format.h"

namespace jasper
{

namespace
{

namespace words = bestiaries;

constexpr const char* kFileKey = "bestiary";
constexpr const char* kBattleKey = "battle";
constexpr const char* kNewFile = "data/bestiary.json";
constexpr const char* kNewDex = "national";
constexpr const char* kNewEntry = "entry";
constexpr const char* kHabitatName = "habitat";
constexpr int kFirstSuffix = 2;

/// A new bestiary.
json::Object blank()
{
   return {
      {"schema", words::kSchema},
      {words::kEntries, json::Array()},
      {words::kDexes, json::Array{json::Object{{words::kName, kNewDex}, {words::kEntries, words::kAll}}}},
      {words::kParameters, json::Array()},
      {words::kAreas, json::Array()},
      {words::kFunctions, json::Array{json::Object{{words::kName, kHabitatName}, {words::kKind, words::kHabitat}}}},
      {words::kValues, json::Object()},
   };
}

/// The manifest of the game a world belongs to.
Document* project_of(World& world)
{
   std::optional<std::filesystem::path> path = project_manifest::find_of_world(world.file().path());
   return path ? &world.linked(*path, kProjectSchema) : nullptr;
}

} // namespace

Bestiary::Bestiary(World& world, Document& project, Document& document, EngineFinder engine)
   : world_(world), project_(project), document_(document), engine_(std::move(engine))
{
}

std::unique_ptr<Bestiary> Bestiary::for_world(World& world, EngineFinder engine)
{
   Document* project = project_of(world);
   std::optional<std::filesystem::path> file = project != nullptr ? file_of(*project) : std::nullopt;

   if (!file)
   {
      return nullptr;
   }

   if (!world.is_taken(*file))
   {
      throw DocumentError(message(project->path().filename().string(), ": the bestiary ", file->filename().string(),
                                  " does not exist"));
   }

   Document& document = world.linked(*file, words::kSchema);
   return std::unique_ptr<Bestiary>(new Bestiary(world, *project, document, std::move(engine)));
}

std::unique_ptr<Bestiary> Bestiary::create(World& world, EngineFinder engine, bool fills)
{
   Document* project = project_of(world);

   if (project == nullptr)
   {
      throw DocumentError(message(world.file().path().string(), ": no reference/project.json in it or above it"));
   }

   if (const json::Value& named = project->data().get(kFileKey); !named.is_null())
   {
      throw DocumentError(message(project->path().filename().string(), " names a bestiary already (",
                                  json::words(named), ")"));
   }

   std::filesystem::path path = real_path(project_manifest::game_folder(project->path()) / kNewFile);

   if (world.is_taken(path))
   {
      throw DocumentError(message(kNewFile, " exists already"));
   }

   std::unique_ptr<Bestiary> made;

   EditGroup::run([&]
   {
      project->edit("New bestiary", [&] { project->edit_data().set(kFileKey, kNewFile); });
      Document& document = world.start_undoable(blank(), path, words::kSchema);
      made.reset(new Bestiary(world, *project, document, std::move(engine)));
      json::Array& entries = document.edit_data().array_or_new(words::kEntries);
      std::vector<std::string> taken;

      for (const std::string& species : fills ? made->species_names() : std::vector<std::string>())
      {
         taken.push_back(key_for(species, taken));
         entries.add(json::Object{{words::kKey, taken.back()}, {words::kSpecies, species}});
      }

      if (taken.empty())
      {
         entries.add(json::Object{{words::kKey, message(kNewEntry, "_1")}});
      }

      if (const std::optional<std::string>& error = made->compiled().error)
      {
         throw DocumentError(*error);
      }
   });

   return made;
}

std::optional<std::filesystem::path> Bestiary::file_of(const Document& project)
{
   const json::Value& named = project.data().get(kFileKey);

   if (named.is_null())
   {
      return std::nullopt;
   }

   if (named.text() == nullptr || named.text()->empty())
   {
      throw DocumentError(message(project.path().filename().string(), ": '", kFileKey,
                                  "' must be a path relative to the game folder"));
   }

   return real_path(project_manifest::game_folder(project.path()) / *named.text());
}

std::string Bestiary::key_for(const std::string& species, const std::vector<std::string>& taken)
{
   std::string key;

   for (char c : lowered(species))
   {
      if ((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9'))
      {
         key += c;
      }
      else if (!key.empty() && key.back() != '_')
      {
         key += '_';
      }
   }

   if (key.ends_with('_'))
   {
      key.pop_back();
   }

   if (key.empty())
   {
      key = kNewEntry;
   }
   else if (key.front() >= '0' && key.front() <= '9')
   {
      key = message(kNewEntry, "_", key);
   }

   std::string free = key;

   for (int suffix = kFirstSuffix; contains(taken, free); suffix++)
   {
      free = message(key, "_", suffix);
   }

   return free;
}

Document& Bestiary::document() const
{
   return document_;
}

Document& Bestiary::project() const
{
   return project_;
}

World& Bestiary::world() const
{
   return world_;
}

const json::Object& Bestiary::data() const
{
   return document_.data();
}

// -- what it holds ----------------------------------------------------------------------------------------------------

const json::Object& Bestiary::one(const char* list, const char* key, const std::string& name, const char* what,
                                  const char* all) const
{
   std::vector<const json::Object*> parts = data().objects(list);
   auto found = std::ranges::find_if(parts, [&](const json::Object* part) { return part->get(key).is(name); });

   if (found == parts.end())
   {
      throw DocumentError(message("no ", what, " ", json::repr(name), " (", all, ": ",
                                  words::listed(names_in(parts, key), "none"), ")"));
   }

   return **found;
}

std::vector<const json::Object*> Bestiary::entries() const
{
   return data().objects(words::kEntries);
}

std::vector<std::string> Bestiary::entry_keys() const
{
   return names_in(entries(), words::kKey);
}

const json::Object& Bestiary::entry(const std::string& key) const
{
   return one(words::kEntries, words::kKey, key, "entry", "entries");
}

std::vector<const json::Object*> Bestiary::dexes() const
{
   return data().objects(words::kDexes);
}

const json::Object& Bestiary::dex(const std::string& name) const
{
   return one(words::kDexes, words::kName, name, "dex", "dexes");
}

std::vector<std::string> Bestiary::dex_entries(const std::string& name) const
{
   const json::Array* keys = dex(name).array(words::kEntries);
   return keys != nullptr ? keys->texts() : entry_keys();
}

bool Bestiary::has_all_entries(const std::string& dex_name) const
{
   return dex(dex_name).get(words::kEntries, words::kAll).is(words::kAll);
}

std::vector<const json::Object*> Bestiary::parameters() const
{
   return data().objects(words::kParameters);
}

const json::Object& Bestiary::parameter(const std::string& name) const
{
   return one(words::kParameters, words::kName, name, "parameter", "parameters");
}

std::vector<std::string> Bestiary::counters() const
{
   return names_in(kept(parameters(), [](const json::Object* one)
   {
      return one->get(words::kStorage).is(words::kSave) && one->get(words::kKind).is(words::kNumber);
   }));
}

std::vector<std::string> Bestiary::subjects() const
{
   std::vector<std::string> names = names_in(parameters());
   append(names, names_in(kept(functions(), [](const json::Object* one)
   {
      return !one->get(words::kKind).is(words::kReveal);
   })));
   return names;
}

std::vector<const json::Object*> Bestiary::areas() const
{
   return data().objects(words::kAreas);
}

std::vector<std::string> Bestiary::area_names() const
{
   return names_in(areas());
}

const json::Object& Bestiary::area(const std::string& name) const
{
   return one(words::kAreas, words::kName, name, "area", "areas");
}

std::vector<const json::Object*> Bestiary::functions() const
{
   return data().objects(words::kFunctions);
}

const json::Object* Bestiary::function(const std::string& kind) const
{
   std::vector<const json::Object*> all = functions();
   auto found = std::ranges::find_if(all, [&](const json::Object* one) { return one->get(words::kKind).is(kind); });
   return found != all.end() ? *found : nullptr;
}

std::vector<const json::Object*> Bestiary::tiers() const
{
   const json::Object* habitat = function(words::kHabitat);
   return habitat != nullptr ? habitat->objects(words::kTiers) : std::vector<const json::Object*>();
}

std::vector<const json::Object*> Bestiary::reveal_rules() const
{
   const json::Object* reveal = function(words::kReveal);
   return reveal != nullptr ? reveal->objects(words::kRules) : std::vector<const json::Object*>();
}

std::vector<const json::Object*> Bestiary::research_tasks() const
{
   const json::Object* research = function(words::kResearch);
   return research != nullptr ? research->objects(words::kTasks) : std::vector<const json::Object*>();
}

json::Array Bestiary::research_levels() const
{
   const json::Object* research = function(words::kResearch);
   const json::Array* levels = research != nullptr ? research->array(words::kLevels) : nullptr;
   return levels != nullptr ? *levels : json::Array();
}

const json::Object& Bestiary::task(const std::string& name) const
{
   std::vector<const json::Object*> tasks = research_tasks();
   auto found = std::ranges::find_if(tasks, [&](const json::Object* one) { return one->get(words::kName).is(name); });

   if (found == tasks.end())
   {
      throw DocumentError(message("no research task ", json::repr(name), " (tasks: ",
                                  words::listed(names_in(tasks), "none"), ")"));
   }

   return **found;
}

json::Value Bestiary::value(const std::string& key, const std::string& parameter) const
{
   const json::Object* values = data().child(words::kValues);
   const json::Object* own = values != nullptr ? values->child(key) : nullptr;
   return own != nullptr ? own->get(parameter) : json::Value();
}

// -- the world and the battle -----------------------------------------------------------------------------------------

std::vector<std::string> Bestiary::map_names() const
{
   return world_.map_names();
}

std::vector<std::string> Bestiary::unplaced_maps() const
{
   return kept(map_names(), [this](const std::string& map)
   {
      return !world_.map_problem(map) && !world_.map(map).data().get("encounters").is_null() &&
             areas_of_map(map).empty();
   });
}

std::vector<std::string> Bestiary::areas_of_map(const std::string& map) const
{
   return mapped(kept(areas(), [&](const json::Object* one) { return contains(maps_of(*one), map); }),
                 [](const json::Object* one) { return one->text_or(words::kName, ""); });
}

std::optional<std::filesystem::path> Bestiary::battle_path() const
{
   project_manifest::Files files = project_manifest::files(project_.data(), project_.path());

   if (auto named = files.find(kBattleKey); named != files.end())
   {
      return named->second;
   }

   const std::string* file = world_.file().data().text(kBattleKey);
   return file != nullptr ? std::optional(real_path(world_.resolve(*file))) : std::nullopt;
}

std::vector<std::string> Bestiary::species_names() const
{
   std::optional<std::filesystem::path> battle = battle_path();
   return battle ? Species(*battle, world_.sources()).names() : std::vector<std::string>();
}

std::vector<std::string> Bestiary::move_names() const
{
   try
   {
      std::optional<std::filesystem::path> battle = battle_path();
      return battle ? mapped(Species(*battle, world_.sources()).battle().objects("moves"),
                             [](const json::Object* move) { return json::words(move->get(words::kName)); })
                    : std::vector<std::string>();
   }
   catch (const StudioError&)
   {
      return {};
   }
}

// -- compiling --------------------------------------------------------------------------------------------------------

const Compiled<bestiaries::Compiled>& Bestiary::compiled() const
{
   std::string key = world_.state();

   try
   {
      std::error_code unreadable;
      std::optional<std::filesystem::path> battle = battle_path();
      key += battle ? to_text(static_cast<int64_t>(
                         std::filesystem::last_write_time(*battle, unreadable).time_since_epoch().count()))
                    : "";
   }
   catch (const DocumentError&)
   {
      // The compile says what is wrong.
   }

   if (compiled_key_ != key)
   {
      compiled_ = compile();
      compiled_key_ = key;
   }

   return compiled_;
}

Compiled<bestiaries::Compiled> Bestiary::compile() const
{
   try
   {
      std::optional<CodePage> own = project_manifest::code_page(project_.data(), project_.path());
      CodePage page = own ? std::move(*own) : engine_folder::default_page(engine_());
      const json::Object* dex = project_.data().child("dex");
      bestiaries::Options options = {
         .world = world_.file().path(), .battle = battle_path(), .page = page,
         .dex_entries = dex != nullptr ? dex->get(words::kEntries) : json::Value(), .sources = world_.sources(),
      };
      return {std::make_shared<const bestiaries::Compiled>(bestiaries::compile(document_.path(), options)), {}};
   }
   catch (const StudioError& error)
   {
      return {nullptr, error.what()};
   }
}

std::vector<Bestiary::Notice> Bestiary::notices() const
{
   const Compiled<bestiaries::Compiled>& result = compiled();

   if (result.error)
   {
      return {{true, *result.error}};
   }

   return mapped(result.value->warnings, [](const std::string& text)
   {
      return Notice{false, replaced(text, ": warning: ", ": ")};
   });
}

void Bestiary::change(const std::string& label, const std::function<void(json::Object& data)>& change)
{
   bool was_good = !compiled().error;

   document_.edit(label, [&]
   {
      change(document_.edit_data());

      if (std::optional<std::string> error = was_good ? compile().error : std::nullopt)
      {
         throw DocumentError(*error);
      }
   });
}

// -- parts ------------------------------------------------------------------------------------------------------------

std::vector<std::string> maps_of(const json::Object& area)
{
   return area.texts(words::kMaps);
}

std::vector<std::string> names_in(const std::vector<const json::Object*>& parts, const char* key)
{
   std::vector<std::string> found;

   for (const json::Object* part : parts)
   {
      if (const std::string* name = part->text(key))
      {
         found.push_back(*name);
      }
   }

   return found;
}

} // namespace jasper
