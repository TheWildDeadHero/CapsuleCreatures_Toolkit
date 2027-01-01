/// @file
/// See plots.h.
#include "compilers/plots.h"

#include <algorithm>
#include <set>
#include <tuple>

#include "compilers/manifests.h"
#include "json/json_text.h"
#include "numbers.h"
#include "text.h"

namespace jasper
{

using manifests::refuse;

namespace
{

constexpr int kMaxStages = 8;
constexpr int kMaxHours = 0xFFFF;
constexpr int kMaxByte = 0xFF;
constexpr int kMaxEntries = 0xFFFE;
constexpr std::string_view kSpritePrefix = "sprite:";

const manifests::Keys kKeys = {"storage", "types", "crops", "places"};
const manifests::Keys kTypeKeys = {"id", "stages", "water", "ripe_hours", "regrow", "replant", "sprite"};
const manifests::Keys kCropKeys = {"id", "item", "type", "stage_hours", "yield", "sprite"};
const manifests::Keys kPlaceKeys = {"map", "object", "type", "name", "start"};

/// The entries of a list, each with an id of its own.
std::vector<json::Object> read_entries(const json::Value& value, const manifests::Keys& keys, const std::string& where,
                                       int most)
{
   if (value.array() == nullptr || value.array()->size() > static_cast<size_t>(most))
   {
      refuse(where, ": a list of up to ", most);
   }

   std::vector<json::Object> entries;
   std::set<std::string> ids;

   for (const json::Value& entry : *value.array())
   {
      std::string at = message(where, " ", entries.size());
      entries.push_back(manifests::check_keys(entry, keys, at));
      const std::string* id = entries.back().text("id");

      if (id == nullptr || id->empty())
      {
         refuse(at, ": needs an id");
      }

      ids.insert(*id);
   }

   if (ids.size() != entries.size())
   {
      refuse(where, ": ids must be distinct");
   }

   return entries;
}

uint32_t read_sprite(const json::Value& value, const std::string& where)
{
   if (value.text() == nullptr || !value.text()->starts_with(kSpritePrefix))
   {
      refuse(where, ": a sprite asset reference, 'sprite:NAME'");
   }

   return manifests::asset_key("sprite", value.text()->substr(kSpritePrefix.size()), where);
}

bool read_flag(const json::Object& fields, const char* key, const std::string& where)
{
   json::Value value = fields.get(key, false);

   if (value.flag() == nullptr)
   {
      refuse(where, " ", key, ": true or false");
   }

   return *value.flag();
}

Plots::Kind read_kind(const json::Object& fields, const std::string& where)
{
   Plots::Kind kind{};
   kind.id = *fields.text("id");
   kind.stages = manifests::integer(fields.get("stages"), 1, kMaxStages, where + " stages");
   kind.needs_water = read_flag(fields, "water", where);
   kind.ripe_hours = manifests::integer(fields.get("ripe_hours", 0), 0, kMaxHours, where + " ripe_hours");
   kind.regrow = manifests::integer(fields.get("regrow", 0), 0, kMaxByte, where + " regrow");
   kind.replants = read_flag(fields, "replant", where);
   kind.sprite = fields.contains("sprite") ? read_sprite(fields.get("sprite"), where + " sprite") : 0;
   return kind;
}

/// The place of a plot type a value names.
int read_type(const json::Object& fields, const std::vector<Plots::Kind>& kinds, const std::string& where)
{
   const std::string* name = fields.text("type");
   auto kind = std::ranges::find_if(kinds, [&](const Plots::Kind& k) { return name != nullptr && k.id == *name; });

   if (kind == kinds.end())
   {
      refuse(where, ": unknown type ", json::repr(fields.get("type")));
   }

   return static_cast<int>(kind - kinds.begin());
}

Plots::Crop read_crop(const json::Object& fields, const std::vector<Plots::Kind>& kinds,
                      const std::optional<std::vector<std::string>>& items, const std::string& where)
{
   Plots::Crop crop{};
   crop.id = *fields.text("id");

   if (const std::string* name = fields.text("item"))
   {
      crop.item = (items ? index_of(*items, *name) : -1) + 1;

      if (crop.item == 0)
      {
         refuse(where, ": item ", json::repr(*name), " is no item of the world's battle data");
      }
   }
   else
   {
      crop.item = manifests::integer(fields.get("item"), 1, kMaxHours, where + " item");
   }

   crop.kind = read_type(fields, kinds, where);
   json::Value given = fields.get("yield", 1);
   PairOf<json::Value> bounds = {given, given};

   if (const json::Array* listed = given.array())
   {
      bool is_pair = listed->size() == bounds.size();
      bounds = {is_pair ? (*listed)[0] : json::Value(), is_pair ? (*listed)[1] : json::Value()};
   }

   crop.least = manifests::integer(bounds[0], 0, kMaxByte, where + " yield");
   crop.most = manifests::integer(bounds[1], crop.least, kMaxByte,
                                  where + " yield (its maximum is at least its minimum)");
   crop.stage_hours = manifests::integer(fields.get("stage_hours"), 1, kMaxHours, where + " stage_hours");
   crop.sprite = read_sprite(fields.get("sprite"), where + " sprite");
   return crop;
}

/// A place's object: the name or the index of one on its map.
int read_object(const json::Object& fields, const std::vector<std::string>& on_map, const std::string& where)
{
   const json::Value& given = fields.get("object");
   int object = given.text() != nullptr ? index_of(on_map, *given.text())
                                        : manifests::integer(given, 0, kMaxByte, where + " object");

   if (object < 0 || static_cast<size_t>(object) >= on_map.size())
   {
      refuse(where, ": map ", json::repr(fields.get("map")), " has no object ", json::repr(given));
   }

   return object;
}

int read_start(const json::Object& fields, const Plots& plots, int kind, const std::string& where)
{
   if (!fields.contains("start"))
   {
      return 0;
   }

   const json::Value& given = fields.get("start");
   auto crop = std::ranges::find_if(plots.crops, [&](const Plots::Crop& c) { return given.is(c.id); });

   if (crop == plots.crops.end())
   {
      refuse(where, ": unknown start crop ", json::repr(given));
   }

   if (crop->kind != kind)
   {
      refuse(where, ": start crop ", json::repr(given), " is of another type");
   }

   return static_cast<int>(crop - plots.crops.begin()) + 1;
}

Plots::Place read_place(const json::Object& fields, const Plots& plots, const Plots::Known& known,
                        const std::string& where)
{
   Plots::Place place{};
   place.map = manifests::place_in(known.maps, fields.get("map"));

   if (place.map < 0)
   {
      refuse(where, ": unknown map ", json::repr(fields.get("map")));
   }

   auto objects = known.objects.find(*fields.text("map"));
   place.object = read_object(fields, objects != known.objects.end() ? objects->second : std::vector<std::string>(),
                              where);
   place.kind = read_type(fields, plots.kinds, where);
   place.start = read_start(fields, plots, place.kind, where);
   const json::Value& name = fields.get("name");
   bool is_taken = std::ranges::any_of(plots.places, [&](const Plots::Place& other) { return name.is(other.name); });

   if (!name.is_null() && (name.text() == nullptr || name.text()->empty() || is_taken))
   {
      refuse(where, ": name must be a distinct name");
   }

   place.name = name.is_null() ? "" : *name.text();
   return place;
}

} // namespace

std::optional<Plots> Plots::read(const json::Object& world, const Known& known)
{
   if (!world.contains("plots"))
   {
      return std::nullopt;
   }

   const std::string where = "world plots";
   const json::Object& given = manifests::check_keys(world.get("plots"), kKeys, where);
   std::vector<std::string> storages(kStorages.begin(), kStorages.end());
   Plots plots{};
   plots.storage = manifests::place_in(storages, given.get("storage", storages[0]));

   if (plots.storage < 0)
   {
      refuse(where, ": storage must be one of ", join(storages, ", "));
   }

   std::vector<json::Object> types = read_entries(given.get("types", json::Array()), kTypeKeys, where + " type",
                                                  kMaxByte);

   if (types.empty())
   {
      refuse(where, ": needs a type");
   }

   for (const json::Object& type : types)
   {
      plots.kinds.push_back(read_kind(type, message(where, " type ", json::repr(type.get("id")))));
   }

   std::vector<json::Object> crops = read_entries(given.get("crops", json::Array()), kCropKeys, where + " crop",
                                                  kMaxEntries);
   bool names_items = std::ranges::any_of(crops, [](const json::Object& c) { return c.text("item") != nullptr; });
   std::optional<std::vector<std::string>> items = names_items ? known.items() : std::nullopt;

   for (const json::Object& crop : crops)
   {
      plots.crops.push_back(read_crop(crop, plots.kinds, items,
                                      message(where, " crop ", json::repr(crop.get("id")))));
   }

   json::Value listed = given.get("places", json::Array());

   if (listed.array() == nullptr || listed.array()->size() > static_cast<size_t>(kMaxEntries))
   {
      refuse(where, ": places is a list of up to ", kMaxEntries);
   }

   for (const json::Value& value : *listed.array())
   {
      std::string at = message(where, " place ", plots.places.size());
      plots.places.push_back(read_place(manifests::check_keys(value, kPlaceKeys, at), plots, known, at));
   }

   auto is_late = [](const Place& a, const Place& b)
   {
      return std::tie(a.map, a.object) >= std::tie(b.map, b.object);
   };

   if (std::ranges::adjacent_find(plots.places, is_late) != plots.places.end())
   {
      refuse(where, ": places are listed in the world's map order, then local ID, each object once "
                    "(a plot's id is its place's index)");
   }

   return plots;
}

} // namespace jasper
