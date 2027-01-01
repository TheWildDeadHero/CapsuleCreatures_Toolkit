/// @file
/// See templates.h.
#include "games/templates.h"

#include <algorithm>
#include <cstdlib>
#include <regex>
#include <set>

#include "errors.h"
#include "files.h"
#include "games/game_world.h"
#include "games/starter_scene.h"
#include "json/json_text.h"
#include "text.h"
#include "worlds/map_format.h"

namespace jasper
{

ProgramFiles ProgramFiles::in(const std::filesystem::path& folder)
{
   auto part = [&](const char* name) { return is_there(folder / name) ? folder / name : std::filesystem::path(); };
   return {part("engine"), part("templates"), part("starter_scene")};
}

namespace templates
{

namespace
{

constexpr const char* kTemplateSchema = "capsule.template/1";
constexpr const char* kTemplateFile = "template.json";
constexpr const char* kTemplate = "template";   ///< Key of the studio's notes with the template a file came from.
constexpr const char* kDataFolder = "data";
constexpr const char* kJson = ".json";
constexpr int64_t kFirstVersion = 1;

const std::vector<std::string> kKeys = {"schema", "id", "name", "description", "version", "editor", "parts"};

/// The engine's folder of sample games.
constexpr const char* kSamples = "samples";

/// @name The reference rules' repository
///@{
constexpr const char* kReferenceVariable = "CAPSULE_REFERENCE";
constexpr const char* kReferenceName = "CapsuleCreatures_PocketProject";
constexpr const char* kReferenceRules = "rules";
constexpr const char* kReferenceTemplates = "templates";
///@}

/// The project manifest's keys for the manifests a template gives, by their schema.
constexpr std::array<std::pair<const char*, const char*>, 2> kGameFiles = {{
   {"capsule.battle/1", "battle"},
   {"capsule.assets/1", "assets"},
}};

std::vector<std::string> part_names(const Template& from)
{
   std::vector<std::string> names;
   std::ranges::transform(from.parts, std::back_inserter(names), [](const auto& part) { return part.first; });
   return names;
}

std::string all_parts()
{
   return join({kParts.begin(), kParts.end()}, ", ");
}

/// The keys of an object that are not among the known ones, in order of their names.
std::vector<std::string> unknown_keys(const json::Object& data, const std::vector<std::string>& known)
{
   std::vector<std::string> unknown = data.keys();
   std::erase_if(unknown, [&](const std::string& key) { return contains(known, key); });
   std::ranges::sort(unknown);
   return unknown;
}

/// The files of the parts a template's manifest lists.
void read_parts(Template& made, const json::Object& given, const std::string& where)
{
   std::set<std::string> seen;

   for (const char* part : kParts)
   {
      if (!given.contains(part))
      {
         continue;
      }

      std::string place = message(where, ": parts.", part);
      const json::Array* listed = given.array(part);

      if (listed == nullptr || listed->empty())
      {
         throw DocumentError(place + " lists at least one file");
      }

      std::vector<std::string> files;

      for (const json::Value& entry : *listed)
      {
         std::string file = plain_relative(entry, place);

         if (!seen.insert(file).second)
         {
            throw DocumentError(message(where, ": ", file, " is listed twice"));
         }

         if (!std::filesystem::is_regular_file(made.folder / file))
         {
            throw DocumentError(message(place, " names ", file, ", which is not in ", made.folder.string()));
         }

         files.push_back(std::move(file));
      }

      made.parts.emplace_back(part, std::move(files));
   }
}

/// The templates in the folders inside one, by their names.
void find_in(Found& found, const std::filesystem::path& folder, Origin origin)
{
   std::error_code none;
   std::vector<std::filesystem::path> manifests;

   for (const auto& entry : std::filesystem::directory_iterator(folder, none))
   {
      if (is_there(entry.path() / kTemplateFile))
      {
         manifests.push_back(entry.path() / kTemplateFile);
      }
   }

   std::ranges::sort(manifests);

   for (const std::filesystem::path& manifest : manifests)
   {
      try
      {
         found.templates.push_back(load(manifest, origin));
      }
      catch (const StudioError& e)
      {
         found.problems.emplace_back(e.what());
      }
   }
}

/// Notes in a copied manifest which template it came from. Other files stay as they are.
void record(const std::filesystem::path& path, const Template& from)
{
   if (path.extension() != kJson)
   {
      return;
   }

   json::Value read = json::parse(read_text_file(path));
   json::Object* data = read.edit_object();

   if (data != nullptr && data->contains(kSchema))
   {
      data->child_or_new(kEditor).set(kTemplate, json::Object{{"id", from.id}, {"version", from.version}});
      json::save(path, read);
   }
}

bool is_empty_folder(const std::filesystem::path& path)
{
   std::error_code unreadable;
   return std::filesystem::is_directory(path, unreadable) && std::filesystem::is_empty(path, unreadable);
}

} // namespace

// -- a template -------------------------------------------------------------------------------------------------------

std::string Template::origin_text() const
{
   switch (origin)
   {
   case Origin::Program:
      return "built in";

   case Origin::Engine:
      return "engine sample";

   case Origin::Reference:
      return "reference repo";

   case Origin::Plugin:
      break;
   }

   return plugin.empty() ? "plugin" : "plugin " + plugin;
}

std::string Template::label() const
{
   return message(name, " (", origin_text(), ", version ", version, ")");
}

std::vector<std::string> Template::files(const std::optional<std::vector<std::string>>& wanted) const
{
   std::vector<std::string> given = part_names(*this);
   std::vector<std::string> unknown = wanted.value_or(std::vector<std::string>());
   std::erase_if(unknown, [&](const std::string& part) { return contains(given, part); });

   if (!unknown.empty())
   {
      throw DocumentError(message("template ", id, " has no part ", join(unknown, ", "), " (parts: ",
                                  join(given, ", "), ")"));
   }

   std::vector<std::string> all;

   for (const auto& [part, files_of_part] : parts)
   {
      if (!wanted || contains(*wanted, part))
      {
         all.insert(all.end(), files_of_part.begin(), files_of_part.end());
      }
   }

   return all;
}

// -- reading ----------------------------------------------------------------------------------------------------------

std::string plain_relative(const json::Value& value, const std::string& where)
{
   const std::string* text = value.text();

   if (text == nullptr || text->empty() || text->find('\\') != std::string::npos)
   {
      throw DocumentError(message(where, ": a file is a relative path written with \"/\" (got ", json::repr(value),
                                  ")"));
   }

   // Each part is a name: nothing between two "/", no "." and no "..".
   std::vector<std::string> parts = split(*text, '/');
   bool is_plain = std::ranges::none_of(parts, [](const std::string& part)
   {
      return part.empty() || part == "." || part == "..";
   });

   if (!is_plain && *text != ".")
   {
      throw DocumentError(message(where, ": ", json::repr(value),
                                  " must be a plain relative path inside the template folder"));
   }

   return *text;
}

Template load(const std::filesystem::path& given_path, Origin origin, const std::string& plugin)
{
   std::error_code none;
   std::filesystem::path path = std::filesystem::is_directory(given_path, none) ? given_path / kTemplateFile
                                                                                 : given_path;
   std::string where = path.string();
   json::Object data;

   try
   {
      data = json::load(path);
   }
   catch (const StudioError& e)
   {
      throw DocumentError(message("cannot read ", where, ": ", e.what()));
   }

   if (!data.get(kSchema).is(kTemplateSchema))
   {
      throw DocumentError(message(where, ": not a template (", kSchema, " ", kTemplateSchema, ")"));
   }

   if (std::vector<std::string> extra = unknown_keys(data, kKeys); !extra.empty())
   {
      throw DocumentError(message(where, ": unknown key(s) ", join(extra, ", "), " (keys: ", join(kKeys, ", "), ")"));
   }

   static const std::regex kId("[a-z][a-z0-9_-]*");
   const std::string* id = data.text("id");

   if (id == nullptr || !std::regex_match(*id, kId))
   {
      throw DocumentError(message(where, ": id is a lower-case word (letters, digits, - and _), got ",
                                  json::repr(data.get("id"))));
   }

   std::string name = trimmed(data.text_or("name", ""));

   if (name.empty())
   {
      throw DocumentError(where + ": name is a text");
   }

   if (data.contains("description") && data.text("description") == nullptr)
   {
      throw DocumentError(where + ": description is a text");
   }

   const int64_t* version = data.get("version").integer();

   if (version == nullptr || *version < kFirstVersion)
   {
      throw DocumentError(message(where, ": version is a whole number from ", kFirstVersion, ", got ",
                                  json::repr(data.get("version"))));
   }

   const json::Object* parts = data.child("parts");

   if (parts == nullptr || parts->empty())
   {
      throw DocumentError(message(where, ": parts maps ", all_parts(), " to lists of files"));
   }

   if (std::vector<std::string> unknown = unknown_keys(*parts, {kParts.begin(), kParts.end()}); !unknown.empty())
   {
      throw DocumentError(message(where, ": unknown part(s) ", join(unknown, ", "), " (parts: ", all_parts(), ")"));
   }

   Template made = {*id, name, data.text_or("description", ""), *version, full_path(path).parent_path(), origin, {},
                    plugin};
   read_parts(made, *parts, where);
   return made;
}

std::optional<std::filesystem::path> reference_folder(const std::filesystem::path& program)
{
   auto has_templates = [](const std::filesystem::path& folder) { return is_there(folder / kReferenceTemplates); };

   if (const char* named = std::getenv(kReferenceVariable); named != nullptr && *named != '\0' && has_templates(named))
   {
      return full_path(named);
   }

   // Copies of the repositories side by side end the same: the "-work2" copy of one belongs to the "-work2" copy of the
   // other. After that come the usual working copy and the read-only one.
   static const std::regex kCopy("-work\\d*$");

   for (std::filesystem::path folder = full_path(program); folder.has_relative_path(); folder = folder.parent_path())
   {
      std::string name = folder.filename().string();
      std::smatch copy;
      std::string own = std::regex_search(name, copy, kCopy) ? copy.str() : "-work";

      for (const std::string& ending : {own, std::string("-work"), std::string()})
      {
         std::filesystem::path rules = folder.parent_path() / (kReferenceName + ending) / kReferenceRules;

         if (has_templates(rules))
         {
            return rules;
         }
      }
   }

   return std::nullopt;
}

Found discover(const ProgramFiles& program, const std::filesystem::path& engine,
               const std::vector<std::pair<std::string, std::filesystem::path>>& plugins)
{
   Found all;
   find_in(all, program.templates, Origin::Program);

   if (engine.empty())
   {
      all.problems.emplace_back("The CapsuleCreatures engine was not found: its sample games are missing here.");
   }
   else
   {
      find_in(all, engine / kSamples, Origin::Engine);
   }

   if (std::optional<std::filesystem::path> reference = reference_folder(program.templates))
   {
      find_in(all, *reference / kReferenceTemplates, Origin::Reference);
   }

   for (const auto& [plugin, path] : plugins)
   {
      try
      {
         all.templates.push_back(load(path, Origin::Plugin, plugin));
      }
      catch (const StudioError& e)
      {
         all.problems.push_back(message("plugin ", plugin, ": ", e.what()));
      }
   }

   Found kept = {{}, std::move(all.problems)};

   for (Template& one : all.templates)
   {
      auto first = std::ranges::find(kept.templates, one.id, &Template::id);

      if (first == kept.templates.end())
      {
         kept.templates.push_back(std::move(one));
      }
      else
      {
         kept.problems.push_back(message("template ", json::repr(one.id), " of ", one.folder.string(),
                                         " is left out: ", first->label(), " has that id"));
      }
   }

   return kept;
}

// -- applying ---------------------------------------------------------------------------------------------------------

std::vector<std::filesystem::path> apply(const Template& from, const std::filesystem::path& folder,
                                         const std::optional<std::vector<std::string>>& parts)
{
   std::vector<std::string> files = from.files(parts);
   std::vector<std::filesystem::path> written;
   std::vector<std::string> taken;

   for (const std::string& file : files)
   {
      written.push_back(folder / file);

      if (is_there(written.back()))
      {
         taken.push_back(written.back().string());
      }
   }

   if (!taken.empty())
   {
      throw DocumentError(message("applying ", from.id, " would overwrite ", join(taken, ", ")));
   }

   for (size_t i = 0; i < files.size(); i++)
   {
      copy_whole_file(from.folder / files[i], written[i]);
      record(written[i], from);
   }

   return written;
}

std::optional<json::Object> recorded(const std::filesystem::path& manifest)
{
   try
   {
      json::Object data = json::load(manifest);
      const json::Object* notes = data.child(kEditor);
      const json::Object* found = notes != nullptr ? notes->child(kTemplate) : nullptr;
      return found != nullptr ? std::optional(*found) : std::nullopt;
   }
   catch (const StudioError&)
   {
      return std::nullopt;
   }
}

std::map<std::string, std::filesystem::path> game_manifests(const std::vector<std::filesystem::path>& files)
{
   std::map<std::string, std::filesystem::path> found;

   for (const std::filesystem::path& file : files)
   {
      if (file.extension() != kJson)
      {
         continue;
      }

      json::Value data = json::parse(read_text_file(file));

      for (const auto& [schema, key] : kGameFiles)
      {
         if (data.object() != nullptr && data.object()->get(kSchema).is(schema))
         {
            found.try_emplace(key, file);
         }
      }
   }

   return found;
}

std::filesystem::path new_game(const std::filesystem::path& folder, const Template& from, const std::string& name,
                               const ProgramFiles& program, const std::filesystem::path& engine)
{
   if (is_there(folder) && !is_empty_folder(folder))
   {
      throw DocumentError(message(folder.string(), " is not an empty folder: a new game starts in a new folder"));
   }

   std::filesystem::path game = full_path(folder);
   std::filesystem::path project = game / kProjectFile;
   std::vector<std::filesystem::path> written = apply(from, game / kDataFolder);
   std::string shown = name.empty() ? game.filename().string() : name;

   json::Object data = {
      {kSchema, kProjectSchema},
      {"name", starter_scene::build_name(shown)},
      {kEditor, json::Object{{kTemplate, json::Object{{"id", from.id}, {"version", from.version}}}}},
   };
   std::map<std::string, std::filesystem::path> manifests = game_manifests(written);

   // In the order the template lists them.
   for (const std::filesystem::path& file : written)
   {
      for (const auto& [key, path] : manifests)
      {
         if (path == file)
         {
            data.set(key, relative_path(file, game));
         }
      }
   }

   starter_scene::add(program.scene, game, data, shown);
   json::save(project, data);
   std::unique_ptr<Document> document = Document::open(project, kProjectSchema);
   game_world::create(*document, engine, true);
   return project;
}

} // namespace templates

} // namespace jasper
