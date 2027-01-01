/// @file
/// See door_panel.h.
#include "asset_panels/door_panel.h"

#include <algorithm>

#include "assets/asset_list.h"
#include "assets/doors/door_entry.h"
#include "assets/doors/door_sounds.h"
#include "compilers/assets/direction_grid.h"
#include "compilers/assets/door_compiler.h"
#include "compilers/assets/sprite_compiler.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr float kListWidth = 26;
constexpr float kPreviewWidth = 52;
constexpr float kEntryRows = 8;
constexpr float kStepRows = 7;
constexpr float kFrameWidth = 8;
constexpr const char* kNewKey = "door:NEW DOOR";
constexpr int kDecimal = 10;

std::string sheet_text(const json::Object& door)
{
   constexpr size_t kSides = 2;

   if (!door_assets::has_tiles(door))
   {
      return "(an override door has no sheet)";
   }

   const json::Object* sheet = door.child("sheet");

   if (sheet != nullptr && sheet->text("image") != nullptr)
   {
      return message(*sheet->text("image"), " (indexed: pixels are map bank indices)");
   }

   const json::Array* size = sheet != nullptr ? sheet->array("size") : nullptr;
   return size != nullptr && size->size() == kSides ? message("shapes, ", json::words((*size)[0]), "x",
                                                              json::words((*size)[1]))
                                                    : "shapes, ?x?";
}

/// The sound of opening or closing, or an empty text.
std::string sound_of(const json::Object& door, const char* which)
{
   const json::Object* sounds = door.child("sounds");
   return sounds != nullptr ? sounds->text_or(which, "") : "";
}

} // namespace

DoorPanel::DoorPanel(AssetSession& session) : AssetPanel(session), preview_(session)
{
   adopt(preview_);
}

const json::Object* DoorPanel::door() const
{
   const json::Object* found = key_.empty() ? nullptr : asset_list::find(manifest().data(), key_);
   return found != nullptr && found->text_or("kind", "") == door_assets::kKind ? found : nullptr;
}

void DoorPanel::stop()
{
   preview_.stop();
}

void DoorPanel::documents_changed()
{
   key_ = kept_choice(asset_list::keys(manifest().data(), door_assets::kKind), key_);
   const json::Object* shown = door();
   report_ = {};
   compiled_.reset();
   sound_problems_.clear();

   if (shown != nullptr)
   {
      report_ = asset_checks::compile(manifest(), *shown, session().rules());

      if (report_.compiled != nullptr && !report_.compiled->doors.empty())
      {
         // Shares the whole compile's life.
         compiled_ = {report_.compiled, &report_.compiled->doors.front()};
      }

      if (const json::Object* sounds = shown->child("sounds"); sounds != nullptr && !sounds->empty())
      {
         sound_problems_ = DoorSounds::of(manifest()).problems(*shown);
      }
   }

   preview_.show(key_, compiled_);
}

void DoorPanel::pick(const std::string& key)
{
   key_ = key;
   entry_frame_ = 0;
   picked_steps_.clear();
   preview_.forget_frame();
   documents_changed();
   refresh();
}

bool DoorPanel::change(const std::string& label, const std::function<void(DoorEdits& edits)>& edit_door) const
{
   return edit(label, [&]
   {
      DoorEdits edits(manifest(), session().rules());
      edit_door(edits);
   });
}

template <typename Number>
std::function<void(int64_t)> DoorPanel::setter(const std::string& label,
                                               void (DoorEdits::*set)(const std::string&, Number)) const
{
   return [this, label, set](int64_t number)
   {
      change(label, [&](DoorEdits& edits) { (edits.*set)(key_, static_cast<int>(number)); });
   };
}

// -- the view ---------------------------------------------------------------------------------------------------------

Node DoorPanel::view()
{
   const json::Object* shown = door();
   Node settings = shown != nullptr ? nodes::scroll(form(*shown)) : nodes::label("No door: New... makes one.");
   return nodes::split(true, {door_list().with({.width = kListWidth}), std::move(settings).with({.fills = true}),
                              nodes::embedded(preview_).with({.key = "preview", .width = kPreviewWidth})})
      .with({.fills = true});
}

