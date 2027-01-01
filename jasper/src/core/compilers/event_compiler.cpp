/// @file
/// See event_compiler.h.
#include "compilers/event_compiler.h"

#include <algorithm>
#include <array>
#include <optional>
#include <set>
#include <tuple>

#include "compilers/world_tree.h"
#include "json/json_text.h"
#include "text.h"
#include "worlds/direction.h"

namespace jasper
{

using manifests::refuse;

namespace event_format
{

const manifests::Keys kWarpKeys = {"at", "elevation", "to", "warp", "trigger", "direction", "transition", "door"};
const manifests::Keys kTriggerKeys = {"at", "elevation", "script", "var", "value", "run"};
const manifests::Keys kSignKeys = {"at", "elevation", "script", "facing", "flag"};

Cell read_cell(const json::Object& entry, const std::string& where)
{
   const json::Array* at = entry.array("at");

   if (at == nullptr || at->size() != kPairSize)
   {
      refuse(where, ": at must be [x, y]");
   }

   int x = manifests::integer((*at)[0], kLeastCell, kMostCell, where + " at");
   int y = manifests::integer((*at)[1], kLeastCell, kMostCell, where + " at");
   return {x, y};
}

} // namespace event_format

namespace
{

using namespace event_format;

const manifests::Keys kEventKeys = {"warps", "triggers", "signs"};

constexpr int kDefaultTransition = 0xFF;
constexpr int kNeedsFacing = 0x10;    ///< A direction bit: the walker must press into an arrow.
constexpr int kFromAdjacent = 0x20;   ///< A direction bit: a door is entered from the cell beside it.
constexpr int kRunsAtOnce = 0x40;     ///< A direction bit of immediate triggers.
constexpr int kLocalRowShift = 4;
constexpr int kMaxChunkEvents = 255;
constexpr size_t kMaxEvents = 0xFFFF;

/// The direction bits of the warps that need a direction.
constexpr std::array<std::pair<const char*, int>, 3> kDirectedWarps = {
   {{"press", 0}, {"arrow", kNeedsFacing}, {"door", kFromAdjacent}}};

/// An event as its map gives it, its names not looked up yet.
struct Source
{
   json::Object fields;
   Cell cell;
   int elevation;
   std::string place;
};

struct MapSource
{
   std::string area;
   std::vector<Source> warps;
   std::vector<Source> triggers;
   std::vector<Source> signs;
};

/// A record still at its cell.
struct Placed
{
   const Source* source;
   EventKind kind;
   int direction;
   int target;
   int condition = kNoCondition;
   int value = 0;
};

// -- reading ----------------------------------------------------------------------------------------------------------

std::vector<Source> read_list(const json::Object& events, const std::string& key, const std::string& kind,
                              const manifests::Keys& keys, const std::string& where)
{
   std::vector<Source> found;

   for (const json::Value& value : manifests::list(events, key, message(where, " events: ", key, " must be a list")))
   {
      std::string place = message(where, " ", kind, " ", found.size());
      const json::Object& fields = manifests::check_keys(value, keys, place);
      Cell cell = read_cell(fields, place);
      int elevation = manifests::integer(fields.get("elevation", 0), 0, kMaxElevation, place + " elevation");
      found.push_back({fields, cell, elevation, place});
   }

   return found;
}

/// A compile of a world's events.
class Compiler
{
public:
   Compiler(const NamedMaps& maps, const WorldNames& names) : names_(names)
   {
      for (const auto& [name, map] : maps)
      {
         map_names_.push_back(name);
         ground_.emplace(name, EventGround(map));
      }

      for (const auto& [name, map] : maps)
      {
         sources_.emplace(name, read_map(name, map));
      }
   }

