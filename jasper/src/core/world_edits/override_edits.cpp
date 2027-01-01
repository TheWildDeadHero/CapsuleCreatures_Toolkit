/// @file
/// See override_edits.h.
#include "world_edits/override_edits.h"

#include <algorithm>
#include <regex>

#include "collections.h"
#include "drawing/map_picture.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "scripts/script_following.h"
#include "text.h"
#include "unicode.h"
#include "world_edits/world_scripts.h"
#include "worlds/world.h"

namespace jasper::override_edits
{

namespace
{

constexpr const char* kName = "name";
constexpr const char* kPersist = "persist";
constexpr const char* kValue = "value";
constexpr const char* kCell = "cell";
constexpr const char* kLayer = "layer";
constexpr const char* kMetatile = "metatile";
constexpr const char* kEntries = "entries";

constexpr size_t kMaxSets = 32;       ///< Sets of a map, as the map compiler counts them.
constexpr int64_t kMaxEntry = 0xFFFF;
constexpr int kAround = 1;            ///< Cells a picture shows around a set.

/// The words of the scripts that name a set.
const StatementName& statements()
{
   static const StatementName kStatements = {"override", {"apply", "clear"}};
   return kStatements;
}

json::Object& edit_set(json::Object& map, const std::string& name)
{
   find(map, name);
   json::Array& all = *map.edit_array(kSets);

   for (size_t i = 0; i < all.size(); i++)
   {
      const json::Object* set = all[i].object();

      if (set != nullptr && set->get(kName).is(name))
      {
         return *all.edit(i).edit_object();
      }
   }

   throw DocumentError("the map has no such override set");
}

void check_name(World& world, const std::string& name, const std::string& own = "")
{
   if (!is_identifier(name))
   {
      throw DocumentError("an override set's name is letters, digits and '_' (not starting with a digit): " +
                          json::repr(name));
   }

   if (name == own)
   {
      return;
   }

   for (const auto& [other, map] : of_world(world))
   {
      if (other == name)
      {
         throw DocumentError(message("map ", json::repr(map), " already has an override set ", json::repr(name),
                                     " (names are unique in the world)"));
      }
   }
}

/// A source of the scripts: its name and what it holds.
using Source = std::pair<std::string, std::string>;

/// The scripts' sources as they are open, or as their files are; those that can't be read are left out.
std::vector<Source> sources(const World& world, const WorldScripts& scripts)
{
   std::optional<std::filesystem::path> manifest = scripts.file();
   std::vector<Source> found;

   if (!manifest)
   {
      return found;
   }

   const std::shared_ptr<Workspace>& shared = world.workspace();
   auto open = [&](const std::filesystem::path& path) { return shared != nullptr ? shared->find(path) : nullptr; };

   try
   {
      std::shared_ptr<Document> listed = open(*manifest);

      for (const std::string& name : listed ? listed->data().texts("sources")
                                            : json::load(*manifest).texts("sources"))
      {
         std::filesystem::path path = manifest->parent_path() / name;

         if (std::shared_ptr<Document> source = open(path))
         {
            found.emplace_back(name, source->data().text_or("text", ""));
         }
         else if (is_there(path))
         {
            found.emplace_back(name, read_text_file(path));
         }
      }
   }
   catch (const StudioError&)
   {
      // The Scripts page tells what is wrong with them.
   }

   return found;
}

/// Where scripts name a set, as "source:line".
std::vector<std::string> uses(const World& world, const WorldScripts& scripts, const std::string& name)
{
   // The name is an identifier, so it holds nothing that means something else in the pattern.
   std::regex pattern(message(R"(\boverride\s+(apply|clear)\s+)", name, R"(\b)"));
   std::vector<std::string> found;

   for (const auto& [source, text] : sources(world, scripts))
   {
      for (std::sregex_iterator match(text.begin(), text.end(), pattern), end; match != end; ++match)
      {
         auto line = 1 + std::count(text.begin(), text.begin() + match->position(), '\n');
         found.push_back(message(std::filesystem::path(source).filename().string(), ":", static_cast<int64_t>(line)));
      }
   }

   return distinct(found);
}

json::Object entry_of(Cell cell, int layer, const std::optional<std::string>& metatile,
                      const std::optional<Entries>& entries)
{
   json::Object made = {{kCell, json::Array{cell.x, cell.y}}, {kLayer, layer}};

   if (!entries)
   {
      made.set(kMetatile, metatile ? json::Value(*metatile) : json::Value());
      return made;
   }

   if (entries->size() != kMetatileTiles ||
       !std::ranges::all_of(*entries, [](int64_t one) { return one >= 0 && one <= kMaxEntry; }))
   {
      throw DocumentError(message("entries are ", kMetatileTiles, " map entries 0-", kMaxEntry));
   }

   json::Array listed;
   std::ranges::for_each(*entries, [&](int64_t one) { listed.add(one); });
   made.set(kEntries, std::move(listed));
   return made;
}

bool is_at(const json::Value& entry, Cell cell, int layer)
{
   const json::Object* given = entry.object();
   return given != nullptr && cell_of(*given) == cell && layer_of(*given) == layer;
}

} // namespace

// -- reading ----------------------------------------------------------------------------------------------------------

std::vector<const json::Object*> sets(const json::Object& map)
{
   return map.objects(kSets);
}

std::vector<std::string> names(const json::Object& map)
{
   return mapped(sets(map), [](const json::Object* set) { return json::words(set->get(kName)); });
}

const json::Object& find(const json::Object& map, const std::string& name)
{
   for (const json::Object* set : sets(map))
   {
      if (set->get(kName).is(name))
      {
         return *set;
      }
   }

   std::vector<std::string> known = names(map);
   throw DocumentError(message("the map has no override set ", json::repr(name), " (sets: ",
                               known.empty() ? "none" : join(known, ", "), ")"));
}

Persistence persistence(const json::Object& set)
{
   const json::Object* given = set.child(kPersist);

   if (given == nullptr)
   {
      return {};
   }

   auto text = [&](const char* key)
   {
      const std::string* found = given->text(key);
      return found != nullptr ? std::optional(*found) : std::nullopt;
   };
   return given->contains(kFlag) ? Persistence{kFlag, text(kFlag), {}}
                                 : Persistence{kVariable, text(kVariable), given->get(kValue)};
}

std::vector<const json::Object*> cells(const json::Object& map, const std::string& name)
{
   return find(map, name).objects(kCells);
}

std::optional<Cell> cell_of(const json::Object& entry)
{
   const json::Array* at = entry.array(kCell);

   if (at == nullptr || at->size() != kPairSize || (*at)[0].integer() == nullptr || (*at)[1].integer() == nullptr)
   {
      return std::nullopt;
   }

   return Cell{static_cast<int>(*(*at)[0].integer()), static_cast<int>(*(*at)[1].integer())};
}

int layer_of(const json::Object& entry)
{
   return static_cast<int>(entry.integer(kLayer, 0));
}

std::string shown(const json::Object& entry, const std::string& nothing)
{
   const json::Value& entries = entry.get(kEntries);
   return entries.is_null() ? entry.text_or(kMetatile, nothing) : "entries " + json::repr(entries);
}

std::vector<std::pair<std::string, std::string>> of_world(World& world)
{
   std::vector<std::pair<std::string, std::string>> found;

   for (const std::string& map : world.map_names())
   {
      if (!world.map_problem(map))
      {
         for (const std::string& name : names(world.map(map).data()))
         {
            found.emplace_back(name, map);
         }
      }
   }

   return found;
}

// -- the sets ---------------------------------------------------------------------------------------------------------

void add(World& world, const std::string& map, const std::string& name, Cell cell, int layer,
         const std::optional<std::string>& metatile)
{
   json::Object& data = world.map(map).edit_data();
   check_name(world, name);

   if (sets(data).size() >= kMaxSets)
   {
      throw DocumentError(message("a map has at most ", kMaxSets, " override sets"));
   }

   data.array_or_new(kSets).add(json::Object
   {
      {kName, name}, {kCells, json::Array{entry_of(cell, layer, metatile, std::nullopt)}}});
}

void remove(World& world, WorldScripts& scripts, const std::string& map, const std::string& name)
{
   json::Object& data = world.map(map).edit_data();
   find(data, name);
   std::vector<std::string> used = uses(world, scripts, name);

   if (!used.empty())
   {
      throw DocumentError(message("scripts name override set ", json::repr(name), " (", join(used, ", "),
                                  "); change them first"));
   }

   json::Array& all = *data.edit_array(kSets);
   auto is_it = [&](const json::Value& set) { return set.object() != nullptr && set.object()->get(kName).is(name); };
   all.edit_all().erase(std::ranges::find_if(all.edit_all(), is_it));

   if (all.empty())
   {
      data.remove(kSets);
   }
}

std::vector<std::string> rename(World& world, WorldScripts& scripts, const std::string& map, const std::string& old,
                                const std::string& name)
{
   Document& document = world.map(map);
   find(document.data(), old);
   check_name(world, name, old);

   if (name == old)
   {
      return {};
   }

   document.edit("Rename override set", [&] { edit_set(document.edit_data(), old).set(kName, name); });
   std::optional<std::filesystem::path> manifest = scripts.file();

   if (uses(world, scripts, old).empty() || !manifest)
   {
      return {};
   }

   Workspace own;
   bool is_shared = world.workspace() != nullptr;
   ScriptFollowing done = script_following::follow(*manifest, is_shared ? *world.workspace() : own, scripts.keywords(),
                                                   statements(), {old, name});

   if (!is_shared)
   {
      std::ranges::for_each(done.documents, [](const std::shared_ptr<Document>& source) { source->save(); });
   }

   return done.places;
}

void set_persistence(json::Object& map, const std::string& name, const Persistence& wanted)
{
   json::Object& set = edit_set(map, name);

   if (std::ranges::find(kKinds, wanted.kind) == kKinds.end())
   {
      throw DocumentError("a set lasts " + join({kKinds.begin(), kKinds.end()}, ", "));
   }

   if (wanted.kind == kUntilLeft)
   {
      set.remove(kPersist);
      return;
   }

   if (!wanted.name || wanted.name->empty())
   {
      throw DocumentError(message("a set persisting through a ", wanted.kind, " names it"));
   }

   if (wanted.kind == kFlag)
   {
      set.set(kPersist, json::Object{{kFlag, *wanted.name}});
      return;
   }

   json::Value value = wanted.value.is_null() ? json::Value(kUsualValue) : wanted.value;
   const int64_t* number = value.integer();

   if (number == nullptr || *number < INT16_MIN || *number > INT16_MAX || *number == 0)
   {
      throw DocumentError(message("the variable's value is ", INT16_MIN, " to ", INT16_MAX,
                                  ", not 0 (clearing the set writes 0)"));
   }

   set.set(kPersist, json::Object{{kVariable, *wanted.name}, {kValue, value}});
}

// -- cells ------------------------------------------------------------------------------------------------------------

void paint(json::Object& map, const std::string& name, const std::vector<Cell>& cells, int layer,
           const std::optional<std::string>& metatile, const std::optional<Entries>& entries)
{
   std::vector<json::Value>& listed = edit_set(map, name).array_or_new(kCells).edit_all();

   for (Cell cell : cells)
   {
      json::Object made = entry_of(cell, layer, metatile, entries);
      auto known = std::ranges::find_if(listed, [&](const json::Value& one) { return is_at(one, cell, layer); });

      if (known != listed.end())
      {
         *known = std::move(made);
      }
      else
      {
         listed.emplace_back(std::move(made));
      }
   }
}

int erase(json::Object& map, const std::string& name, const std::vector<Cell>& cells, int layer)
{
   std::vector<json::Value>& listed = edit_set(map, name).array_or_new(kCells).edit_all();
   std::vector<json::Value> left = kept(listed, [&](const json::Value& one)
   {
      return std::ranges::none_of(cells, [&](Cell cell) { return is_at(one, cell, layer); });
   });

   if (left.empty() && !listed.empty())
   {
      throw DocumentError("a set keeps at least one cell (remove the set instead)");
   }

   int erased = count_of(listed) - count_of(left);
   listed = std::move(left);
   return erased;
}

// -- checks and pictures ----------------------------------------------------------------------------------------------

std::vector<std::string> problems(World& world, WorldScripts& scripts, const std::string& map)
{
   const json::Object& data = world.map(map).data();
   std::vector<std::string> found;

   if (sets(data).empty())
   {
      return found;
   }

   Compiled<CompiledMap> compiled = world.compiled_map(map);

   if (compiled.error && compiled.error->find("override set") != std::string::npos)
   {
      found.push_back("error: " + *compiled.error);
   }

   const WorldScripts::Names& known = scripts.names();

   for (const json::Object* set : sets(data))
   {
      Persistence lasts = persistence(*set);
      std::string name = json::repr(set->get(kName));
      std::string named = json::repr(lasts.name ? json::Value(*lasts.name) : json::Value());
      std::vector<std::string> declared = lasts.kind == kFlag ? known.flags : known.variable_names();

      if (lasts.kind == kUntilLeft)
      {
         continue;
      }

      if (known.problem)
      {
         found.push_back(message("warning: override set ", name, " persists through ", lasts.kind, " ", named, ", but ",
                                 *known.problem));
      }
      else if (!lasts.name || !contains(declared, *lasts.name))
      {
         found.push_back(message("warning: override set ", name, ": the scripts manifest declares no ", lasts.kind, " ",
                                 named));
      }
   }

   return found;
}

std::optional<PixelImage> picture(World& world, const std::string& map, const std::string& name, bool is_applied)
{
   Compiled<CompiledMap> compiled = world.compiled_map(map);
   std::vector<Cell> at;

   for (const json::Object* entry : cells(world.map(map).data(), name))
   {
      if (std::optional<Cell> cell = cell_of(*entry))
      {
         at.push_back(*cell);
      }
   }

   if (compiled.value == nullptr || at.empty())
   {
      return std::nullopt;
   }

   auto [left, right] = std::ranges::minmax(at, {}, &Cell::x);
   auto [top, bottom] = std::ranges::minmax(at, {}, &Cell::y);
   CellArea area = CellArea::between({left.x - kAround, top.y - kAround}, {right.x + kAround, bottom.y + kAround});
   map_picture::Changes changes;
   auto set = std::ranges::find(compiled.value->override_sets, name, &OverrideSet::name);

   if (is_applied && set != compiled.value->override_sets.end())
   {
      const auto& metatiles = compiled.value->metatiles;

      for (const OverrideCell& one : set->cells)
      {
         size_t metatile = static_cast<size_t>(one.metatile);

         std::optional<map_picture::Entries> entries = one.entries;

         if (!entries && metatile < metatiles.size())
         {
            entries = metatiles[metatile];
         }

         changes.cells.push_back({one.cell, static_cast<size_t>(one.layer), entries});
      }
   }

   return map_picture::render(*compiled.value, area, changes);
}

} // namespace jasper::override_edits
