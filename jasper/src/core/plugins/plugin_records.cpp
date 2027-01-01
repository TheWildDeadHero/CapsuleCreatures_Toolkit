/// @file
/// See plugin_records.h.
#include "plugins/plugin_records.h"

#include <algorithm>
#include <limits>
#include <map>
#include <regex>

#include "collections.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr const char* kExtension = "ext";
constexpr const char* kCellExtension = "cell_ext";
constexpr const char* kAt = "at";
constexpr const char* kLayers = "layers";
constexpr const char* kMaps = "maps";

/// The battle data's list of each attach point of it.
const std::map<std::string, std::string> kBattleLists = {
   {"species", "species"}, {"move", "moves"}, {"item", "items"}, {"party", "parties"}, {"presenter", "presenters"}};

/// The place an entry of a map's cells is for, or nothing.
std::optional<PluginRecord::Cell> place_of(const json::Value& entry)
{
   constexpr size_t kNumbers = 2;
   const json::Array* at = entry.object() != nullptr ? entry.object()->array(kAt) : nullptr;

   if (at == nullptr || at->size() != kNumbers || (*at)[0].integer() == nullptr || (*at)[1].integer() == nullptr)
   {
      return std::nullopt;
   }

   return PluginRecord::Cell(*(*at)[0].integer(), *(*at)[1].integer());
}

[[noreturn]] void refuse_moved(const PluginRecord& record)
{
   throw DocumentError(message(record.path.string(), ": ", record.point, " ", json::repr(record.name),
                               " has moved; read the file again"));
}

/// The object of a file that holds a record's data.
const json::Object& holder_of(const json::Object& file, const PluginRecord& record)
{
   if (record.list.empty())
   {
      return file;
   }

   const json::Array* list = file.array(record.list);

   if (list == nullptr || record.index >= list->size() || (*list)[record.index].object() == nullptr)
   {
      refuse_moved(record);
   }

   return *(*list)[record.index].object();
}

json::Object& edit_holder_of(json::Object& file, const PluginRecord& record)
{
   holder_of(file, record);
   return record.list.empty() ? file : *file.edit_array(record.list)->edit(record.index).edit_object();
}

/// A map's cells with a block given to one of them, or taken away; null when none are left.
json::Value cells_with(const json::Array* old, const PluginRecord& record, const std::optional<json::Object>& block)
{
   std::vector<json::Value> cells;

   if (old != nullptr)
   {
      cells = kept(*old, [&](const json::Value& entry) { return place_of(entry) != record.cell; });
   }

   if (block)
   {
      json::Object made = {{kAt, json::Array{record.cell->first, record.cell->second}}};

      for (const auto& [key, value] : *block)
      {
         made.set(key, value);
      }

      cells.emplace_back(std::move(made));
      std::ranges::stable_sort(cells, {}, [](const json::Value& entry)
      {
         constexpr int64_t kFirst = std::numeric_limits<int64_t>::min();
         return place_of(entry).value_or(PluginRecord::Cell(kFirst, kFirst));
      });
   }

   return cells.empty() ? json::Value() : json::Value(json::Array(std::move(cells)));
}

} // namespace

const OrderedMap<std::string>& attach_points::all()
{
   static const OrderedMap<std::string> points = []
   {
      OrderedMap<std::string> made;
      made.add(kProject, R"(reference/project.json: "ext")");
      made.add(kWorld, R"(world.json: "ext")");
      made.add(kMap, R"(a map file: "ext")");
      made.add(kCell, R"(a map file: "cell_ext": {plugin: [{"at": [x, y], ...}]})");
      made.add(kLayer, R"(a map file: an entry of "layers": "ext")");
      made.add("battle", R"(battle.json: "ext" (the battle data as a whole: game-wide settings))");
      made.add("species", R"(battle.json: an entry of "species": "ext")");
      made.add("move", R"(battle.json: an entry of "moves": "ext")");
      made.add("item", R"(battle.json: an entry of "items": "ext")");
      made.add("party", R"(battle.json: an entry of "parties" (an opponent's battle): "ext")");
      made.add("presenter", R"(battle.json: an entry of "presenters": "ext")");
      made.add("asset", R"(assets.json: an entry of "assets": "ext")");
      made.add("bestiary", R"(the bestiary (project.json "bestiary"): "ext" (the bestiary as a whole))");
      made.add("area", R"(the bestiary: an entry of "areas": "ext")");
      return made;
   }();
   return points;
}

