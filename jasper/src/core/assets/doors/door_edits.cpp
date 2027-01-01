/// @file
/// See door_edits.h.
#include "assets/doors/door_edits.h"

#include <algorithm>
#include <functional>

#include "assets/asset_list.h"
#include "assets/doors/door_entry.h"
#include "assets/sprites/sprite_edits.h"
#include "compilers/assets/direction_grid.h"
#include "compilers/assets/door_compiler.h"
#include "compilers/assets/sprite_compiler.h"
#include "documents/document_images.h"
#include "drawing/map_picture.h"
#include "errors.h"
#include "files.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr std::string_view kKeyPrefix = "door:";
constexpr const char* kSheetFolder = "doors";
constexpr int kNewFrames = 3;

/// @name Keys of a door
///@{
constexpr const char* kCells = "cells";
constexpr const char* kLayers = "layers";
constexpr const char* kShow = "show";
constexpr const char* kEntries = "entries";
constexpr const char* kFrames = "frames";
constexpr const char* kSheet = "sheet";
constexpr const char* kFrameTiles = "frame_tiles";
constexpr const char* kLoadAt = "load_at";
///@}

/// A list's item, or null past its end.
const json::Value& item(const json::Array* list, size_t place)
{
   static const json::Value kNone;
   return list != nullptr && place < list->size() ? (*list)[place] : kNone;
}

/// The cells of a door that has the same in every frame, or those of a frame.
const json::Array* cells_in(const json::Object& door, size_t frame)
{
   return door_assets::has_tiles(door) ? door.array(kEntries) : item(door.array(kFrames), frame).array();
}

// -- new parts --------------------------------------------------------------------------------------------------------

json::Array empty_layer()
{
   return json::Array::repeat(0, door_assets::kSlots.size());
}

json::Array empty_cell(int layers)
{
   return json::Array::repeat(empty_layer(), static_cast<size_t>(layers));
}

/// A cell that shows its own four tiles of the frame on the first layer.
json::Array tile_cell(int cell, int layers, int64_t frame_tiles)
{
   auto slots = static_cast<int>(door_assets::kSlots.size());
   json::Array own;

   for (int tile = cell * slots; tile < (cell + 1) * slots; tile++)
   {
      own.add(tile < frame_tiles ? json::Value(json::Object{{"tile", tile}}) : json::Value(0));
   }

   json::Array made = empty_cell(layers);
   made.edit(0) = own;
   return made;
}

json::Array cell_list(int count, const std::function<json::Value(int cell)>& make)
{
   json::Array cells;

   for (int cell = 0; cell < count; cell++)
   {
      cells.add(make(cell));
   }

   return cells;
}

json::Array new_step(const json::Value& frame)
{
   return {frame, door_assets::kNewTicks};
}

json::Array pair_of(int first, int second)
{
   return {first, second};
}

void start_frames(json::Object& door, door_assets::Cells cells, int layers, const std::string& show)
{
   if (show == doors::kShowTiles)
   {
      int frame_tiles = cells.count() * static_cast<int>(door_assets::kSlots.size());
      json::Array size = pair_of(cells.w * map_picture::kMetatile, cells.h * map_picture::kMetatile * kNewFrames);
      door.set(kSheet, json::Object{{"size", size}, {"shapes", json::Array()}});
      door.set(kFrameTiles, frame_tiles);
      door.set(kEntries, cell_list(cells.count(), [&](int cell) { return tile_cell(cell, layers, frame_tiles); }));
      return;
   }

   json::Array frame = json::Array::repeat(empty_cell(layers), static_cast<size_t>(cells.count()));
   door.set(kShow, show);
   door.set(kFrames, json::Array::repeat(frame, kNewFrames));
}

/// Changes the list of cells of a door, or that of each of its frames.
/// @param change  gives the new cells for a list
void change_cells(json::Object& door, const std::function<json::Array(const json::Array& cells)>& change)
{
   if (door_assets::has_tiles(door))
   {
      const json::Array* cells = door.array(kEntries);
      door.set(kEntries, change(cells != nullptr ? *cells : json::Array()));
      return;
   }

   json::Array changed;
   const json::Array* frames = door.array(kFrames);

   for (const json::Value& frame : frames != nullptr ? *frames : json::Array())
   {
      if (frame.array() != nullptr)
      {
         changed.add(change(*frame.array()));
      }
   }

   door.set(kFrames, changed);
}

/// Whether a step names a frame a door with new frames has.
bool is_kept(const json::Value& step)
{
   const json::Value& frame = item(step.array(), 0);
   return frame.is(doors::kClosedWord) || (frame.integer() != nullptr && *frame.integer() < kNewFrames);
}

} // namespace