Node DoorPanel::door_list()
{
   std::vector<ListEntry> entries;
   std::ranges::transform(asset_list::keys(manifest().data(), door_assets::kKind), std::back_inserter(entries),
                          [this](const std::string& key) { return entry_of(key); });
   bool has_door = !key_.empty();

   return nodes::column({
      nodes::label("Doors"),
      nodes::list(std::move(entries), key_, [this](const std::string& key) { pick(key); })
         .with({.key = kDoors, .fills = true}),
      nodes::row({
         nodes::button("New...", [this] { ask_new(); }).with({.tip = "A door that compiles: an empty sheet of frames"}),
         nodes::button("Rename...", [this] { ask_rename(); }).with({.enabled = has_door}),
      }),
      nodes::button("Delete", [this]
      {
         edit("Delete door", [this] { asset_list::remove(manifest(), key_); });
      }).with({.enabled = has_door}),
   });
}

Node DoorPanel::form(const json::Object& shown)
{
   door_assets::Cells cells = door_assets::cells_of(shown);
   auto set_cells = [this](door_assets::Cells wanted)
   {
      change("Door cells", [&](DoorEdits& edits) { edits.set_cells(key_, wanted); });
   };
   std::optional<Node> error;
   std::optional<Node> sounds;

   if (report_.error)
   {
      error = nodes::label(*report_.error, TextStyle::Error).with({.key = kError});
   }

   if (!sound_problems_.empty())
   {
      sounds = nodes::label(join(sound_problems_, "\n"), TextStyle::Warning).with({.key = kSoundProblems});
   }

   return nodes::column({
      nodes::row({
         nodes::number("Cells", cells.w, 1, doors::kMaxCells,
                       [set_cells, cells](int64_t w) { set_cells({static_cast<int>(w), cells.h}); })
            .with({.key = "width"}),
         nodes::number("x", cells.h, 1, doors::kMaxCells,
                       [set_cells, cells](int64_t h) { set_cells({cells.w, static_cast<int>(h)}); })
            .with({.key = "height"}),
         nodes::label("(the anchor is the bottom-left one)", TextStyle::Muted),
      }),
      nodes::number("Map layers", door_assets::layers_of(shown), 1, doors::kMaxLayers,
                    setter("Door layers", &DoorEdits::set_layers)),
      nodes::choice("Frames show as", {doors::kShowTiles, doors::kShowOverride}, door_assets::show_of(shown),
                    [this](const std::string& show)
      {
         change("Door frames", [&](DoorEdits& edits) { edits.set_show(key_, show); });
      }).with({.tip = "tiles: the frames' tiles load into the map's tile area and the entries draw them; override: "
                      "each frame is the cells' own map entries"}),
      sheet(shown),
      door_assets::has_tiles(shown) ? std::optional(loading(shown)) : std::nullopt,
      nodes::choice("Exit", direction_grid::kDirections, shown.text_or("exit", direction_grid::kDirections.front()),
                    [this](const std::string& direction)
      {
         change("Door", [&](DoorEdits& edits) { edits.set_exit(key_, direction); });
      }).with({.tip = "The direction a walker arriving on the door walks out"}),
      sound("Open sound", shown, door_assets::kOpen),
      sound("Close sound", shown, door_assets::kClose),
      error,
      sounds,
      entries(shown),
      nodes::row({steps(shown, door_assets::kOpen, "Open").with({.fills = true}),
                  steps(shown, door_assets::kClose, "Close").with({.fills = true})}),
   }).with({.key = message("form ", key_)});
}

Node DoorPanel::sheet(const json::Object& shown) const
{
   return nodes::row({
      nodes::label(message("Sheet: ", sheet_text(shown))).with({.key = "sheet", .fills = true}),
      nodes::button("Indexed sheet...", [this]
      {
         open_file({"Indexed door sheet", {"png"}}, [this](const std::filesystem::path& path)
         {
            change("Door sheet", [&](DoorEdits& edits) { edits.set_sheet(key_, path); });
         });
      }).with({.tip = "A palette PNG of the frames, one after another in reading order; its pixels are indices into "
                      "the map bank each entry names", .enabled = door_assets::has_tiles(shown)}),
   });
}