PluginRecords::PluginRecords(const Document& project, Reader read) :
   project_(project), read_(std::move(read)), files_(project_manifest::files(project.data(), project.path()))
{
}

std::vector<PluginRecord> PluginRecords::all(const std::string& point) const
{
   if (!attach_points::all().contains(point))
   {
      throw DocumentError(message("there is no attach point ", json::repr(point), " (there are ",
                                  names_joined(attach_points::all(), [](const auto& entry) { return entry.first; }),
                                  ")"));
   }

   if (point == attach_points::kProject)
   {
      return {{.point = point, .name = point, .path = project_.path()}};
   }

   if (point == attach_points::kWorld || point == "battle" || point == "bestiary")
   {
      const std::filesystem::path* whole = file(point == attach_points::kWorld ? kMaps : point);
      return whole != nullptr ? std::vector<PluginRecord>{{.point = point, .name = point, .path = *whole}}
                              : std::vector<PluginRecord>();
   }

   if (point == attach_points::kMap || point == attach_points::kCell)
   {
      return mapped(maps(), [&](const auto& map)
      {
         return PluginRecord{.point = point, .name = map.first, .path = map.second};
      });
   }

   if (point == attach_points::kLayer)
   {
      return layers();
   }

   if (point == "asset")
   {
      return named(point, "assets", "assets", "key");
   }

   return point == "area" ? named(point, "bestiary", "areas", "name")
                          : named(point, "battle", kBattleLists.at(point), "name");
}

PluginRecord PluginRecords::find(const std::string& point, const std::string& name) const
{
   bool is_cell = point == attach_points::kCell;
   std::optional<PluginRecord::Cell> cell;
   std::string wanted = name;

   if (is_cell)
   {
      std::tie(wanted, cell) = parse_cell(name);
   }

   for (PluginRecord& record : all(point))
   {
      if (record.name == wanted)
      {
         record.name = name;
         record.cell = cell;
         return record;
      }
   }

   throw DocumentError(is_cell ? message("there is no map ", json::repr(wanted))
                               : message("there is no ", point, " ", json::repr(name),
                                         " (a block goes on a record of the file itself)"));
}

std::vector<std::string> PluginRecords::names(const std::string& kind) const
{
   return distinct(mapped(all(kind), &PluginRecord::name));
}

std::pair<std::string, PluginRecord::Cell> PluginRecords::parse_cell(const std::string& name)
{
   constexpr int kDecimal = 10;
   static const std::regex pattern(R"(([^@]+)@(\s*[+-]?[0-9]+\s*),(\s*[+-]?[0-9]+\s*))");
   enum Group { kMapName = 1, kX, kY };
   std::smatch found;

   if (std::regex_match(name, found, pattern))
   {
      std::optional<int64_t> x = whole_number(trimmed(found[kX].str()), kDecimal);
      std::optional<int64_t> y = whole_number(trimmed(found[kY].str()), kDecimal);

      if (x && y)
      {
         return {found[kMapName], {*x, *y}};
      }
   }

   throw DocumentError(message("a cell is named MAP@x,y, not ", json::repr(name)));
}

