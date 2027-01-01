/// @file
/// See world_import.h.
#include "games/world_import.h"

#include <algorithm>
#include <map>
#include <optional>
#include <set>

#include "compilers/encounter_compiler.h"
#include "compilers/movement_rules.h"
#include "documents/document_images.h"
#include "errors.h"
#include "files.h"
#include "games/imported_parts.h"
#include "json/json_text.h"
#include "text.h"
#include "world_edits/field_edits.h"
#include "worlds/map_cells.h"
#include "worlds/map_dictionary.h"
#include "worlds/map_format.h"
#include "worlds/map_groups.h"
#include "worlds/world.h"
#include "worlds/world_regions.h"

namespace jasper::world_import
{

namespace
{

using imported_parts::NewFile;
using imported_parts::NewMap;
using imported_parts::NewMaps;

/// The number a name that is taken gets first.
constexpr int kFirstNumber = 2;

constexpr const char* kMaps = "maps";
constexpr const char* kTilesets = "tilesets";
constexpr const char* kSheets = "sheets";
constexpr const char* kImage = "image";
constexpr const char* kTags = "tags";
constexpr const char* kBehaviors = "behaviors";
constexpr const char* kModes = "vehicle_classes";
constexpr const char* kMetatiles = "metatiles";
constexpr const char* kStart = "start";

/// Where the world starts on a map without a cell the walker can stand on, x and y.
constexpr int kFallbackStart = 3;

/// The part of a "tileset/metatile" name after the tileset.
std::string metatile_of(const std::string& name)
{
   return split_once(name, '/').second;
}

/// Whether two images hold the same pixels; two that can't be read do too.
bool is_same_image(const std::optional<PixelImage>& a, const std::optional<PixelImage>& b)
{
   return a.has_value() == b.has_value() && (!a || (a->w == b->w && a->h == b->h && a->rgba == b->rgba));
}

/// A tileset's content, without its name, its notes and its images.
json::Object content_of(const Document& tileset)
{
   json::Object data = tileset.data();
   data.remove("id");
   data.remove("editor");
   json::Array* sheets = data.edit_array(kSheets);

   for (size_t i = 0; sheets != nullptr && i < sheets->size(); i++)
   {
      json::Object* sheet = sheets->edit(i).edit_object();

      if (sheet != nullptr && sheet->contains(kImage))
      {
         sheet->set(kImage, "");
      }
   }

   return data;
}

bool is_same_tileset(const Document& a, const Document& b)
{
   if (content_of(a) != content_of(b))
   {
      return false;
   }

   // With the same content, both have the same sheets.
   std::vector<const json::Object*> own = a.data().objects(kSheets);
   std::vector<const json::Object*> theirs = b.data().objects(kSheets);

   for (size_t i = 0; i < own.size(); i++)
   {
      if (own[i]->contains(kImage) &&
          !is_same_image(document_images::read(a, own[i]->text_or(kImage, "")),
                         document_images::read(b, theirs[i]->text_or(kImage, ""))))
      {
         return false;
      }
   }

   return true;
}

/// A name neither the world nor a file in the usual place has.
std::string free_name(const World& world, const std::string& name, const std::set<std::string>& taken,
                      const std::string& folder)
{
   std::string free = name;

   for (int number = kFirstNumber; taken.contains(free) || is_there(world.resolve(message(folder, "/", free, ".json")));
        number++)
   {
      free = message(name, "_", number);
   }

   return free;
}

/// The world's behaviors by name.
std::map<std::string, json::Object> behaviors_by_name(const World& world)
{
   std::map<std::string, json::Object> found;

   for (const json::Object* behavior : world.file().data().objects(kBehaviors))
   {
      found.insert_or_assign(behavior->text_or("name", ""), *behavior);
   }

   return found;
}

/// What the levels of a world do, or nothing when they are damaged.
std::optional<std::vector<std::vector<int>>> levels_of(const World& world)
{
   try
   {
      std::vector<std::vector<int>> levels;

      for (const Elevation& level : Elevation::read(world.file().data()))
      {
         levels.push_back({level.meets, level.keeps ? 1 : 0, level.priority});
      }

      return levels;
   }
   catch (const StudioError&)
   {
      return std::nullopt;
   }
}

/// Adds the names a list lacks.
void add_missing(std::vector<std::string>& names, const std::vector<std::string>& wanted,
                 const std::vector<std::string>& known)
{
   for (const std::string& name : wanted)
   {
      if (!contains(known, name) && !contains(names, name))
      {
         names.push_back(name);
      }
   }
}

/// The tilesets to bring: those asked for, then those the maps draw from.
std::vector<std::string> needed_tilesets(World& source, const std::vector<std::string>& maps,
                                         const std::vector<std::string>& tilesets)
{
   std::vector<std::string> known = source.tileset_names();
   std::vector<std::string> needed = tilesets;

   for (const std::string& name : maps)
   {
      const json::Object& map = source.map(name).data();
      std::vector<std::string> drawn = map_dictionary::tilesets(map, known);
      needed.insert(needed.end(), drawn.begin(), drawn.end());

      for (const std::string& metatile : map.texts(kMetatiles))
      {
         if (std::string tileset = map_dictionary::tileset_of(metatile); contains(known, tileset))
         {
            needed.push_back(tileset);
         }
      }
   }

   return distinct(needed);
}

void plan_tilesets(Plan& plan, World& world, World& source, const std::vector<std::string>& names)
{
   std::vector<std::string> own = world.tileset_names();
   std::set<std::string> taken(own.begin(), own.end());

   for (const std::string& name : names)
   {
      bool is_known = contains(own, name);

      if (is_known && is_same_tileset(world.tileset(name), source.tileset(name)))
      {
         plan.tilesets.push_back({name, name, true});
         plan.notes.push_back(message("tileset ", name, ": the world already has the same one; reused"));
         continue;
      }

      std::string free = free_name(world, name, taken, kTilesets);

      if (is_known)
      {
         plan.notes.push_back(message("tileset ", name, ": the world has a different ", json::repr(name),
                                      "; imported as ", json::repr(free)));
      }

      taken.insert(free);
      plan.tilesets.push_back({name, free, false});
   }
}

void plan_maps(Plan& plan, const World& world, const std::vector<std::string>& names)
{
   std::vector<std::string> own = world.map_names();
   std::set<std::string> taken(own.begin(), own.end());

   for (const std::string& name : names)
   {
      std::string free = free_name(world, name, taken, kMaps);

      if (free != name)
      {
         plan.notes.push_back(message("map ", name, ": the world already has a map ", json::repr(name),
                                      "; imported as ", json::repr(free)));
      }

      taken.insert(free);
      plan.maps.push_back({name, free});
   }
}

/// Plans the behaviors the maps' cells use, and the modes those let in.
void plan_behaviors(Plan& plan, const World& world, const World& source, const std::vector<std::string>& used)
{
   std::map<std::string, json::Object> own = behaviors_by_name(world);
   std::map<std::string, json::Object> theirs = behaviors_by_name(source);
   std::vector<std::string> modes = VehicleClass::names(world.file().data());

   for (const std::string& name : used)
   {
      auto theirs_at = theirs.find(name);
      json::Object behavior = theirs_at != theirs.end() ? theirs_at->second : json::Object{{"name", name}};

      if (auto mine = own.find(name); mine != own.end())
      {
         if (behavior != mine->second)
         {
            plan.notes.push_back(message("behavior ", name,
                                         ": kept this world's definition (the source's differs)"));
         }

         continue;
      }

      plan.behaviors.push_back(name);
      add_missing(plan.modes, behavior.texts("passable"), modes);
   }

   if (size_t count = modes.size() + plan.modes.size(); count > static_cast<size_t>(VehicleClass::kMaxClasses))
   {
      throw DocumentError(message("the world would need ", count, " vehicle classes; at most ",
                                  VehicleClass::kMaxClasses));
   }

   if (world.behavior_names().size() + plan.behaviors.size() > static_cast<size_t>(kMaxBehaviors))
   {
      throw DocumentError(message("the world would have more than ", kMaxBehaviors, " behaviors"));
   }
}

/// Lists the additions of a plan, each with what they are.
std::vector<std::pair<std::string, const std::vector<std::string>*>> additions(const Plan& plan)
{
   return {{"behaviors", &plan.behaviors}, {"vehicle classes", &plan.modes}, {"map tags", &plan.map_tags},
           {"object kinds", &plan.object_kinds}};
}

// -- making -----------------------------------------------------------------------------------------------------------

/// A tileset to add, with its images in the order of the sheets that have one.
struct NewTileset
{
   struct Image
   {
      size_t sheet;
      std::string stem;
      PixelImage image;
   };