   MapEvents compile(const std::string& name) const
   {
      const MapSource& source = sources_.at(name);
      const MapSource& root = sources_.at(source.area);

      // An area's root is an outdoor map: one whose own area is itself.
      if (root.area != source.area)
      {
         refuse("map ", json::repr(name), ": area ", json::repr(source.area), " is itself in area ",
                json::repr(root.area), "; name the outdoor map at the root");
      }

      MapEvents result;
      result.area = index_of(map_names_, source.area);
      std::vector<Placed> records;

      for (const Source& warp : source.warps)
      {
         auto [target, direction] = compile_warp(warp);

         if (const std::string* door = DoorRule::reference(warp.fields.get("door")))
         {
            result.doors.push_back({DoorRule::key_of(*door, warp.place), std::nullopt, warp.cell});
         }

         // A warp that is only landed on is no event, but keeps its number.
         if (direction)
         {
            records.push_back({&warp, EventKind::Warp, *direction, static_cast<int>(result.warps.size())});
         }

         result.warps.push_back(target);
      }

      std::ranges::transform(source.triggers, std::back_inserter(records),
                             [this](const Source& trigger) { return compile_trigger(trigger); });
      std::ranges::transform(source.signs, std::back_inserter(records),
                             [this](const Source& sign) { return compile_sign(sign); });
      const EventGround& ground = ground_.at(name);
      check_cells(records, ground);
      sort(records, ground.chunks(), name, result);
      return result;
   }

private:
   MapSource read_map(const std::string& name, const json::Object& map) const
   {
      std::string where = message("map ", json::repr(name));
      json::Value area = map.get("area", name);

      if (manifests::place_in(map_names_, area) < 0)
      {
         refuse(where, ": area ", json::repr(area), " is not a map of the world");
      }

      json::Value given = map.get("events", json::Object());
      std::string place = where + " events";
      const json::Object& events = manifests::check_keys(given, kEventKeys, place);
      MapSource found;
      found.area = *area.text();
      found.warps = read_list(events, "warps", "warp", kWarpKeys, where);
      found.triggers = read_list(events, "triggers", "trigger", kTriggerKeys, where);
      found.signs = read_list(events, "signs", "sign", kSignKeys, where);

      if (found.warps.size() > static_cast<size_t>(kMaxWarps))
      {
         refuse(where, ": ", found.warps.size(), " warps; at most ", kMaxWarps);
      }

      return found;
   }

   // -- warps ---------------------------------------------------------------------------------------------------------

   /// A warp's target, and the direction field of its event (nothing: it has none).
   std::pair<WarpTarget, std::optional<int>> compile_warp(const Source& source) const
   {
      const json::Object& fields = source.fields;
      const std::string& place = source.place;
      WarpTarget target{};
      target.number = manifests::integer(fields.get("warp"), 0, kMaxWarps - 1, place + " warp");
      target.origin = source.cell;
      target.map = kDynamicWarp;
      target.cell = {target.number, 0};

      if (!fields.get("to").is(kDynamic))
      {
         find_landing(fields.get("to"), target, place);
      }

      std::optional<int> direction = warp_direction(fields, place);
      target.transition = read_transition(fields.get("transition"), place);
      const json::Value& door = fields.get("door");

      if (fields.contains("door") && DoorRule::reference(door) == nullptr)
      {
         refuse(place, ": door names a door asset (\"door:NAME\"), got ", json::repr(door));
      }

      return {target, direction};
   }

   void find_landing(const json::Value& to, WarpTarget& target, const std::string& place) const
   {
      target.map = manifests::place_in(map_names_, to);

      if (target.map < 0)
      {
         refuse(place, ": to must name a map of the world (or 'dynamic'), got ", json::repr(to));
      }

      const std::vector<Source>& landings = sources_.at(*to.text()).warps;

      if (static_cast<size_t>(target.number) >= landings.size())
      {
         refuse(place, ": map ", json::repr(to), " has ", landings.size(), " warp(s); there is no warp ",
                target.number);
      }

      target.cell = landings[static_cast<size_t>(target.number)].cell;

      if (!ground_.at(*to.text()).allows(target.cell))
      {
         refuse(place, ": lands on ", *to.text(), " ", target.cell.x, ",", target.cell.y,
                ", which is not a painted cell");
      }
   }

   static int read_transition(const json::Value& value, const std::string& place)
   {
      static const std::vector<std::string> kNames(kTransitions.begin(), kTransitions.end());
      int transition = manifests::place_in(kNames, value);

      if (transition < 0 && !value.is_null())
      {
         refuse(place, ": transition must be one of ", join(kNames, ", "));
      }

      return transition < 0 ? kDefaultTransition : transition;
   }