// -- what a door says -------------------------------------------------------------------------------------------------

namespace door_assets
{

Cells cells_of(const json::Object& door)
{
   constexpr size_t kNumbers = 2;
   const json::Array* given = door.array(kCells);
   const int64_t* w = item(given, 0).integer();
   const int64_t* h = item(given, 1).integer();
   return given != nullptr && given->size() == kNumbers && w != nullptr && h != nullptr
             ? Cells{static_cast<int>(*w), static_cast<int>(*h)} : Cells{1, 1};
}

int layers_of(const json::Object& door)
{
   return static_cast<int>(door.integer(kLayers, 1));
}

std::string show_of(const json::Object& door)
{
   return door.text_or(kShow, doors::kShowTiles);
}

bool has_tiles(const json::Object& door)
{
   return show_of(door) == doors::kShowTiles;
}

bool is_reverse(const json::Object& door)
{
   return door.get(kClose, doors::kReverse).is(doors::kReverse);
}

json::Value entry_of(const json::Object& door, const EntryPlace& place)
{
   const json::Array* layers = item(cells_in(door, place.frame), place.cell).array();
   return item(item(layers, place.layer).array(), place.slot);
}

std::vector<Step> steps_of(const json::Object& door, const std::string& which)
{
   bool is_backwards = which == kClose && is_reverse(door);
   const json::Array* given = door.array(is_backwards ? kOpen : which);
   std::vector<Step> steps;

   for (const json::Value& step : given != nullptr ? *given : json::Array())
   {
      if (const json::Array* parts = step.array())
      {
         const int64_t* ticks = item(parts, 1).integer();
         steps.push_back({item(parts, 0), ticks != nullptr ? *ticks : 0});
      }
   }

   if (is_backwards)
   {
      std::ranges::reverse(steps);
   }

   return steps;
}

std::vector<json::Value> timeline(const json::Object& door, const std::string& which)
{
   std::vector<json::Value> frames;

   for (const Step& step : steps_of(door, which))
   {
      int64_t ticks = std::clamp<int64_t>(step.ticks, 0, sprites::kMaxDuration);
      frames.insert(frames.end(), static_cast<size_t>(ticks), step.frame);
   }

   return frames;
}

} // namespace door_assets

// -- changes ----------------------------------------------------------------------------------------------------------

DoorEdits::DoorEdits(Document& manifest, AssetRules rules) :
   manifest_(manifest), rules_(std::move(rules))
{
}

void DoorEdits::check(const json::Object& door) const
{
   if (AssetReport report = asset_checks::compile(manifest_, door, rules_); report.error)
   {
      throw DocumentError(*report.error);
   }
}

template <typename Change>
void DoorEdits::change(const std::string& key, const Change& edit)
{
   json::Object door = asset_list::get(manifest_.data(), key);
   edit(door);
   check(door);
   asset_list::edit(manifest_, key) = door;
}

void DoorEdits::set(const std::string& key, const std::string& part, const json::Value& value)
{
   change(key, [&](json::Object& door)
   {
      if (value.is_null())
      {
         door.remove(part);
      }
      else
      {
         door.set(part, value);
      }
   });
}

void DoorEdits::create(const std::string& key, door_assets::Cells cells, const std::string& show,
                       std::optional<size_t> index)
{
   if (!key.starts_with(kKeyPrefix))
   {
      throw DocumentError(message("a door's key is ", kKeyPrefix, "NAME"));
   }

   if (show != doors::kShowTiles && show != doors::kShowOverride)
   {
      throw DocumentError(message("a door shows as ", doors::kShowTiles, " or ", doors::kShowOverride));
   }

   json::Object door = {{"key", key}, {"kind", door_assets::kKind}, {kCells, pair_of(cells.w, cells.h)}};
   start_frames(door, cells, 1, show);
   json::Array open = {new_step(doors::kClosedWord)};

   for (int frame = 0; frame < kNewFrames; frame++)
   {
      open.add(new_step(frame));
   }

   door.set(door_assets::kOpen, open);
   check(door);
   asset_list::add(manifest_, door, index);
}

void DoorEdits::set_cells(const std::string& key, door_assets::Cells cells)
{
   change(key, [&](json::Object& door)
   {
      door_assets::Cells old = door_assets::cells_of(door);
      int layers = door_assets::layers_of(door);
      int64_t frame_tiles = door.integer(kFrameTiles, 0);
      bool has_tiles = door_assets::has_tiles(door);
      door.set(kCells, pair_of(cells.w, cells.h));
      change_cells(door, [&](const json::Array& before)
      {
         return cell_list(cells.count(), [&](int cell)
         {
            int x = cell % cells.w;
            int y = old.h - cells.h + cell / cells.w;
            bool was_there = y >= 0 && x < old.w && y * old.w + x < static_cast<int>(before.size());
            return was_there ? before[static_cast<size_t>(y * old.w + x)]
                 : has_tiles ? json::Value(tile_cell(cell, layers, frame_tiles)) : json::Value(empty_cell(layers));
         });
      });
   });
}

