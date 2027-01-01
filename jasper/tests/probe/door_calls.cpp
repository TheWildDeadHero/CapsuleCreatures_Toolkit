/// @file
/// The edits of door assets and how they look.
#include <algorithm>

#include "assets/asset_list.h"
#include "assets/doors/door_edits.h"
#include "assets/doors/door_entry.h"
#include "assets/doors/door_picture.h"
#include "assets/doors/door_sounds.h"
#include "calls.h"
#include "edit_run.h"
#include "world_edits/door_edits.h"

namespace jasper::probe
{

namespace
{

using Edit = std::function<void(DoorEdits& doors, const Arguments& given)>;

/// What the panel shows of a door.
json::Value look(Document& manifest, const Arguments& given)
{
   std::string key = given.text(0);
   const json::Object& door = asset_list::get(manifest.data(), key);
   auto cells = static_cast<size_t>(door_assets::cells_of(door).count());
   auto layers = static_cast<size_t>(door_assets::layers_of(door));
   size_t frames = door_assets::has_tiles(door) ? 1 : door.array("frames")->size();
   size_t slots = door_assets::kSlots.size();
   json::Array entries;

   for (size_t i = 0; i < frames * cells * layers * slots; i++)
   {
      size_t layer = i / slots;
      size_t cell = layer / layers;
      entries.add(door_entry::text_of(door_assets::entry_of(door, {cell % cells, layer % layers, i % slots,
                                                                   cell / cells})));
   }

   json::Object seen = {
      {"entries", entries}, {"open", json::Array(door_assets::timeline(door, door_assets::kOpen))},
      {"close", json::Array(door_assets::timeline(door, door_assets::kClose))},
      {"reverse", door_assets::is_reverse(door)},
      {"sounds", json::Array::of(DoorSounds::of(manifest).problems(door))}};
   AssetReport report = asset_checks::compile(manifest, door, AssetRules::of(given.engine()));

   if (report.compiled == nullptr || report.compiled->doors.empty())
   {
      return seen;
   }

   const CompiledDoor& compiled = report.compiled->doors.front();
   std::vector<std::optional<size_t>> shown = {std::nullopt};
   json::Array alone;

   for (size_t frame = 0; frame < compiled.frames; frame++)
   {
      shown.emplace_back(frame);
   }

   std::ranges::for_each(shown, [&](auto frame) { alone.add(digest(door_picture::alone(compiled, frame))); });
   seen.set("alone", alone);
   World world(DoorSounds::worlds_near(manifest.path()).front());

   if (auto found = door_edits::find(world, key))
   {
      const auto& [map, place] = *found;
      json::Array on_map;
      seen.set("place", json::Array{map, place.cell.x, place.cell.y, place.source});

      for (std::optional<size_t> frame : shown)
      {
         std::optional<PixelImage> image = door_picture::on_map(world, map, place.cell, compiled, frame);
         on_map.add(image ? json::Value(digest(*image)) : json::Value());
      }

      seen.set("on_map", on_map);
   }

   return seen;
}

std::optional<std::vector<door_assets::Step>> steps_of(const json::Value& given)
{
   if (given.array() == nullptr)
   {
      return std::nullopt;
   }

   std::vector<door_assets::Step> steps;

   for (const json::Value& step : *given.array())
   {
      steps.push_back({(*step.array())[0], *(*step.array())[1].integer()});
   }

   return steps;
}

Operation quiet(Edit edit)
{
   return [edit = std::move(edit)](Document& document, const Arguments& given) -> json::Value
   {
      DoorEdits doors(document, AssetRules::of(given.engine()));
      edit(doors, given);
      return nullptr;
   };
}

const Operations& operations()
{
   enum At : size_t
   {
      kKey,
      kA,
      kB,
      kC,
      kD,
      kE,
   };

   static const Operations kOperations = {
      {"create", quiet([](DoorEdits& d, const Arguments& a)
      {
         d.create(a.text(kKey), {a.number(kA), a.number(kB)}, a.text(kC), a.place(kD));
      })},
      {"cells",
       quiet([](DoorEdits& d, const Arguments& a) { d.set_cells(a.text(kKey), {a.number(kA), a.number(kB)}); })},
      {"layers", quiet([](DoorEdits& d, const Arguments& a) { d.set_layers(a.text(kKey), a.number(kA)); })},
      {"show", quiet([](DoorEdits& d, const Arguments& a) { d.set_show(a.text(kKey), a.text(kA)); })},
      {"exit", quiet([](DoorEdits& d, const Arguments& a) { d.set_exit(a.text(kKey), a.text(kA)); })},
      {"load_at", quiet([](DoorEdits& d, const Arguments& a)
      {
         std::optional<int> tile;

         if (a.amount(kA))
         {
            tile = a.number(kA);
         }

         d.set_load_at(a.text(kKey), tile);
      })},
      {"frame_tiles", quiet([](DoorEdits& d, const Arguments& a) { d.set_frame_tiles(a.text(kKey), a.number(kA)); })},
      {"sounds", quiet([](DoorEdits& d, const Arguments& a)
      {
         d.set_sounds(a.text(kKey), a.name(kA).value_or(""), a.name(kB).value_or(""));
      })},
      {"entry", quiet([](DoorEdits& d, const Arguments& a)
      {
         d.set_entry(a.text(kKey), {*a.place(kA), *a.place(kB), *a.place(kC), *a.place(kE)},
                     door_entry::parse(a.text(kD)));
      })},
      {"steps",
       quiet([](DoorEdits& d, const Arguments& a) { d.set_steps(a.text(kKey), a.text(kA), steps_of(a[kB])); })},
      {"sheet", [](Document& document, const Arguments& a) -> json::Value
      {
         std::filesystem::path source = document.path().parent_path() / a.text(kA);
         DoorEdits(document, AssetRules::of(a.engine())).set_sheet(a.text(kKey), source);
         return asset_list::get(document.data(), a.text(kKey)).child("sheet")->get("image");
      }},
      {"look", look},
   };
   return kOperations;
}

} // namespace

json::Value edit_doors(const json::Object& request)
{
   return run_edits(request, operations());
}

} // namespace jasper::probe