   static std::optional<int> warp_direction(const json::Object& fields, const std::string& place)
   {
      static const std::vector<std::string> kTriggers(kWarpTriggers.begin(), kWarpTriggers.end());
      json::Value trigger = fields.get("trigger", kStep);

      if (manifests::place_in(kTriggers, trigger) < 0)
      {
         refuse(place, ": trigger must be one of ", join(kTriggers, ", "));
      }

      for (const auto& [name, bits] : kDirectedWarps)
      {
         if (!trigger.is(name))
         {
            continue;
         }

         std::optional<int> direction = direction::read(fields.get("direction"));

         if (!direction)
         {
            refuse(place, ": a ", name, " warp needs a direction (", direction::kListed, ")");
         }

         return *direction | bits;
      }

      if (fields.contains("direction"))
      {
         refuse(place, ": direction is for press, arrow and door warps");
      }

      return trigger.is(kStep) ? std::optional(direction::kAny) : std::nullopt;
   }

   // -- triggers and signs --------------------------------------------------------------------------------------------

   Placed compile_trigger(const Source& source) const
   {
      const json::Object& fields = source.fields;
      const std::string& place = source.place;
      Placed made = {&source, EventKind::Trigger, direction::kAny, names_.script(fields.get("script"), place)};

      if (fields.contains("var"))
      {
         const WorldNames::Variable& variable = names_.variable(fields.get("var"), place);
         made.value = manifests::integer(fields.get("value"), kLeastValue, kMostValue, place + " value");
         made.condition = variable.id;

         if (made.value < variable.lowest || made.value > variable.highest)
         {
            refuse(place, ": ", made.value, " is outside ", *fields.text("var"), "'s range ", variable.lowest, "..",
                   variable.highest, "; it would never fire");
         }
      }
      else if (fields.contains("value"))
      {
         refuse(place, ": value needs var");
      }

      json::Value run = fields.get("run", kStep);
      bool is_immediate = run.is(kImmediate);

      if (!is_immediate && !run.is(kStep))
      {
         refuse(place, ": run must be one of ", kStep, ", ", kImmediate);
      }

      if (is_immediate && names_.waiting.contains(fields.text_or("script", "")))
      {
         refuse(place, ": an immediate trigger runs its script to its end at once; ", *fields.text("script"),
                " may wait");
      }

      made.direction |= is_immediate ? kRunsAtOnce : 0;
      return made;
   }

   Placed compile_sign(const Source& source) const
   {
      const json::Object& fields = source.fields;
      int script = names_.script(fields.get("script"), source.place);
      json::Value facing = fields.get("facing", kAnyFacing);
      std::optional<int> direction = direction::read(facing);

      if (!direction && !facing.is(kAnyFacing))
      {
         refuse(source.place, ": facing must be any or one of ", direction::kListed);
      }

      int flag = fields.contains("flag") ? names_.flag(fields.get("flag"), source.place) : kNoCondition;
      return {&source, EventKind::Sign, direction.value_or(direction::kAny), script, flag};
   }

   // -- placing -------------------------------------------------------------------------------------------------------

   static void check_cells(const std::vector<Placed>& records, const EventGround& ground)
   {
      std::set<std::tuple<int, int, int>> warps;

      for (const Placed& record : records)
      {
         const auto& [fields, cell, elevation, place] = *record.source;

         // A sign is read from the cell beside it, so its own may be unpainted.
         if (record.kind != EventKind::Sign && !ground.allows(cell))
         {
            refuse(place, ": cell ", cell.x, ",", cell.y, " is not painted (the walker can never stand there)");
         }

         // Triggers and signs may share a cell: the first whose condition holds fires.
         if (record.kind == EventKind::Warp && !warps.insert({cell.x, cell.y, elevation}).second)
         {
            refuse(place, ": another warp on ", cell.x, ",", cell.y, " at the same elevation");
         }
      }
   }