Node DoorPanel::loading(const json::Object& shown) const
{
   bool is_at_end = shown.get("load_at", doors::kLoadAtEnd).is(doors::kLoadAtEnd);
   int place = compiled_ != nullptr ? compiled_->load_at : 0;
   auto set = [this](std::optional<int> tile)
   {
      change("Door", [&](DoorEdits& edits) { edits.set_load_at(key_, tile); });
   };

   return nodes::column({
      nodes::number("Tiles per frame", shown.integer("frame_tiles", 1), 1, doors::kMapTiles,
                    setter("Door", &DoorEdits::set_frame_tiles)),
      nodes::check("Loaded at the end of the map's tile area", is_at_end, [set, place](bool is_on)
      {
         set(is_on ? std::nullopt : std::optional(place));
      }).with({.key = "load at end"}),
      nodes::number("Loaded at", place, 0, doors::kMapTiles - 1, [set](int64_t tile) { set(static_cast<int>(tile)); })
         .with({.enabled = !is_at_end}),
   });
}

Node DoorPanel::sound(const std::string& label, const json::Object& shown, const char* which) const
{
   std::string open = sound_of(shown, door_assets::kOpen);
   std::string close = sound_of(shown, door_assets::kClose);
   bool is_open = which == std::string_view(door_assets::kOpen);

   return nodes::text(label, is_open ? open : close, [this, is_open, open, close](const std::string& text)
   {
      std::string name = trimmed(text);

      if (name != (is_open ? open : close))
      {
         change("Door", [&](DoorEdits& edits)
         {
            edits.set_sounds(key_, is_open ? name : open, is_open ? close : name);
         });
      }
   }).with({.tip = "sound:NAME: a sound asset of the manifest or a constant of the game's scripts (the sound ids "
                   "`sound se NAME` plays); the editor checks it, the engine does not yet; empty: none"});
}

// -- its map entries --------------------------------------------------------------------------------------------------

Node DoorPanel::entries(const json::Object& shown)
{
   door_assets::Cells cells = door_assets::cells_of(shown);
   auto layers = static_cast<size_t>(std::max(1, door_assets::layers_of(shown)));
   bool has_tiles = door_assets::has_tiles(shown);
   const json::Array* given = shown.array("frames");
   size_t frames = has_tiles || given == nullptr ? 1 : std::max<size_t>(1, given->size());
   entry_frame_ = std::min(entry_frame_, frames - 1);

   TableNode table = {};
   table.columns = {{.title = "Cell and layer"}};
   std::ranges::transform(door_assets::kSlots, std::back_inserter(table.columns), [](const char* slot)
   {
      return TableNode::Column{.title = slot, .is_text = true};
   });

   auto across = static_cast<size_t>(std::max(1, cells.w));

   for (size_t row = 0; row < static_cast<size_t>(std::max(0, cells.count())) * layers; row++)
   {
      size_t cell = row / layers;
      size_t layer = row % layers;
      std::vector<TableNode::Cell>& shown_row = table.rows.emplace_back();
      shown_row.push_back({message("cell ", cell, " (", cell % across, ",", cell / across, ") layer ", layer)});

      for (size_t slot = 0; slot < door_assets::kSlots.size(); slot++)
      {
         shown_row.push_back({door_entry::text_of(door_assets::entry_of(shown, {cell, layer, slot, entry_frame_}))});
      }
   }

   table.commit = [this, layers](int row, int column, const std::string& text)
   {
      change("Door entry", [&](DoorEdits& edits)
      {
         auto place = static_cast<size_t>(row);
         edits.set_entry(key_, {place / layers, place % layers, static_cast<size_t>(column) - 1, entry_frame_},
                         door_entry::parse(text));
      });
   };

   std::optional<Node> frame;

   if (!has_tiles)
   {
      frame = nodes::number("Frame", static_cast<int64_t>(entry_frame_), 0, static_cast<int64_t>(frames) - 1,
                            [this](int64_t number)
      {
         entry_frame_ = static_cast<size_t>(number);
         refresh();
      }).with({.key = "entry frame"});
   }

   return nodes::column({
      nodes::row({nodes::label("Entries per cell (top row first) and layer"), frame}),
      Node{std::move(table)}.with({.key = kEntries,
                                   .tip = "tK: frame tile K; pB: palette bank B; h / v / hv: flipped; or a raw map "
                                          "entry (0x...)", .height = kEntryRows}),
   });
}