   std::string name;
   json::Object data;
   std::vector<Image> images;
};

NewTileset new_tileset(const Document& source, const TilesetPlan& plan)
{
   NewTileset made = {plan.new_name, source.data(), {}};
   made.data.set("id", plan.new_name);
   json::Array* sheets = made.data.edit_array(kSheets);

   for (size_t i = 0; sheets != nullptr && i < sheets->size(); i++)
   {
      json::Object* sheet = sheets->edit(i).edit_object();
      const std::string* path = sheet != nullptr ? sheet->text(kImage) : nullptr;

      if (path == nullptr)
      {
         continue;
      }

      std::optional<PixelImage> image = document_images::read(source, *path);

      if (!image)
      {
         throw DocumentError(message("tileset ", plan.name, ": cannot read the sheet image ", *path));
      }

      made.images.push_back({i, std::filesystem::path(*path).stem().string(), std::move(*image)});
      sheet->remove(kImage);
   }

   return made;
}

void adopt(World& world, NewTileset made)
{
   std::filesystem::path path = world.resolve(message(kTilesets, "/", made.name, ".json"));

   // The images get their names in a draft, as undo must not take them from the tileset.
   Document draft(std::move(made.data), path, kTilesetSchema);

   draft.edit("Import", [&]
   {
      for (const NewTileset::Image& one : made.images)
      {
         std::string relative = document_images::unique_path(draft, kSheets, one.stem);
         draft.add_image(relative, one.image);
         draft.edit_data().edit_array(kSheets)->edit(one.sheet).edit_object()->set(kImage, relative);
      }
   });

   Document& document = world.adopt(draft.data(), path, kTilesetSchema);

   for (const auto& [relative, image] : draft.pending_images())
   {
      document.add_image(relative, image);
   }
}

NewMap new_map(World& source, const MapPlan& plan, const std::map<std::string, std::string>& new_names)
{
   NewMap made = {plan.name, plan.new_name, source.map(plan.name).data()};
   auto renamed = [&](const std::string& tileset)
   {
      auto found = new_names.find(tileset);
      return found != new_names.end() ? found->second : tileset;
   };

   made.data.set("id", plan.new_name);

   if (!map_dictionary::uses_all(made.data))
   {
      json::Array metatiles;

      for (const std::string& name : made.data.texts(kMetatiles))
      {
         metatiles.add(message(renamed(map_dictionary::tileset_of(name)), "/", metatile_of(name)));
      }

      made.data.set(kMetatiles, std::move(metatiles));
   }

   if (made.data.array(kTilesets) != nullptr)
   {
      json::Array tilesets;

      for (const std::string& name : made.data.texts(kTilesets))
      {
         tilesets.add(renamed(name));
      }

      made.data.set(kTilesets, std::move(tilesets));
   }

   // A map without behaviors has the first one of its world.
   if (!made.data.get(kBehaviors).is_truthy())
   {
      made.data.set(kBehaviors, json::Array::of(map_dictionary::behaviors(made.data, source.behavior_names())));
   }

   return made;
}

/// The first painted cell of a map that is not blocked.
Cell free_cell(const json::Object& map)
{
   for (const json::Object* chunk : map_cells::chunks(map))
   {
      Cell corner = map_cells::position(*chunk);

      for (Cell cell : CellArea{corner.x * kChunk, corner.y * kChunk, kChunk, kChunk}.cells())
      {
         std::optional<int64_t> attributes = map_cells::attribute_in(chunk, cell);

         if (attributes && attribute_cell::get(*attributes, AttributeField::Collision) == 0)
         {
            return cell;
         }
      }
   }

   return {kFallbackStart, kFallbackStart};
}

/// Adds the behaviors and movement modes of a plan, as the other world has them.
void add_behaviors(json::Object& data, const World& source, const Plan& plan)
{
   if (!plan.modes.empty())
   {
      const json::Object& theirs = source.file().data();
      std::vector<std::string> names = VehicleClass::names(theirs);
      const json::Array* listed = theirs.array(kModes);
      json::Array modes = data.array(kModes) != nullptr && !data.array(kModes)->empty()
                             ? *data.array(kModes)
                             : json::Array::of(VehicleClass::names(data));

      for (const std::string& name : plan.modes)
      {
         int place = listed != nullptr ? index_of(names, name) : -1;
         modes.add(place >= 0 ? (*listed)[static_cast<size_t>(place)] : json::Value(name));
      }

      data.set(kModes, std::move(modes));
   }

   if (plan.behaviors.empty())
   {
      return;
   }

   std::map<std::string, json::Object> theirs = behaviors_by_name(source);

   if (!data.contains(kBehaviors))
   {
      data.set(kBehaviors, json::Array{json::Object{{"name", kDefaultBehavior}}});
   }

   json::Array& behaviors = data.array_or_new(kBehaviors);

   for (const std::string& name : plan.behaviors)
   {
      auto found = theirs.find(name);
      behaviors.add(found != theirs.end() ? found->second : json::Object{{"name", name}});
   }
}

/// Lists the new files in the world, the maps in groups as in the other world.
void list_files(json::Object& data, const World& source, const std::vector<NewTileset>& tilesets, const NewMaps& maps)
{
   for (const NewTileset& tileset : tilesets)
   {
      data.child_or_new(kTilesets).set(tileset.name, message(kTilesets, "/", tileset.name, ".json"));
   }

   for (const NewMap& map : maps)
   {
      data.child_or_new(kMaps).set(map.name, message(kMaps, "/", map.name, ".json"));
   }

   for (const NewMap& map : maps)
   {
      std::optional<GroupPath> group = map_groups::group_of(source.file().data(), map.old_name);

      if (group)
      {
         for (size_t depth = 1; depth <= group->size(); depth++)
         {
            GroupPath path(group->begin(), group->begin() + static_cast<std::ptrdiff_t>(depth));

            if (!map_groups::is_group(data, path))
            {
               map_groups::add(data, {path.begin(), path.end() - 1}, path.back());
            }
         }

         map_groups::move_map(data, map.name, *group);
      }

      // In a world with a worlds tree every map has its place.
      world_regions::place_new_map(data, map.name, "");
   }

   if (data.child(kStart) == nullptr && !maps.empty())
   {
      Cell cell = free_cell(maps.front().data);
      data.set(kStart, json::Object{{"map", maps.front().name}, {"x", cell.x}, {"y", cell.y}, {"facing", "down"}});
   }
}

} // namespace

Plan plan(World& world, World& source, const std::vector<std::string>& maps, const std::vector<std::string>& tilesets)
{
   if (world.file().path() == source.file().path())
   {
      throw DocumentError("that is the world already open");
   }

   std::vector<std::string> unknown;
   add_missing(unknown, maps, source.map_names());
   add_missing(unknown, tilesets, source.tileset_names());

   if (!unknown.empty())
   {
      throw DocumentError("the source world has no map or tileset " + json::repr(unknown.front()));
   }

   Plan plan;
   std::vector<std::string> used;
   plan_tilesets(plan, world, source, needed_tilesets(source, maps, tilesets));
   plan_maps(plan, world, maps);

   for (const std::string& name : maps)
   {
      std::vector<std::string> named = map_dictionary::behaviors(source.map(name).data(), source.behavior_names());
      used.insert(used.end(), named.begin(), named.end());
   }

   plan_behaviors(plan, world, source, distinct(used));
   std::vector<std::string> tags = field_edits::names(world.file().data(), field_edits::kMapTags);
   std::vector<std::string> kinds = field_edits::names(world.file().data(), field_edits::kObjectKinds);

   for (const std::string& name : maps)
   {
      const json::Object& map = source.map(name).data();
      std::vector<std::string> named;

      for (const json::Object* object : map.objects("objects"))
      {
         if (const std::string* kind = object->text("kind"))
         {
            named.push_back(*kind);
         }
      }

      add_missing(plan.map_tags, map.texts(kTags), tags);

      // In a worlds tree a map's tags may take the place of its levels'.
      if (const json::Object* levels = map.child(kTags))
      {
         add_missing(plan.map_tags, levels->texts("replace"), tags);
      }

      add_missing(plan.object_kinds, named, kinds);
   }

   if (!maps.empty() && levels_of(world) != levels_of(source))
   {
      plan.notes.emplace_back("elevation levels differ between the worlds (meets, on arrive or priority); this "
                              "world's are kept");
   }

   return plan;
}

std::vector<std::string> describe(const Plan& plan)
{
   std::vector<std::string> lines;

   for (const TilesetPlan& one : plan.tilesets)
   {
      std::string renamed = one.new_name != one.name ? " as " + one.new_name : "";
      lines.push_back(message("tileset ", one.name, one.is_reused ? ": already here, reused" : ": imported", renamed));
   }

   for (const MapPlan& one : plan.maps)
   {
      lines.push_back(message("map ", one.name, ": imported", one.new_name != one.name ? " as " + one.new_name : ""));
   }

   for (const auto& [what, names] : additions(plan))
   {
      if (!names->empty())
      {
         lines.push_back(message(what, " added: ", join(*names, ", ")));
      }
   }

   // The other notes repeat what the lines above say.
   for (const std::string& note : plan.notes)
   {
      if (note.find("reused") == std::string::npos && note.find("imported as") == std::string::npos)
      {
         lines.push_back(note);
      }
   }

   return lines;
}

std::vector<std::string> run(World& world, World& source, const std::vector<std::string>& maps,
                             const std::vector<std::string>& tilesets, const EngineFinder& engine)
{
   Plan plan = world_import::plan(world, source, maps, tilesets);
   std::map<std::string, std::string> new_names;
   std::vector<NewTileset> new_tilesets;
   NewMaps new_maps;
   std::vector<NewFile> encounter_files;
   std::vector<std::string> lines;

   for (const TilesetPlan& one : plan.tilesets)
   {
      new_names.emplace(one.name, one.new_name);

      if (!one.is_reused)
      {
         new_tilesets.push_back(new_tileset(source.tileset(one.name), one));
         lines.push_back(message("tileset ", one.name, one.new_name != one.name ? " as " + one.new_name : ""));
      }
   }

   for (const MapPlan& one : plan.maps)
   {
      new_maps.push_back(new_map(source, one, new_names));
      lines.push_back(message("map ", one.name, one.new_name != one.name ? " as " + one.new_name : ""));
   }

   for (const auto& [what, names] : additions(plan))
   {
      if (!names->empty())
      {
         lines.push_back(message(what, " ", join(*names, ", ")));
      }
   }

   WorldScripts::Names names = WorldScripts(world, engine).names();
   std::vector<std::string> told = {"imported: " + (lines.empty() ? "nothing new" : join(lines, "; "))};
   auto tell = [&](const std::vector<std::string>& more) { told.insert(told.end(), more.begin(), more.end()); };
   tell(plan.notes);

   world.file().edit("Import", [&]
   {
      json::Object& data = world.file().edit_data();
      add_behaviors(data, source, plan);

      for (const auto& [key, added] : {std::pair(field_edits::kMapTags, &plan.map_tags),
                                       std::pair(field_edits::kObjectKinds, &plan.object_kinds)})
      {
         for (const std::string& name : *added)
         {
            data.array_or_new(key).add(name);
         }
      }

      // What is in the world's maps already counts for the new ones' override sets.
      std::vector<std::string> kept = imported_parts::events(world, names, new_maps);
      list_files(data, source, new_tilesets, new_maps);
      tell(imported_parts::encounters(world, source, new_maps, encounter_files));
      tell(kept);
      tell(imported_parts::locations(world, source, new_maps));
   });

   // The files come last: one of the steps above may have refused the import.
   for (NewTileset& tileset : new_tilesets)
   {
      adopt(world, std::move(tileset));
   }

   for (NewFile& file : encounter_files)
   {
      world.adopt(std::move(file.data), file.path, encounter_compiler::kSchema);
   }

   for (NewMap& map : new_maps)
   {
      world.adopt(std::move(map.data), world.resolve(message(kMaps, "/", map.name, ".json")), kMapSchema);
   }

   return told;
}

} // namespace jasper::world_import
