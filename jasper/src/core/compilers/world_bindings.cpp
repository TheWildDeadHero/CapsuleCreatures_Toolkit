/// @file
/// See world_bindings.h.
#include "compilers/world_bindings.h"

#include <algorithm>
#include <bit>

#include "compilers/manifests.h"
#include "compilers/movement_rules.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

const manifests::Keys kDrawOrderKeys = {"elevation_base", "bias", "row_pixels", "rows", "row_step", "add", "wrap"};
const manifests::Keys kDoorKeys = {"tileset", "metatile", "door"};
const manifests::Keys kInteractionKeys = {"behavior", "script", "facing", "vehicle", "flag", "same_level",
                                          "after_actions"};
const manifests::Keys kSpotterKeys = {"script", "positions", "order"};

constexpr int kMaxInteractions = 0xFFFF;
constexpr int kMaxPositions = 3;

/// A number of the engine's own draw order.
struct Default
{
   std::string_view key;
   int number;
};

constexpr std::array<Default, 6> kDrawOrderDefaults = {{
   {"bias", 8}, {"row_pixels", 16}, {"rows", 16}, {"row_step", 2}, {"add", 1}, {"wrap", 256},
}};

/// Whether a condition of an interaction is on.
bool is_on(const json::Object& fields, std::string_view key, const std::string& where)
{
   json::Value value = fields.get(key, false);

   if (value.flag() == nullptr)
   {
      throw ManifestError(message(where, ": ", key, " must be true or false"));
   }

   return *value.flag();
}

} // namespace

// -- draw order -------------------------------------------------------------------------------------------------------

int DrawOrder::missing(std::string_view key)
{
   auto found = std::ranges::find(kDrawOrderDefaults, key, &Default::key);
   return found != kDrawOrderDefaults.end() ? found->number : 0;
}

std::optional<DrawOrder> DrawOrder::read(const json::Object& world)
{
   if (!world.contains("draw_order"))
   {
      return std::nullopt;
   }

   const std::string where = "world draw_order";
   const json::Object& fields = manifests::check_keys(world.get("draw_order"), kDrawOrderKeys, where);
   json::Value bases = fields.get("elevation_base", json::Array::repeat(0, Elevation::kCount));

   if (bases.array() == nullptr || bases.array()->size() != static_cast<size_t>(Elevation::kCount))
   {
      throw ManifestError(message(where, ": elevation_base needs ", Elevation::kCount,
                                  " values (one per elevation)"));
   }

   auto number = [&](std::string_view key, int least, int most)
   {
      return manifests::integer(fields.get(key, missing(key)), least, most, message(where, " ", key));
   };

   DrawOrder rule{};

   for (const json::Value& base : *bases.array())
   {
      rule.base.push_back(manifests::integer(base, 0, kMaxByte, where + " elevation_base"));
   }

   auto row_pixels = static_cast<unsigned>(number("row_pixels", 1, kMaxWrap));
   auto wrap = static_cast<unsigned>(number("wrap", 1, kMaxWrap));

   if (!std::has_single_bit(row_pixels) || !std::has_single_bit(wrap))
   {
      throw ManifestError(where + ": row_pixels and wrap are powers of two");
   }

   rule.mask = static_cast<int>(wrap) - 1;
   rule.row_shift = std::countr_zero(row_pixels);
   rule.bias = number("bias", kLeastBias, kMostBias);
   rule.rows = number("rows", 0, kMaxByte);
   rule.row_step = number("row_step", 0, kMaxByte);
   rule.add = number("add", 0, kMaxByte);
   return rule;
}

// -- doors ------------------------------------------------------------------------------------------------------------

const std::string* DoorRule::reference(const json::Value& value)
{
   const std::string* text = value.text();
   return text != nullptr && text->starts_with(std::string(kNameSpace) + ":") ? text : nullptr;
}

uint32_t DoorRule::key_of(const std::string& reference, const std::string& where)
{
   return manifests::asset_key(kNameSpace, split_once(reference, ':').second, where);
}

std::vector<DoorRule> DoorRule::read(const json::Object& world)
{
   std::vector<DoorRule> rules;

   for (const json::Value& value : manifests::list(world, "doors", "world: doors lists door bindings"))
   {
      std::string where = message("world door binding ", rules.size());
      const json::Object& fields = manifests::check_keys(value, kDoorKeys, where);
      const std::string* door = reference(fields.get("door"));

      if (door == nullptr)
      {
         throw ManifestError(where + ": door names a door asset (\"door:NAME\")");
      }

      const std::string* tileset = fields.text("tileset");
      const std::string* metatile = fields.text("metatile");

      if (tileset == nullptr || metatile == nullptr)
      {
         throw ManifestError(where + ": needs a tileset (or \"*\") and a metatile name");
      }

      rules.push_back({*tileset, *metatile, key_of(*door, where)});
   }

   return rules;
}

