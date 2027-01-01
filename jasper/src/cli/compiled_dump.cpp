/// @file
/// See compiled_dump.h.
#include "compiled_dump.h"

#include "compilers/manifests.h"

namespace jasper::compiled_dump
{

namespace
{

/// The keys of a map a worlds tree may fill in.
constexpr std::string_view kResolvedKeys[] = {
   "can_run", "darkness", "tags", "escape_point", "encounters", "location", "kind", "events",
};

/// A list of anything as an array.
template <typename Values, typename Convert>
json::Array list(const Values& values, const Convert& convert)
{
   json::Array converted;

   for (const auto& value : values)
   {
      converted.add(convert(value));
   }

   return converted;
}

template <typename Values>
json::Array numbers(const Values& values)
{
   return list(values, [](auto value) { return json::Value(static_cast<int64_t>(value)); });
}

json::Value tile(const Tile& tile)
{
   constexpr std::string_view kDigits = "0123456789abcdef";
   std::string text;

   for (uint8_t pixel : tile.pixels)
   {
      text += kDigits[pixel];
   }

   return text;
}

json::Value animation(const MapAnimation& animation)
{
   const TileAnimation& source = animation.source;
   json::Array targets;

   for (size_t i = 0; i < source.targets.size(); i++)
   {
      const AnimationTarget& target = source.targets[i];
      targets.add(json::Array{animation.first[i], target.offset,
                              target.phase ? json::Value(*target.phase) : json::Value()});
   }

   return json::Array{animation.name, source.count, source.period, source.flags,
                      list(source.frames, [](const auto& frame) { return json::Value(list(frame, tile)); }), targets};
}

json::Value chunk(const CompiledChunk& chunk)
{
   return json::Array{chunk.at.x, chunk.at.y, numbers(chunk.cells),
                      list(chunk.layers, [](const auto& layer) { return json::Value(numbers(layer)); })};
}

json::Value override_cell(const OverrideCell& change)
{
   return json::Array{change.cell.x, change.cell.y, change.layer,
                      change.entries ? json::Value(numbers(*change.entries)) : json::Value(), change.metatile};
}

json::Value override_set(const OverrideSet& set)
{
   return json::Array{set.name, set.persist, set.persist_name ? json::Value(*set.persist_name) : json::Value(),
                      set.value, list(set.cells, override_cell)};
}

json::Array area(const CellArea& area)
{
   return {area.x, area.y, area.w, area.h};
}

} // namespace

json::Object of(const CompiledMap& map, const json::Object& resolved)
{
   auto grid = [](const auto& values) { return json::Value(numbers(values)); };
   auto layer = [](const CompiledLayer& spec) { return json::Value(json::Array{spec.bg, spec.priority}); };
   auto value_of = [&](std::string_view key) { return manifests::strip(resolved.get(key)); };
   auto palette = [](const Bank& bank)
   {
      return json::Value(list(bank, [](Color5 color) { return json::Value(color.bgr555()); }));
   };

   return {
      {"key", static_cast<int64_t>(map.key)},
      {"layers", list(map.layers, layer)},
      {"dictionary", json::Array::of(map.dictionary)},
      {"metatiles", list(map.metatiles, grid)},
      {"tiles", list(map.tiles, tile)},
      {"palettes", list(map.palettes, palette)},
      {"anims", list(map.animations, animation)},
      {"chunks", list(map.chunks, chunk)},
      {"grid", area(map.grid)},
      {"border_area", area(map.border_area)},
      {"border", list(map.border, grid)},
      {"backdrop", map.backdrop.bgr555()},
      {"flags", map.flags},
      {"darkness", map.darkness},
      {"tags", map.tags},
      {"object_view", numbers(map.object_view)},
      {"override_sets", list(map.override_sets, override_set)},
      {"resolved", list(kResolvedKeys, value_of)},
   };
}

} // namespace jasper::compiled_dump