// -- its timing -------------------------------------------------------------------------------------------------------

Node DoorPanel::steps(const json::Object& shown, const std::string& which, const std::string& label)
{
   Steps steps = door_assets::steps_of(shown, which);
   bool is_close = which == door_assets::kClose;
   bool is_reverse = is_close && door_assets::is_reverse(shown);
   auto found = picked_steps_.find(which);
   int picked = found != picked_steps_.end() && found->second < static_cast<int>(steps.size()) ? found->second : -1;

   TableNode table = {};
   table.columns = {{.title = "Frame", .is_text = true, .width = kFrameWidth}, {.title = "Ticks", .is_text = true}};
   table.selected = picked;

   for (const door_assets::Step& step : steps)
   {
      table.rows.push_back({{json::words(step.frame)}, {std::to_string(step.ticks)}});
   }

   table.select = [this, which](int row)
   {
      picked_steps_[which] = row;
      refresh();
   };
   table.commit = [this, which, steps](int row, int column, const std::string& text)
   {
      edit_step(which, steps, static_cast<size_t>(row), column == 0, trimmed(text));
   };

   std::optional<Node> reverse;

   if (is_close)
   {
      reverse = nodes::check("Close: the open steps reversed", is_reverse, [this, which, steps](bool is_on)
      {
         set_steps(which, is_on ? std::nullopt : std::optional(steps), "Door close");
      });
   }

   return nodes::column({
      nodes::label(label),
      Node{std::move(table)}.with({.key = which + kSteps,
                                   .tip = message("A frame number or \"", doors::kClosedWord, "\", drawn on the step's "
                                                  "first display frame, and the display frames it shows (1 to ",
                                                  sprites::kMaxDuration, ")"),
                                   .enabled = !is_reverse, .height = kStepRows}),
      nodes::row({
         nodes::button("Add step", [this, which, steps]
         {
            Steps more = steps;
            more.push_back(steps.empty() ? door_assets::Step{doors::kClosedWord, door_assets::kNewTicks}
                                         : steps.back());
            set_steps(which, more);
         }).with({.key = message("add ", which, " step")}),
         nodes::button("Remove step", [this, which, steps, picked]
         {
            Steps fewer = steps;
            fewer.erase(fewer.begin() + picked);
            set_steps(which, fewer);
         }).with({.key = message("remove ", which, " step"), .enabled = picked >= 0}),
         nodes::button("Play", [this, frames = door_assets::timeline(shown, which)] { preview_.play(frames); })
            .with({.key = message("play ", which), .tip = "Play it at the GBA's frame rate"}),
      }),
      reverse,
   });
}

void DoorPanel::set_steps(const std::string& which, const std::optional<Steps>& steps, const std::string& label) const
{
   change(label, [&](DoorEdits& edits) { edits.set_steps(key_, which, steps); });
}

void DoorPanel::edit_step(const std::string& which, const Steps& steps, size_t row, bool is_frame,
                          const std::string& text) const
{
   std::optional<int64_t> number = whole_number(text, kDecimal);
   bool is_word = is_frame && text == doors::kClosedWord;

   if (row >= steps.size() || (!number && !is_word) || (number && *number < 0))
   {
      refresh();
      say(message("The frame of a step is a number or ", doors::kClosedWord, "; its ticks a number"));
      return;
   }

   Steps changed = steps;

   if (is_frame)
   {
      changed[row].frame = number ? json::Value(*number) : json::Value(text);
   }
   else
   {
      changed[row].ticks = *number;
   }

   set_steps(which, changed);
}

// -- the doors --------------------------------------------------------------------------------------------------------

void DoorPanel::ask_new()
{
   ask_name("New door", "Key", kNewKey, [this](const std::string& key)
   {
      if (change("New door", [&](DoorEdits& edits) { edits.create(key); }))
      {
         pick(key);
      }
   });
}

void DoorPanel::ask_rename()
{
   ask_name("Rename door", "Key", key_, [this, old = key_](const std::string& key)
   {
      edit("Rename door", [&]
      {
         asset_list::rename(manifest(), old, key);
         key_ = key;
      });
   });
}

} // namespace jasper
