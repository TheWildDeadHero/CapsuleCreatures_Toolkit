/// @file
/// See samples.h.
#include "games/samples.h"

#include <algorithm>
#include <array>
#include <functional>
#include <map>
#include <optional>
#include <regex>

#include "errors.h"
#include "files.h"
#include "games/starter_scene.h"
#include "json/json_text.h"
#include "project/build_usage.h"
#include "text.h"

namespace jasper::samples
{

namespace
{

constexpr const char* kSchema = "capsule.sample/1";
constexpr const char* kFile = "sample.json";
constexpr const char* kApps = "apps";
constexpr const char* kJson = ".json";
constexpr int64_t kFirstVersion = 1;

const std::vector<std::string> kKeys = {"schema", "id", "name", "description", "version", "shared", "editor"};

/// The engine libraries that every game may link.
const std::vector<std::string> kLibraries = {"test_kit", "battle_kit"};

/// Folders that are never copied: build output, caches and version control.
constexpr std::array<const char*, 3> kSkipped = {"build", "__pycache__", ".git"};

/// The endings of C and C++ files, whose includes may lead out of the game.
constexpr std::array<const char*, 6> kSources = {".c", ".cc", ".cpp", ".h", ".hpp", ".inc"};

/// Longer texts are no paths.
constexpr size_t kLongestPath = 260;

bool leads_up(const std::string& path)
{
   return contains(split(path, '/'), "..");
}

/// Whether a value is a relative path as manifests write them.
bool is_relative(const json::Value& value)
{
   const std::string* text = value.text();
   return text != nullptr && !text->empty() && character_count(*text) <= kLongestPath &&
          text->find_first_of("\\\n:") == std::string::npos && text->front() != '/';
}

/// Whether a path is written from the root, on any system: "/x", "C:/x" or "//server/share".
bool is_absolute(const std::string& text)
{
   static const std::regex kAbsolute("^([/\\\\]|[A-Za-z]:)");
   return std::regex_search(text, kAbsolute);
}

bool is_inside(const std::filesystem::path& path, const std::filesystem::path& folder)
{
   auto [end, rest] = std::mismatch(folder.begin(), folder.end(), path.begin(), path.end());
   return end == folder.end();
}

/// The files in a folder and the folders inside it, from it, in order; build output and the like left out.
std::vector<std::filesystem::path> files_in(const std::filesystem::path& folder)
{
   std::vector<std::filesystem::path> files;

   for (const auto& entry : std::filesystem::recursive_directory_iterator(folder))
   {
      std::filesystem::path relative = entry.path().lexically_relative(folder);
      bool is_skipped = std::ranges::any_of(relative, [](const std::filesystem::path& part)
      {
         return std::ranges::find(kSkipped, part.string()) != kSkipped.end();
      });

      if (entry.is_regular_file() && !is_skipped)
      {
         files.push_back(relative);
      }
   }

   std::ranges::sort(files);
   return files;
}

/// The folder a manifest's paths count from: the game's for its project manifest, else its own.
std::filesystem::path base_of(const std::filesystem::path& game, const std::filesystem::path& file)
{
   return file == templates::kProjectFile ? game : full_path(game / file).parent_path();
}

/// Goes through every text of a value.
/// @param change  gives another text for one, or nothing to leave it
/// @return whether one changed
bool change_texts(json::Value& value, const std::function<std::optional<std::string>(const std::string&)>& change)
{
   bool is_changed = false;

   if (json::Object* object = value.edit_object())
   {
      for (const std::string& key : object->keys())
      {
         is_changed |= change_texts(*object->edit(key), change);
      }
   }
   else if (json::Array* array = value.edit_array())
   {
      for (size_t i = 0; i < array->size(); i++)
      {
         is_changed |= change_texts(array->edit(i), change);
      }
   }
   else if (value.text() != nullptr)
   {
      if (std::optional<std::string> other = change(*value.text()); other && *other != *value.text())
      {
         value = *other;
         is_changed = true;
      }
   }

   return is_changed;
}

Shared read_shared(const json::Value& given, const std::filesystem::path& folder, const std::string& where)
{
   const json::Object* entry = given.object();
   constexpr size_t kKeyCount = 2;

   if (entry == nullptr || entry->size() != kKeyCount || !entry->contains("from") || !entry->contains("to"))
   {
      throw DocumentError(where + ": a shared entry is {\"from\": FOLDER, \"to\": FOLDER}");
   }

   const json::Value& from = entry->get("from");
   const json::Value& to = entry->get("to");

   if (!is_relative(from))
   {
      throw DocumentError(message(where, ": from is a relative folder written with \"/\" (got ", json::repr(from),
                                  ")"));
   }

   if (!is_relative(to) || leads_up(*to.text()) ||
       std::filesystem::path(*to.text()).lexically_normal().generic_string() != *to.text())
   {
      throw DocumentError(message(where, ": to is a plain relative folder inside the copy (got ", json::repr(to),
                                  ")"));
   }

   if (is_there(folder / *to.text()))
   {
      throw DocumentError(message(where, ": to ", json::repr(to), " is taken by the sample's own files"));
   }

   return {templates::load(full_path(folder / *from.text()), templates::Origin::Engine), *to.text()};
}

/// The folder a copy goes into: new or empty, and the user's own.
std::filesystem::path checked_folder(const std::filesystem::path& given,
                                     const std::vector<std::filesystem::path>& guarded)
{
   std::filesystem::path folder = full_path(given);

   for (const std::filesystem::path& other : guarded)
   {
      if (!other.empty() && is_inside(folder, full_path(other)))
      {
         throw DocumentError(message(folder.string(), " is inside ", full_path(other).string(),
                                     ", the engine's or the Studio's own files: copy the sample into a folder of your "
                                     "own (for example in your home folder)"));
      }
   }

   std::error_code unreadable;

   if (is_there(folder) && (!std::filesystem::is_directory(folder, unreadable) ||
                            !std::filesystem::is_empty(folder, unreadable)))
   {
      throw DocumentError(folder.string() + " is not an empty folder: a sample is copied into a new folder");
   }

   return folder;
}

/// Where the engine's shared files are in a copy.
using Moved = std::map<std::filesystem::path, std::filesystem::path>;

/// Leads the paths of a copied manifest that went into a shared folder to its copy.
void rewrite(const std::filesystem::path& game, const std::filesystem::path& file, const Moved& moved,
             const std::filesystem::path& sample)
{
   std::string text = read_text_file(game / file);
   json::Value data = json::parse(text);
   std::optional<json::Layout> layout = json::layout_of(text, data);
   std::filesystem::path old_base = base_of(sample, file);
   std::filesystem::path new_base = base_of(game, file);

   bool is_changed = change_texts(data, [&](const std::string& value) -> std::optional<std::string>
   {
      if (!is_relative(value))
      {
         return std::nullopt;
      }

      auto found = moved.find(full_path(old_base / value));
      return found != moved.end() ? std::optional(relative_path(found->second, new_base)) : std::nullopt;
   });

   if (is_changed)
   {
      json::save(game / file, data, layout);
   }
}

/// Gives the copy's project manifest its own name, and notes the sample it came from.
void rename(const std::filesystem::path& project, const Sample& sample, const std::string& name)
{
   std::string text = read_text_file(project);
   json::Object data = json::load(project);
   std::optional<json::Layout> layout = json::layout_of(text, data);
   data.set("name", starter_scene::build_name(name));

   if (json::Object* rom = data.edit_child(starter_scene::kRom))
   {
      rom->set("title", starter_scene::rom_title(name));
      rom->set("code", starter_scene::kRomCode);
   }

   data.child_or_new(templates::kEditor).set("sample", json::Object{{"id", sample.id}, {"version", sample.version}});
   json::save(project, data, layout);
}

/// The paths of a manifest that lead out of its game; those from the root only when something is there.
std::vector<std::string> leaving(const std::filesystem::path& game, const std::filesystem::path& file)
{
   json::Value data = json::parse(read_text_file(game / file));
   std::filesystem::path base = base_of(game, file);
   std::vector<std::string> found;

   change_texts(data, [&](const std::string& value) -> std::optional<std::string>
   {
      bool leaves = character_count(value) <= kLongestPath && is_absolute(value)
                       ? is_there(value)
                       : is_relative(value) && leads_up(value) && !is_inside(full_path(base / value), game);

      if (leaves)
      {
         found.push_back(value);
      }

      return std::nullopt;
   });

   return found;
}

/// The files a source includes by a path that leads out of its game.
std::vector<std::string> leaving_includes(const std::filesystem::path& game, const std::filesystem::path& file)
{
   static const std::regex kInclude("^\\s*#\\s*include\\s+\"([^\"]+)\"");
   std::vector<std::string> found;

   for (const std::string& line : lines_of(read_text_file(game / file)))
   {
      std::smatch included;

      if (std::regex_search(line, included, kInclude) && leads_up(included.str(1)) &&
          !is_inside(full_path((game / file).parent_path() / included.str(1)), game))
      {
         found.push_back(included.str(1));
      }
   }

   return found;
}

} // namespace

Sample load(const std::filesystem::path& given)
{
   std::error_code none;
   std::filesystem::path path = std::filesystem::is_directory(given, none) ? given / kFile : given;
   std::filesystem::path folder = full_path(path).parent_path();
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

   if (!data.get(templates::kSchema).is(kSchema))
   {
      throw DocumentError(message(where, ": not a sample (", templates::kSchema, " ", kSchema, ")"));
   }

   std::vector<std::string> extra = data.keys();
   std::erase_if(extra, [](const std::string& key) { return contains(kKeys, key); });
   std::ranges::sort(extra);

   if (!extra.empty())
   {
      throw DocumentError(message(where, ": unknown key(s) ", join(extra, ", "), " (keys: ", join(kKeys, ", "), ")"));
   }

   static const std::regex kId("[a-z][a-z0-9_]*");
   const std::string* id = data.text("id");

   if (id == nullptr || !std::regex_match(*id, kId) || *id != folder.filename().string())
   {
      throw DocumentError(message(where, ": id is the app folder's name (", folder.filename().string(), "), got ",
                                  json::repr(data.get("id"))));
   }

   std::string name = trimmed(data.text_or("name", ""));

   if (name.empty())
   {
      throw DocumentError(where + ": name is a text");
   }

   json::Value description = data.get("description", "");

   if (description.text() == nullptr || description.text()->find('\n') != std::string::npos)
   {
      throw DocumentError(where + ": description is one line of text");
   }

   const int64_t* version = data.get("version").integer();

   if (version == nullptr || *version < kFirstVersion)
   {
      throw DocumentError(message(where, ": version is a whole number from ", kFirstVersion, ", got ",
                                  json::repr(data.get("version"))));
   }

   if (!is_there(folder / templates::kProjectFile))
   {
      throw DocumentError(message(where, ": the sample's folder has no ", templates::kProjectFile));
   }

   json::Value shared = data.get("shared", json::Array());

   if (shared.array() == nullptr)
   {
      throw DocumentError(where + ": shared is a list of {\"from\", \"to\"} entries");
   }

   Sample sample = {*id, name, trimmed(*description.text()), *version, folder, {}};

   for (size_t i = 0; i < shared.array()->size(); i++)
   {
      sample.shared.push_back(read_shared((*shared.array())[i], folder, message(where, ": shared[", i, "]")));
   }

   return sample;
}

Found discover(const std::filesystem::path& engine)
{
   Found found;

   if (engine.empty())
   {
      found.problems.emplace_back("The CapsuleCreatures engine was not found: its sample projects are missing.");
      return found;
   }

   std::error_code none;
   std::vector<std::filesystem::path> manifests;

   for (const auto& entry : std::filesystem::directory_iterator(engine / kApps, none))
   {
      if (is_there(entry.path() / kFile))
      {
         manifests.push_back(entry.path() / kFile);
      }
   }

   std::ranges::sort(manifests);

   for (const std::filesystem::path& manifest : manifests)
   {
      try
      {
         found.samples.push_back(load(manifest));
      }
      catch (const StudioError& e)
      {
         found.problems.emplace_back(e.what());
      }
   }

   return found;
}

std::filesystem::path copy(const Sample& sample, const std::filesystem::path& folder, const std::string& name,
                           const std::vector<std::filesystem::path>& guarded)
{
   std::filesystem::path game = checked_folder(folder, guarded);
   std::vector<std::filesystem::path> files = files_in(sample.folder);
   std::erase(files, std::filesystem::path(kFile));

   for (const std::filesystem::path& file : files)
   {
      copy_whole_file(sample.folder / file, game / file);
   }

   Moved moved;

   for (const Shared& shared : sample.shared)
   {
      std::vector<std::string> names = shared.from.files();
      std::vector<std::filesystem::path> copies = templates::apply(shared.from, game / shared.to);

      for (size_t i = 0; i < names.size(); i++)
      {
         moved.emplace(full_path(shared.from.folder / names[i]), copies[i]);
      }
   }

   for (const std::filesystem::path& file : files)
   {
      if (file.extension() == kJson)
      {
         rewrite(game, file, moved, sample.folder);
      }
   }

   std::filesystem::path project = game / templates::kProjectFile;
   rename(project, sample, name.empty() ? game.filename().string() : name);
   build_usage::keep_effect_items(project, game);

   if (std::vector<std::string> problems = outside_paths(game); !problems.empty())
   {
      throw DocumentError(message("the copy of ", sample.id, " in ", game.string(), " still leads out of its folder: ",
                                  join(problems, "; ")));
   }

   return project;
}

std::vector<std::string> outside_paths(const std::filesystem::path& given)
{
   std::filesystem::path game = full_path(given);
   std::vector<std::string> problems;

   for (const std::filesystem::path& file : files_in(game))
   {
      std::string name = file.generic_string();

      if (std::ranges::find(kSources, file.extension().string()) != kSources.end())
      {
         for (const std::string& included : leaving_includes(game, file))
         {
            problems.push_back(message(name, ": #include \"", included, "\" leads out of the game folder"));
         }
      }

      if (file.extension() != kJson)
      {
         continue;
      }

      try
      {
         for (const std::string& path : leaving(game, file))
         {
            problems.push_back(message(name, ": ", path, " leads out of the game folder"));
         }
      }
      catch (const StudioError& e)
      {
         problems.push_back(message(name, ": cannot read it (", e.what(), ")"));
      }
   }

   try
   {
      json::Value libraries = json::load(game / templates::kProjectFile).get("libraries", json::Array());

      for (const json::Value& library : libraries.array() != nullptr ? *libraries.array() : json::Array{libraries})
      {
         if (library.text() == nullptr || !contains(kLibraries, *library.text()))
         {
            problems.push_back(message(templates::kProjectFile, ": library ", json::repr(library),
                                       " is not one the engine links for any game (", join(kLibraries, ", "), ")"));
         }
      }
   }
   catch (const StudioError&)
   {
      problems.push_back(message(templates::kProjectFile, ": missing or unreadable"));
   }

   return problems;
}

} // namespace jasper::samples