   /// Orders the records by chunk, position and kind, as the engine looks them up.
   static void sort(const std::vector<Placed>& records, const std::vector<Cell>& chunks, const std::string& name,
                    MapEvents& result)
   {
      struct Entry
      {
         int chunk;
         EventRecord record;
      };

      std::vector<Entry> entries;

      for (const Placed& placed : records)
      {
         Cell cell = placed.source->cell;
         auto chunk = std::ranges::find(chunks, chunk_of(cell));

         if (chunk == chunks.end())
         {
            refuse(placed.source->place, ": cell ", cell.x, ",", cell.y, " is outside the map's chunks");
         }

         int local = (cell.x & kChunkMask) | (cell.y & kChunkMask) << kLocalRowShift;
         entries.push_back({static_cast<int>(chunk - chunks.begin()),
                            {local, placed.kind, placed.source->elevation, placed.direction, placed.target,
                             placed.condition, placed.value}});
      }

      // Rows are in a position's high bits, so its order is the rows'. Equal records keep the map's order.
      std::ranges::stable_sort(entries, {}, [](const Entry& entry)
      {
         return std::tuple(entry.chunk, entry.record.local, entry.record.kind);
      });

      if (entries.size() > kMaxEvents)
      {
         refuse("map ", json::repr(name), ": ", entries.size(), " events; at most ", kMaxEvents);
      }

      for (const Entry& entry : entries)
      {
         auto [range, is_new] = result.ranges.try_emplace(entry.chunk, static_cast<int>(result.events.size()), 0);
         range->second.count++;
         result.events.push_back(entry.record);
      }

      for (const auto& [chunk, range] : result.ranges)
      {
         if (range.count > kMaxChunkEvents)
         {
            Cell at = chunks[static_cast<size_t>(chunk)];
            refuse("map ", json::repr(name), ": chunk ", at.x, ",", at.y, " has ", range.count, " events; at most ",
                   kMaxChunkEvents);
         }
      }
   }

   const WorldNames& names_;
   std::vector<std::string> map_names_;
   std::map<std::string, EventGround> ground_;
   std::map<std::string, MapSource> sources_;
};

} // namespace

// -- the ground -------------------------------------------------------------------------------------------------------

EventGround::EventGround(const json::Object& map) : is_lenient_(map.get("unpainted_events", false))
{
   for (const json::Object* chunk : map.objects("chunks"))
   {
      const json::Array* at = chunk->array("at");
      bool is_placed = at != nullptr && at->size() == kPairSize && (*at)[0].integer() && (*at)[1].integer();

      if (!is_placed)
      {
         continue;
      }

      Cell position = {static_cast<int>(*(*at)[0].integer()), static_cast<int>(*(*at)[1].integer())};
      const json::Array* cells = chunk->array("cells");

      // The first chunk at a position counts.
      if (rows_.try_emplace(position, cells != nullptr ? *cells : json::Array()).second)
      {
         chunks_.push_back(position);
      }
   }

   // A blank map has one unpainted chunk.
   if (chunks_.empty())
   {
      chunks_.push_back({0, 0});
   }

   std::ranges::sort(chunks_, [](Cell a, Cell b) { return std::tie(a.y, a.x) < std::tie(b.y, b.x); });
}

const std::vector<Cell>& EventGround::chunks() const
{
   return chunks_;
}

bool EventGround::allows(Cell cell) const
{
   if (is_lenient_.flag() == nullptr)
   {
      refuse("unpainted_events must be true or false");
   }

   auto chunk = rows_.find(chunk_of(cell));

   if (*is_lenient_.flag() || chunk == rows_.end())
   {
      return *is_lenient_.flag();
   }

   auto x = static_cast<size_t>(cell.x & kChunkMask);
   auto y = static_cast<size_t>(cell.y & kChunkMask);
   const json::Array* row = y < chunk->second.size() ? chunk->second[y].array() : nullptr;
   return row != nullptr && x < row->size() && !(*row)[x].is_null();
}

std::map<std::string, MapEvents> compile_events(const NamedMaps& maps, const WorldNames& names)
{
   Compiler compiler(maps, names);
   std::map<std::string, MapEvents> compiled;

   for (const auto& [name, map] : maps)
   {
      compiled.emplace(name, compiler.compile(name));
   }

   return compiled;
}

} // namespace jasper
