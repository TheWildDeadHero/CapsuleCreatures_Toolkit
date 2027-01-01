/// @file
/// See world.h.
#include "worlds/world.h"

#include <algorithm>
#include <system_error>

#include "compilers/encounter_compiler.h"
#include "compilers/map_compiler.h"
#include "compilers/tileset_compiler.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"
#include "worlds/battle_targets.h"
#include "tilesets/tileset_edits.h"
#include "worlds/map_dictionary.h"
#include "worlds/map_format.h"
#include "worlds/world_regions.h"

namespace jasper
{

namespace
{

/// Compiled maps kept, the most recently used: a large world has hundreds.
constexpr size_t kMapCacheSize = 8;

/// Where the start position lands on the first map of a world, x and y.
constexpr int kNewStart = 3;

/// Runs a compile, turning a broken manifest into a message.
template <typename T, typename Compile>
Compiled<T> attempt(const Compile& compile)
{
   try
   {
      return {std::make_shared<const T>(compile()), std::nullopt};
   }
   catch (const StudioError& e)
   {
      return {nullptr, e.what()};
   }
}

/// The "name" of every object of a list.
std::vector<std::string> names_in(const json::Array* listed)
{
   std::vector<std::string> names;

   if (listed != nullptr)
   {
      for (const json::Object* entry : listed->objects())
      {
         names.push_back(entry->text_or("name", "?"));
      }
   }

   return names;
}

json::Object new_map(const std::string& name, const std::vector<std::string>& tilesets)
{
   json::Array layers;
   json::Array border;

   for (const LayerSpec& layer : kDefaultLayers)
   {
      layers.add(json::Object{{"bg", layer.bg}, {"priority", layer.priority}, {"content", kLayerContent},
                              {"purpose", layer.purpose}});
      border.add(json::Array::repeat(nullptr, 1));
   }

   return {
      {"schema", kMapSchema},
      {"id", name},
      {"tilesets", json::Array::of(tilesets)},
      {"layers", std::move(layers)},
      {"metatiles", json::Array()},
      {"chunks", json::Array()},
      {"border", json::Object{{"size", json::Array{1, 1}}, {"layers", std::move(border)}}},
   };
}

json::Object new_tileset(const std::string& name)
{
   return {{"schema", kTilesetSchema}, {"id", name}, {"sheets", json::Array()}, {"metatiles", json::Array()}};
}

} // namespace

World::World(const std::filesystem::path& path, std::shared_ptr<Workspace> workspace)
   : workspace_(std::move(workspace)), file_(opened(path, kWorldSchema))
{
}

World::World(std::unique_ptr<Document> file) : file_(std::move(file))
{
}

Document& World::file()
{
   return *file_;
}

const Document& World::file() const
{
   return *file_;
}

std::vector<std::string> World::tileset_names() const
{
   return names("tilesets");
}

std::vector<std::string> World::map_names() const
{
   return names("maps");
}

std::vector<std::string> World::behavior_names() const
{
   return names_in(file_->data().array("behaviors"));
}

bool World::dirty() const
{
   return file_->dirty() ||
          std::any_of(documents_.begin(), documents_.end(), [](const auto& entry) { return entry.second->dirty(); });
}

// -- documents --------------------------------------------------------------------------------------------------------

Document& World::map(const std::string& name)
{
   return document("maps", name, kMapSchema);
}

Document& World::tileset(const std::string& name)
{
   return document("tilesets", name, kTilesetSchema);
}

std::optional<std::string> World::map_problem(const std::string& name)
{
   try
   {
      map(name);
      return std::nullopt;
   }
   catch (const StudioError& e)
   {
      return e.what();
   }
}

std::vector<std::string> World::metatile_names(const std::string& tileset_name)
{
   if (!contains(tileset_names(), tileset_name))
   {
      return {};
   }

   try
   {
      return names_in(tileset(tileset_name).data().array("metatiles"));
   }
   catch (const StudioError&)
   {
      return {};
   }
}

std::vector<std::string> World::tilesets_of(const json::Object& map_data) const
{
   std::vector<std::string> known = tileset_names();
   std::vector<std::string> used = map_dictionary::tilesets(map_data, known);
   std::erase_if(used, [&](const std::string& name) { return !contains(known, name); });
   return used;
}

std::vector<std::string> World::save_all()
{
   for (const auto& [path, document] : documents_)
   {
      if (document->dirty())
      {
         document->save();
      }
   }

   if (!file_->dirty())
   {
      return {};
   }

   battle_targets::Names before = battle_targets::saved_names(file_->path());
   file_->save();
   return battle_targets::follow(file_->path(), workspace_.get(), before, battle_targets::saved_names(file_->path()));
}

std::string World::new_file(std::string_view kind, const std::string& name) const
{
   if (name.empty() || name.find_first_of("/\\:") != std::string::npos)
   {
      throw DocumentError("names have no '/', '\\' or ':'");
   }

   if (contains(names(kind), name))
   {
      throw DocumentError(message("the world already has a ", kind.substr(0, kind.size() - 1), " ", json::repr(name)));
   }

   return message(kind, "/", name, ".json");
}

void World::check_free(const std::string& relative) const
{
   if (is_taken(resolve(relative)))
   {
      throw DocumentError(relative + " already exists");
   }
}

Document& World::add_map(const std::string& name, const std::vector<std::string>& tilesets, const GroupPath& group,
                         const std::string& subregion)
{
   std::string relative = new_file("maps", name);
   std::vector<std::string> known = tileset_names();

   for (const std::string& wanted : tilesets)
   {
      if (!contains(known, wanted))
      {
         throw DocumentError("the world has no tileset " + json::repr(wanted));
      }
   }

   check_free(relative);

   file_->edit("Add map", [&]
   {
      json::Object& world = file_->edit_data();
      world.child_or_new("maps").set(name, relative);

      if (world.child("start") == nullptr)
      {
         world.set("start", json::Object{{"map", name}, {"x", kNewStart}, {"y", kNewStart}, {"facing", "down"}});
      }

      if (!group.empty())
      {
         map_groups::move_map(world, name, group);
      }

      world_regions::place_new_map(world, name, subregion);
   });

   return start_document(new_map(name, tilesets), resolve(relative), kMapSchema);
}

Document& World::encounter_file(const std::filesystem::path& path)
{
   if (auto found = documents_.find(path); found != documents_.end())
   {
      return *found->second;
   }

   if (is_there(path))
   {
      return *(documents_[path] = opened(path, encounter_compiler::kSchema));
   }

   std::string name = path.filename().string();
   json::Object empty = {{"schema", encounter_compiler::kSchema}, {"id", name.substr(0, name.find('.'))},
                         {"tables", json::Array()}};
   return start_document(std::move(empty), path, encounter_compiler::kSchema);
}

const std::shared_ptr<Workspace>& World::workspace() const
{
   return workspace_;
}

bool World::is_taken(const std::filesystem::path& path) const
{
   return documents_.contains(path) || is_there(path);
}

Document& World::adopt(json::Object data, const std::filesystem::path& path, std::string_view schema)
{
   if (is_taken(path))
   {
      throw DocumentError(path.filename().string() + " already exists");
   }

   return start_document(std::move(data), path, schema);
}

bool World::is_free_for_encounters(const std::filesystem::path& path) const
{
   auto found = documents_.find(path);
   return !is_there(path) && (found == documents_.end() || found->second->data().objects("tables").empty());
}

std::string World::state() const
{
   std::string state;

   for (const auto& [path, document] : all_documents())
   {
      state += message(path.string(), ":", document->revision(), ",");
   }

   return state;
}

Document& World::add_tileset(const std::string& name)
{
   std::string relative = new_file("tilesets", name);
   check_free(relative);
   file_->edit("Add tileset", [&] { file_->edit_data().child_or_new("tilesets").set(name, relative); });
   return start_document(new_tileset(name), resolve(relative), kTilesetSchema);
}

std::vector<std::string> World::edit_tileset(const std::string& label, const std::string& name,
                                             const std::function<void(Document&)>& change)
{
   Document& document = tileset(name);
   std::vector<std::string> before = metatile_names(name);
   std::vector<std::string> followed;

   EditGroup::run([&]
   {
      document.edit(label, [&] { change(document); });

      if (metatile_names(name) == before)
      {
         return;
      }

      for (const std::string& map_name : map_names())
      {
         if (map_problem(map_name) || !map_dictionary::uses_all(map(map_name).data()))
         {
            continue;
         }

         Document& follower = map(map_name);
         follower.edit("Follow tileset", [&]
         {
            if (map_dictionary::follow(follower.edit_data(), name, before,
                                       [this](const std::string& other) { return metatile_names(other); }))
            {
               followed.push_back(map_name);
            }
         });
      }
   });

   return followed;
}

std::vector<std::string> World::rename_metatile(const std::string& tileset_name, const std::string& old_name,
                                                const std::string& new_name)
{
   Document& document = tileset(tileset_name);
   std::string listed = message(tileset_name, "/", old_name);
   std::string renamed = message(tileset_name, "/", new_name);
   std::vector<std::string> changed;

   EditGroup::run([&]
   {
      document.edit("Rename metatile", [&]
      {
         tileset_edits::rename_metatile(document.edit_data(), old_name, new_name);
      });

      for (const std::string& name : map_names())
      {
         const json::Array* names_used = map_problem(name) ? nullptr : map(name).data().array("metatiles");

         if (names_used == nullptr || !names_used->contains(listed))
         {
            continue;
         }

         Document& user = map(name);
         user.edit("Rename metatile", [&] { map_dictionary::rename_metatile(user.edit_data(), listed, renamed); });
         changed.push_back(name);
      }
   });

   return changed;
}

std::vector<std::string> World::companions(const std::string& tileset_name)
{
   std::map<std::vector<std::string>, int> counts;

   for (const std::string& name : map_names())
   {
      if (!map_problem(name))
      {
         std::vector<std::string> uses = tilesets_of(map(name).data());
         counts[uses] += contains(uses, tileset_name) ? 1 : 0;
      }
   }

   // Of the lists used as often, always the same one: the first in order.
   auto most = std::ranges::max_element(counts, {}, [](const auto& entry) { return entry.second; });
   return most != counts.end() && most->second > 0 ? most->first : std::vector<std::string>{tileset_name};
}

std::vector<std::string> World::names(std::string_view kind) const
{
   const json::Object* listed = file_->data().child(kind);
   return listed != nullptr ? listed->keys() : std::vector<std::string>();
}

std::filesystem::path World::resolve(const std::string& relative) const
{
   return full_path(file_->path().parent_path() / relative);
}

Document& World::document(std::string_view kind, const std::string& name, std::string_view schema)
{
   const json::Object* listed = file_->data().child(kind);
   const std::string* relative = listed != nullptr ? listed->text(name) : nullptr;

   if (relative == nullptr)
   {
      // "maps" and "tilesets" without their s.
      throw DocumentError(message("the world has no ", kind.substr(0, kind.size() - 1), " ", json::repr(name)));
   }

   std::filesystem::path path = resolve(*relative);
   auto found = documents_.find(path);

   if (found != documents_.end())
   {
      return *found->second;
   }

   std::error_code unreadable;

   if (std::filesystem::exists(path, unreadable))
   {
      return *(documents_[path] = opened(path, schema));
   }

   // Listed but never written (an earlier save failed): it starts empty and is written with the next save.
   return start_document(schema == kMapSchema ? new_map(name, {}) : new_tileset(name), path, schema);
}

Document& World::start_document(json::Object data, const std::filesystem::path& path, std::string_view schema)
{
   auto started = std::make_shared<Document>(std::move(data), path, schema);
   started->mark_unsaved();
   started = workspace_ != nullptr ? workspace_->adopt(started) : started;
   return *(documents_[path] = std::move(started));
}

std::shared_ptr<Document> World::opened(const std::filesystem::path& path, std::string_view schema) const
{
   return workspace_ != nullptr ? workspace_->open(path, schema) : Document::open(path, schema);
}

Document& World::linked(const std::filesystem::path& path, std::string_view schema)
{
   if (auto found = documents_.find(path); found != documents_.end())
   {
      return *found->second;
   }

   return *(documents_[path] = opened(path, schema));
}

Document& World::start_undoable(json::Object data, const std::filesystem::path& path, std::string_view schema)
{
   Document& made = adopt(std::move(data), path, schema);

   if (std::shared_ptr<EditGroup> group = EditGroup::current())
   {
      std::shared_ptr<Document> kept = documents_.at(path);
      auto take_out = [this, path, kept]
      {
         documents_.erase(path);

         if (workspace_ != nullptr)
         {
            workspace_->forget(*kept);
         }
      };
      group->on_rollback(take_out);
      group->on_undo(take_out);
      group->on_redo([this, path, kept]
      {
         documents_[path] = workspace_ != nullptr ? workspace_->adopt(kept) : kept;
      });
   }

   return made;
}

std::map<std::filesystem::path, std::shared_ptr<Document>> World::all_documents() const
{
   std::map<std::filesystem::path, std::shared_ptr<Document>> all = documents_;
   all[file_->path()] = file_;

   for (const std::shared_ptr<Document>& one : workspace_ != nullptr ? workspace_->documents()
                                                                     : std::vector<std::shared_ptr<Document>>())
   {
      all.try_emplace(one->path(), one);
   }

   return all;
}

ManifestSources World::sources() const
{
   ManifestSources made;

   for (const auto& [path, document] : all_documents())
   {
      made.documents.emplace(path, document->data());
   }

   return made;
}

// -- compiling --------------------------------------------------------------------------------------------------------

Compiled<Tileset> World::compiled_tileset(const std::string& name)
{
   auto kept = tileset_cache_.find(name);

   // Only compiles that went through are kept, so the tileset's file could be read.
   if (kept != tileset_cache_.end() && kept->second.key == tileset_key(name, *kept->second.result.value))
   {
      return kept->second.result;
   }

   auto result = attempt<Tileset>([&]
   {
      const Document& source = tileset(name);
      return tileset_compiler::compile(name, source.path(), source.data(), source.pending_images());
   });

   // A failed compile may be waiting for an image to be fixed, so it is not kept.
   if (result.value == nullptr)
   {
      tileset_cache_.erase(name);
   }
   else
   {
      tileset_cache_[name] = {name, tileset_key(name, *result.value), result};
   }

   return result;
}

std::shared_ptr<const WorldTree> World::tree()
{
   if (!tree_cache_ || tree_cache_->revision != file_->revision())
   {
      tree_cache_ = {file_->revision(), WorldTree::read(file_->data(), map_names())};
   }

   return tree_cache_->tree;
}

json::Object World::resolved_map(const std::string& name)
{
   std::shared_ptr<const WorldTree> levels = tree();
   const Document& source = map(name);
   return levels != nullptr ? levels->resolved_map(name, source.data(), source.path(), file_->path()) : source.data();
}

std::vector<RuleValue> World::map_rules(const std::string& name)
{
   std::shared_ptr<const WorldTree> levels = tree();
   return levels != nullptr ? levels->rules_of(name, map(name).data()) : std::vector<RuleValue>();
}

std::optional<std::string> World::problem()
{
   try
   {
      tree();
   }
   catch (const StudioError& e)
   {
      return e.what();
   }

   for (const std::string& name : map_names())
   {
      std::optional<std::string> found = map_problem(name);

      if (!found)
      {
         found = compiled_map(name).error;
      }

      if (found)
      {
         return found;
      }
   }

   return std::nullopt;
}

Compiled<CompiledMap> World::compiled_map(const std::string& name)
{
   const Document& source = map(name);
   map_compiler::Tilesets tilesets;
   std::string key = message(source.revision(), "|", file_->revision());

   for (const std::string& used : distinct(tilesets_of(source.data())))
   {
      Compiled<Tileset> compiled = compiled_tileset(used);

      if (compiled.error)
      {
         // The engine resolves the tree before it reads a tileset, so the tree's errors come first.
         std::optional<std::string> earlier = attempt<json::Object>([&] { return resolved_map(name); }).error;
         return {nullptr, earlier ? earlier : compiled.error};
      }

      tilesets.emplace(used, compiled.value);
      key += "|" + tileset_key(used, *compiled.value);
   }

   auto kept =
      std::find_if(map_cache_.begin(), map_cache_.end(), [&](const auto& entry) { return entry.name == name; });

   if (kept != map_cache_.end())
   {
      // The newest goes to the end; an outdated one is dropped.
      std::rotate(kept, kept + 1, map_cache_.end());

      if (map_cache_.back().key == key)
      {
         return map_cache_.back().result;
      }

      map_cache_.pop_back();
   }

   auto result = attempt<CompiledMap>([&]
   {
      return map_compiler::compile(name, resolved_map(name), tilesets, world_rules::read(file_->data()));
   });

   map_cache_.push_back({name, key, result});

   if (map_cache_.size() > kMapCacheSize)
   {
      map_cache_.erase(map_cache_.begin());
   }

   return result;
}

Compiled<CompiledMap> World::compiled_preview(const std::string& name, const std::vector<std::string>& context)
{
   Compiled<Tileset> own = compiled_tileset(name);

   if (own.value == nullptr)
   {
      return {nullptr, own.error};
   }

   std::vector<std::string> loaded = {name};
   map_compiler::Tilesets tilesets = {{name, own.value}};

   if (own.value->place)
   {
      std::vector<std::string> wanted = context;
      wanted.push_back(name);
      loaded.clear();

      for (const std::string& other : distinct(wanted))
      {
         Compiled<Tileset> compiled = compiled_tileset(other);

         if (compiled.value != nullptr && compiled.value->place)
         {
            loaded.push_back(other);
            tilesets.emplace(other, compiled.value);
         }
      }
   }

   json::Array metatiles;

   for (const auto& [metatile, definition] : own.value->metatiles)
   {
      metatiles.add(message(name, "/", metatile));
   }

   json::Object preview = {
      {"schema", kMapSchema}, {"tilesets", json::Array::of(loaded)}, {"metatiles", std::move(metatiles)},
   };

   return attempt<CompiledMap>([&]
   {
      return map_compiler::compile(name + " preview", preview, tilesets, world_rules::read(file_->data()));
   });
}

std::string World::tileset_key(const std::string& name)
{
   Compiled<Tileset> compiled = compiled_tileset(name);
   return compiled.value != nullptr ? tileset_key(name, *compiled.value) : name + ": broken";
}

std::string World::tileset_key(const std::string& name, const Tileset& compiled)
{
   std::string key = message(name, ":", tileset(name).revision(), ":");

   for (const std::filesystem::path& image : compiled.files)
   {
      // A missing image has a time of its own, so the key changes when it is put back.
      std::error_code missing;
      auto time = std::filesystem::last_write_time(image, missing);
      key += missing ? "none," : message(static_cast<int64_t>(time.time_since_epoch().count()), ",");
   }

   return key;
}

} // namespace jasper