std::vector<DoorBinding> DoorBinding::of_map(const std::string& name, const std::vector<std::string>& dictionary,
                                             const std::vector<DoorRule>& rules, std::vector<DoorBinding> warps)
{
   std::vector<DoorBinding> found = std::move(warps);

   for (const DoorRule& rule : rules)
   {
      for (size_t i = 0; i < dictionary.size(); i++)
      {
         auto [tileset, metatile] = split_once(dictionary[i], '/');
         bool is_named = dictionary[i].find('/') != std::string::npos && metatile == rule.metatile;

         if (is_named && (rule.tileset == DoorRule::kAnyTileset || tileset == rule.tileset))
         {
            found.push_back({rule.key, static_cast<int>(i), std::nullopt});
         }
      }
   }

   if (found.size() > static_cast<size_t>(kMaxBindings))
   {
      throw ManifestError(message("map ", json::repr(name), ": ", found.size(), " door bindings; at most ",
                                  kMaxBindings));
   }

   return found;
}

// -- interactions -----------------------------------------------------------------------------------------------------

std::vector<Interaction> Interaction::read(const json::Object& world, const std::vector<std::string>& behaviors,
                                           const std::vector<std::string>& classes, const WorldNames& names)
{
   json::Value listed = world.get("interactions", json::Array());

   if (listed.array() == nullptr || listed.array()->size() > static_cast<size_t>(kMaxInteractions))
   {
      throw ManifestError(message("world: interactions lists up to ", kMaxInteractions, " rules"));
   }

   std::vector<Interaction> rules;

   for (const json::Value& value : *listed.array())
   {
      std::string where = message("world interaction ", rules.size());
      const json::Object& fields = manifests::check_keys(value, kInteractionKeys, where);

      auto place = [&](std::string_view key, const std::vector<std::string>& known)
      {
         const std::string* name = fields.text(key);
         return name != nullptr ? index_of(known, *name) : -1;
      };

      int behavior = place("behavior", behaviors);

      if (behavior < 0)
      {
         throw ManifestError(message(where, ": unknown behavior ", json::repr(fields.get("behavior"))));
      }

      std::optional<int> facing = direction::read(fields.get("facing"));

      if (!facing && !fields.get("facing").is_null())
      {
         throw ManifestError(message(where, ": facing must be one of ", direction::kListed));
      }

      bool is_any_vehicle = fields.get("vehicle").is_null();
      int vehicle = is_any_vehicle ? kAnyVehicle : place("vehicle", classes);

      if (vehicle < 0)
      {
         throw ManifestError(message(where, ": unknown vehicle class ", json::repr(fields.get("vehicle"))));
      }

      bool is_same_level = is_on(fields, "same_level", where);
      bool is_after_actions = is_on(fields, "after_actions", where);
      int script = names.script(fields.get("script"), where);
      int flag = fields.get("flag").is_null() ? kNoFlag : names.flag(fields.get("flag"), where);
      rules.push_back({behavior, script, facing.value_or(direction::kAny), vehicle, flag, is_same_level,
                       is_after_actions});
   }

   return rules;
}

// -- spotters ---------------------------------------------------------------------------------------------------------

std::optional<SpotterRule> SpotterRule::read(const json::Object& world, const WorldNames& names)
{
   if (!world.contains("spotters"))
   {
      return std::nullopt;
   }

   const std::string where = "world spotters";
   const json::Object& fields = manifests::check_keys(world.get("spotters"), kSpotterKeys, where);
   json::Value positions = fields.get("positions", 1);

   if (positions.integer() == nullptr || *positions.integer() < 1 || *positions.integer() > kMaxPositions)
   {
      throw ManifestError(message(where, ": positions must be 1-", kMaxPositions));
   }

   json::Value given = fields.get("order", kOrders.front());
   auto order = std::ranges::find_if(kOrders, [&](std::string_view word) { return given.is(word); });

   if (order == kOrders.end())
   {
      throw ManifestError(where + ": order must be one of nearest, local");
   }

   return SpotterRule{names.script(fields.get("script"), where), static_cast<int>(*positions.integer()),
                      static_cast<int>(order - kOrders.begin())};
}

} // namespace jasper