void DoorEdits::set_layers(const std::string& key, int layers)
{
   change(key, [&](json::Object& door)
   {
      if (layers == 1)
      {
         door.remove(kLayers);
      }
      else
      {
         door.set(kLayers, layers);
      }

      change_cells(door, [&](const json::Array& before)
      {
         json::Array fitted;

         for (const json::Value& cell : before)
         {
            json::Array shown = empty_cell(layers);

            for (size_t layer = 0; cell.array() != nullptr && layer < std::min(shown.size(), cell.array()->size());
                 layer++)
            {
               shown.edit(layer) = (*cell.array())[layer];
            }

            if (cell.array() != nullptr)
            {
               fitted.add(shown);
            }
         }

         return fitted;
      });
   });
}

void DoorEdits::set_show(const std::string& key, const std::string& show)
{
   change(key, [&](json::Object& door)
   {
      if (door_assets::show_of(door) == show)
      {
         return;
      }

      for (const char* part : {kSheet, kFrameTiles, kLoadAt, kEntries, kFrames, kShow})
      {
         door.remove(part);
      }

      start_frames(door, door_assets::cells_of(door), door_assets::layers_of(door), show);

      for (const char* which : {door_assets::kOpen, door_assets::kClose})
      {
         if (const json::Array* steps = door.array(which))
         {
            json::Array kept;
            std::ranges::for_each(*steps, [&](const json::Value& step)
            {
               if (is_kept(step))
               {
                  kept.add(step);
               }
            });
            door.set(which, kept.empty() ? json::Array{new_step(doors::kClosedWord)} : kept);
         }
      }
   });
}

void DoorEdits::set_exit(const std::string& key, const std::string& direction)
{
   set(key, "exit", direction == direction_grid::kDirections.front() ? json::Value() : json::Value(direction));
}

void DoorEdits::set_load_at(const std::string& key, std::optional<int> tile)
{
   set(key, kLoadAt, tile ? json::Value(*tile) : json::Value());
}

void DoorEdits::set_frame_tiles(const std::string& key, int tiles)
{
   set(key, kFrameTiles, tiles);
}

void DoorEdits::set_sounds(const std::string& key, const std::string& open, const std::string& close)
{
   json::Object sounds;

   for (const auto& [which, sound] : {std::pair(door_assets::kOpen, open), std::pair(door_assets::kClose, close)})
   {
      if (!sound.empty())
      {
         sounds.set(which, sound);
      }
   }

   set(key, "sounds", sounds.empty() ? json::Value() : json::Value(sounds));
}

void DoorEdits::set_entry(const std::string& key, const door_assets::EntryPlace& place, const json::Value& value)
{
   change(key, [&](json::Object& door)
   {
      json::Array* list = nullptr;

      if (door_assets::has_tiles(door))
      {
         list = door.edit_array(kEntries);
      }
      else if (json::Array* frames = door.edit_array(kFrames); frames != nullptr && place.frame < frames->size())
      {
         list = frames->edit(place.frame).edit_array();
      }

      for (size_t step : {place.cell, place.layer})
      {
         list = list != nullptr && step < list->size() ? list->edit(step).edit_array() : nullptr;
      }

      if (list == nullptr || place.slot >= list->size())
      {
         throw DocumentError(key + " has no such entry");
      }

      list->edit(place.slot) = door_entry::tidied(value);
   });
}

void DoorEdits::set_steps(const std::string& key, const std::string& which,
                          const std::optional<std::vector<door_assets::Step>>& steps)
{
   asset_list::get(manifest_.data(), key);

   if (!steps)
   {
      if (which == door_assets::kOpen)
      {
         throw DocumentError("only the close may be the open reversed");
      }

      set(key, which, {});
      return;
   }

   json::Array list;
   std::ranges::for_each(*steps, [&](const door_assets::Step& step) { list.add(json::Array{step.frame, step.ticks}); });
   set(key, which, list);
}

void DoorEdits::set_sheet(const std::string& key, const std::filesystem::path& source)
{
   std::string relative = document_images::unique_path(manifest_, kSheetFolder,
                                                       sprite_edits::slug(key, door_assets::kKind));
   copy_whole_file(source, manifest_.path().parent_path() / relative);
   set(key, kSheet, json::Object{{"image", relative}, {"indexed", true}});
}

} // namespace jasper
