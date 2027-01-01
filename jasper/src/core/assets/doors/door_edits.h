/// @file
/// The door assets of a manifest. Every change is compiled before it is kept, and refused when it fails; each belongs
/// inside the manifest's edit().
#pragma once

#include <array>
#include <filesystem>
#include <optional>
#include <string>
#include <vector>

#include "assets/asset_checks.h"
#include "documents/document.h"
#include "json/value.h"

namespace jasper
{

/// Reads what a door asset says.
namespace door_assets
{

/// The kind of a door asset.
inline constexpr const char* kKind = "door";

/// @name Its two lists of steps
///@{
inline constexpr const char* kOpen = "open";
inline constexpr const char* kClose = "close";
///@}

/// Ticks of a new step.
inline constexpr int64_t kNewTicks = 4;

/// The entries of a cell's layer, in order.
inline constexpr std::array<const char*, 4> kSlots = {"top-left", "top-right", "bottom-left", "bottom-right"};

/// Metatiles across and down.
struct Cells
{
   int w;
   int h;

   int count() const
   {
      return w * h;
   }
};

/// A step: a frame's number or the word for the closed door, and its display frames.
struct Step
{
   json::Value frame;
   int64_t ticks;
};

Cells cells_of(const json::Object& door);

/// The map layers it covers.
int layers_of(const json::Object& door);

/// How its frames show: doors::kShowTiles or doors::kShowOverride.
std::string show_of(const json::Object& door);

/// Whether its frames load tiles.
bool has_tiles(const json::Object& door);

/// Whether it closes with the opening steps backwards.
bool is_reverse(const json::Object& door);

/// A place of an entry.
struct EntryPlace
{
   size_t cell;        ///< Top row first.
   size_t layer;
   size_t slot;        ///< The place in kSlots.
   size_t frame = 0;   ///< The frame, of a door that overrides entries.
};

/// An entry, or null when there is none there.
json::Value entry_of(const json::Object& door, const EntryPlace& place);

/// The steps of kOpen or kClose.
std::vector<Step> steps_of(const json::Object& door, const std::string& which);

/// The frame shown in each display frame of kOpen or kClose.
std::vector<json::Value> timeline(const json::Object& door, const std::string& which);

} // namespace door_assets

class DoorEdits
{
public:
   /// @param manifest  the manifest; it must outlive this
   DoorEdits(Document& manifest, AssetRules rules);

   /// Adds a door that compiles: with an empty sheet, or with empty map entries.
   void create(const std::string& key, door_assets::Cells cells = {1, 1}, const std::string& show = "tiles",
               std::optional<size_t> index = {});

   /// Changes its size. Its cells stay where they are above the bottom-left one.
   void set_cells(const std::string& key, door_assets::Cells cells);
   void set_layers(const std::string& key, int layers);

   /// Changes how its frames show; they start empty, and steps that name frames there are no more go.
   void set_show(const std::string& key, const std::string& show);

   /// Changes the direction a walker who arrives on the door walks out.
   void set_exit(const std::string& key, const std::string& direction);

   /// @param tile  the map tile its tiles load at, or nothing for the end of the map's tile area
   void set_load_at(const std::string& key, std::optional<int> tile);
   void set_frame_tiles(const std::string& key, int tiles);

   /// Changes the sounds; an empty name is none.
   void set_sounds(const std::string& key, const std::string& open, const std::string& close);
   void set_entry(const std::string& key, const door_assets::EntryPlace& place, const json::Value& value);

   /// @param steps  the steps, or nothing to close with the opening backwards
   void set_steps(const std::string& key, const std::string& which,
                  const std::optional<std::vector<door_assets::Step>>& steps);

   /// Gives a door a palette PNG as its sheet: the frames one after another, whose pixels are indices into the map's
   /// banks. The file is copied beside the manifest at once.
   void set_sheet(const std::string& key, const std::filesystem::path& source);

private:
   void check(const json::Object& door) const;

   template <typename Change>
   void change(const std::string& key, const Change& edit);

   /// Sets a part; null takes it away.
   void set(const std::string& key, const std::string& part, const json::Value& value);

   Document& manifest_;
   AssetRules rules_;
};

} // namespace jasper