json::Value PluginRecords::get(const json::Object& file, const PluginRecord& record, const std::string& plugin)
{
   const json::Object& holder = holder_of(file, record);

   if (!record.cell)
   {
      const json::Object* blocks = holder.child(kExtension);
      return blocks != nullptr ? blocks->get(plugin) : json::Value();
   }

   const json::Object* blocks = holder.child(kCellExtension);
   const json::Array* cells = blocks != nullptr ? blocks->array(plugin) : nullptr;

   if (cells != nullptr)
   {
      for (const json::Value& entry : *cells)
      {
         if (place_of(entry) == record.cell)
         {
            json::Object block = *entry.object();
            block.remove(kAt);
            return block;
         }
      }
   }

   return {};
}

void PluginRecords::set(json::Object& file, const PluginRecord& record, const std::string& plugin,
                        const std::optional<json::Object>& block)
{
   json::Object& holder = edit_holder_of(file, record);
   const char* key = record.cell ? kCellExtension : kExtension;
   json::Object& blocks = holder.child_or_new(key);
   json::Value value = record.cell ? cells_with(blocks.array(plugin), record, block)
                       : block     ? json::Value(*block)
                                   : json::Value();

   if (value.is_null())
   {
      blocks.remove(plugin);
   }
   else
   {
      blocks.set(plugin, std::move(value));
   }

   if (blocks.empty())
   {
      holder.remove(key);
   }
}

std::vector<PluginRecord::Cell> PluginRecords::cells(const json::Object& map, const std::string& plugin)
{
   std::vector<PluginRecord::Cell> found;
   const json::Object* blocks = map.child(kCellExtension);
   const json::Array* entries = blocks != nullptr ? blocks->array(plugin) : nullptr;

   for (const json::Value& entry : entries != nullptr ? *entries : json::Array())
   {
      if (std::optional<PluginRecord::Cell> place = place_of(entry))
      {
         found.push_back(*place);
      }
   }

   return found;
}

const std::filesystem::path* PluginRecords::file(const std::string& key) const
{
   auto found = files_.find(key);
   return found != files_.end() ? &found->second : nullptr;
}

std::vector<std::pair<std::string, std::filesystem::path>> PluginRecords::maps() const
{
   std::vector<std::pair<std::string, std::filesystem::path>> found;
   const std::filesystem::path* path = file(kMaps);
   std::optional<json::Object> world = path != nullptr ? read_(*path) : std::nullopt;
   const json::Object* listed = world ? world->child(kMaps) : nullptr;

   if (listed == nullptr)
   {
      return found;
   }

   for (const auto& [name, map] : *listed)
   {
      if (map.text() != nullptr)
      {
         found.emplace_back(name, real_path(path->parent_path() / *map.text()));
      }
   }

   return found;
}

std::vector<PluginRecord> PluginRecords::named(const std::string& point, const std::string& key,
                                               const std::string& list, const std::string& name) const
{
   std::vector<PluginRecord> found;
   const std::filesystem::path* path = file(key);
   std::optional<json::Object> data = path != nullptr ? read_(*path) : std::nullopt;
   const json::Array* entries = data ? data->array(list) : nullptr;

   for (size_t i = 0; entries != nullptr && i < entries->size(); i++)
   {
      const json::Object* entry = (*entries)[i].object();

      if (const std::string* own = entry != nullptr ? entry->text(name) : nullptr)
      {
         found.push_back({.point = point, .name = *own, .path = *path, .list = list, .index = i});
      }
   }

   return found;
}

std::vector<PluginRecord> PluginRecords::layers() const
{
   std::vector<PluginRecord> found;

   for (const auto& [name, path] : maps())
   {
      std::optional<json::Object> map = read_(path);
      const json::Array* listed = map ? map->array(kLayers) : nullptr;

      for (size_t i = 0; listed != nullptr && i < listed->size(); i++)
      {
         if (const json::Object* layer = (*listed)[i].object())
         {
            std::string background = json::words(layer->get("bg", static_cast<int64_t>(i)));
            found.push_back({.point = attach_points::kLayer, .name = message(name, "/", background), .path = path,
                             .list = kLayers, .index = i});
         }
      }
   }

   return found;
}

} // namespace jasper
