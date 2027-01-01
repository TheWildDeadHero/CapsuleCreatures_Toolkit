/// @file
/// See tileset_panel.h.
#include "tilesets/tileset_panel.h"

#include <algorithm>
#include <cstdlib>

#include "compilers/png_file.h"
#include "drawing/map_picture.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "tilesets/fixed_place_panel.h"
#include "tilesets/fixed_tileset_edits.h"
#include "tilesets/tile_animation_panel.h"

namespace jasper
{

namespace
{

using tileset_edits::kSide;
using map_picture::kMetatile;

/// Widths in characters, heights in lines, and how much pictures are enlarged.
constexpr float kListsWidth = 28;
constexpr float kMetatilesWidth = 44;
constexpr float kFormatsHeight = 16;
constexpr int kSheetZoom = 3;
constexpr int kMakerZoom = 8;
constexpr int kPreviewZoom = 2;

constexpr const char* kNewName = "metatile";
constexpr Rgb kDefaultKey = {255, 0, 255};

const std::vector<std::string> kImageEndings = {"png"};

/// The slot of a metatile at a pixel, or nothing outside of it.
std::optional<int> slot_at(int x, int y)
{
   bool is_inside = x >= 0 && y >= 0 && x < kMetatile && y < kMetatile;
   return is_inside ? std::optional(y / Tile::kSize * kSide + x / Tile::kSize) : std::nullopt;
}

CellArea area_of(int slot)
{
   return {slot % kSide * Tile::kSize, slot / kSide * Tile::kSize, Tile::kSize, Tile::kSize};
}

std::vector<ListEntry> entries_of(const std::vector<std::string>& names)
{
   std::vector<ListEntry> entries;

   for (const std::string& name : names)
   {
      ListEntry entry;
      entry.id = name;
      entry.text = name;
      entries.push_back(std::move(entry));
   }

   return entries;
}

/// A chosen name if it is still there, else the first one.
std::string settled(const std::string& chosen, const std::vector<std::string>& names)
{
   return contains(names, chosen) ? chosen : names.empty() ? "" : names.front();
}

} // namespace

TilesetPanel::TilesetPanel(World& world) :
   WorldPanel(world), place_(std::make_unique<FixedPlacePanel>(*this)),
   animations_(std::make_unique<TileAnimationPanel>(*this))
{
   for (Panel* panel : inner_panels())
   {
      panel->on_status = [this](const std::string& line) { say(line); };
      panel->on_change = [this] { refresh(); };
   }
}

TilesetPanel::~TilesetPanel() = default;

std::vector<Panel*> TilesetPanel::inner_panels()
{
   return {place_.get(), animations_.get()};
}

void TilesetPanel::leave()
{
   animations_->stop();
}

Document* TilesetPanel::document() const
{
   if (tileset_name_.empty())
   {
      return nullptr;
   }

   try
   {
      return &world().tileset(tileset_name_);
   }
   catch (const StudioError&)
   {
      return nullptr;
   }
}

const json::Object* TilesetPanel::tileset() const
{
   Document* found = document();
   return found != nullptr ? &found->data() : nullptr;
}

Document* TilesetPanel::undo_target() const
{
   return document();
}

std::vector<std::string> TilesetPanel::names_in(std::string_view list) const
{
   const json::Object* data = tileset();
   return data != nullptr ? tileset_edits::names(*data, list) : std::vector<std::string>();
}

std::vector<std::string> TilesetPanel::sheet_names() const
{
   return names_in("sheets");
}

const std::string& TilesetPanel::metatile_name() const
{
   return metatile_name_;
}

const json::Object* TilesetPanel::metatile() const
{
   bool is_there = contains(names_in("metatiles"), metatile_name_);
   return is_there ? &tileset_edits::find(*tileset(), "metatiles", metatile_name_) : nullptr;
}

const TilesetPictures* TilesetPanel::pictures() const
{
   return pictures_.get();
}

bool TilesetPanel::is_fixed() const
{
   const json::Object* data = tileset();
   return data != nullptr && fixed_tileset::place_of(*data) != nullptr;
}

// -- reading ----------------------------------------------------------------------------------------------------------

void TilesetPanel::update()
{
   tileset_name_ = settled(tileset_name_, world().tileset_names());
   sheet_name_ = settled(sheet_name_, sheet_names());
   metatile_name_ = settled(metatile_name_, names_in("metatiles"));
   const json::Object* data = tileset();

   if (data == nullptr)
   {
      pictures_.reset();
      error_ = tileset_name_.empty() ? std::nullopt : world().compiled_tileset(tileset_name_).error;
      gallery_.clear();
      sheet_image_.reset();
      made_from_.clear();
      return;
   }

   if (const json::Object* place = fixed_tileset::place_of(*data))
   {
      auto first = static_cast<int>(place->integer("palette", 0));
      auto owned = static_cast<int>(place->integer("palettes", 1));
      bank_ = std::clamp(bank_, first, first + std::max(0, owned - 1));
   }

   std::string key = message(world().tileset_key(tileset_name_), "|", world().file().revision(), "|", bank_, "|",
                             sheet_name_);

   if (key != made_from_)
   {
      made_from_ = key;
      compile();
   }
}

void TilesetPanel::compile()
{
   Compiled<Tileset> compiled = world().compiled_tileset(tileset_name_);
   error_ = compiled.error;
   pictures_.reset();

   if (compiled.value != nullptr)
   {
      Compiled<CompiledMap> preview;

      if (!compiled.value->metatiles.empty())
      {
         preview = world().compiled_preview(tileset_name_, world().companions(tileset_name_));
         error_ = preview.error;
      }

      pictures_ = std::make_unique<TilesetPictures>(compiled.value, preview.value, bank_);
   }

   gallery_ = pictures_ != nullptr ? pictures_->metatiles() : decltype(gallery_)();
   sheet_image_ = pictures_ != nullptr ? pictures_->sheet(sheet_name_) : nullptr;
}

// -- changing ---------------------------------------------------------------------------------------------------------

bool TilesetPanel::change_tileset(const std::string& label, const std::function<void(Document&)>& work)
{
   Document* found = document();

   if (found == nullptr)
   {
      say(label + ": make or choose a tileset first");
      return false;
   }

   return edit(label, *found, [&]
   {
      std::vector<std::string> followed = world().edit_tileset(label, tileset_name_, work);

      if (!followed.empty())
      {
         say(message("Renumbered ", followed.size(), " map(s) that use every metatile"));
      }
   });
}

void TilesetPanel::choose_tileset(const std::string& name)
{
   tileset_name_ = name;
   sheet_name_.clear();
   metatile_name_.clear();
   picked_.reset();
   animations_->stop();
   refresh();
}

void TilesetPanel::new_tileset()
{
   ask_text("New tileset", "Name:", "", [this](const std::string& name)
   {
      edit("New tileset", world().file(), [&]
      {
         world().add_tileset(name);
         choose_tileset(name);
      });
   });
}

void TilesetPanel::import_sheet()
{
   open_file({"Import a sheet of 8 x 8 tiles", kImageEndings}, [this](const std::filesystem::path& path)
   {
      change_tileset("Import sheet", [&](Document& document)
      {
         sheet_name_ = tileset_edits::add_image_sheet(document, path.stem().string(), png::read(path));
         picked_.reset();
      });
   });
}

void TilesetPanel::import_indexed_sheet()
{
   open_file({"Import an indexed sheet", kImageEndings}, [this](const std::filesystem::path& path)
   {
      change_tileset("Import indexed sheet", [&](Document& document)
      {
         sheet_name_ = tileset_edits::add_indexed_sheet(document, path.stem().string(), path);
         picked_.reset();
      });
   });
}

void TilesetPanel::add_from_blocks()
{
   const Sheet* sheet = pictures_ != nullptr ? pictures_->tileset().sheets.find(sheet_name_) : nullptr;

   if (sheet == nullptr)
   {
      say("Metatiles from sheet blocks: choose a sheet that compiles first");
      return;
   }

   if (is_fixed())
   {
      say("A fixed tileset's metatiles are raw entries: make them in the maker");
      return;
   }

   change_tileset("Metatiles from sheet", [&](Document& document)
   {
      size_t added = tileset_edits::add_metatiles(document.edit_data(), *sheet).size();
      say(message(added, " metatiles added"));
   });
}

void TilesetPanel::set_transparent(const std::optional<std::string>& color)
{
   change_tileset("Transparent color", [&](Document& document)
   {
      tileset_edits::set_transparent(document.edit_data(), sheet_name_, color);
      say(message("Transparent color of ", sheet_name_, ": ", color.value_or("none")));
   });
}

void TilesetPanel::choose_transparent(const std::string* now)
{
   Rgb start = (now != nullptr ? Rgb::parse(*now) : std::nullopt).value_or(kDefaultKey);
   ask_color("Transparent color", start, [this](Rgb color) { set_transparent(color.text()); });
}

std::string TilesetPanel::add_metatile(json::Object& data) const
{
   return is_fixed() ? fixed_tileset::add_metatile(data, kNewName) : tileset_edits::add_metatile(data, kNewName);
}

void TilesetPanel::rename_metatile()
{
   ask_text("Rename metatile", "Name:", metatile_name_, [this, old = metatile_name_](const std::string& name)
   {
      Document* found = document();

      if (found == nullptr || name == old)
      {
         return;
      }

      edit("Rename metatile", *found, [&]
      {
         std::vector<std::string> changed = world().rename_metatile(tileset_name_, old, name);
         metatile_name_ = name;
         say("Renamed; maps updated: " + (changed.empty() ? "none" : join(changed, ", ")));
      });
   });
}

void TilesetPanel::delete_metatile()
{
   change_tileset("Delete metatile", [&](Document& document)
   {
      tileset_edits::remove_metatile(document.edit_data(), metatile_name_);
   });
}

// -- the sheet --------------------------------------------------------------------------------------------------------

void TilesetPanel::use_sheet(const PictureEvent& event)
{
   if (sheet_image_ == nullptr)
   {
      return;
   }

   switch (event.kind)
   {
   case PictureEvent::Kind::Press:
      if (event.is_secondary)
      {
         break;
      }

      if (picks_color_)
      {
         pick_color(event.x, event.y);
         break;
      }

      anchor_ = Cell{event.x / Tile::kSize, event.y / Tile::kSize};
      pick_to(event.x, event.y);
      break;

   case PictureEvent::Kind::Drag:
      pick_to(event.x, event.y);
      break;

   case PictureEvent::Kind::Release:
      anchor_.reset();
      break;

   default:
      break;
   }
}

void TilesetPanel::pick_to(int pixel_x, int pixel_y)
{
   if (!anchor_)
   {
      return;
   }

   int columns = sheet_image_->w / Tile::kSize;
   int rows = sheet_image_->h / Tile::kSize;
   int x = std::clamp(pixel_x / Tile::kSize, 0, columns - 1);
   int y = std::clamp(pixel_y / Tile::kSize, 0, rows - 1);
   int left = x < anchor_->x ? anchor_->x - 1 : anchor_->x;
   int top = y < anchor_->y ? anchor_->y - 1 : anchor_->y;
   SheetPick next = {sheet_name_, top * columns + left, std::min(std::abs(x - anchor_->x) + 1, kSide),
                     std::min(std::abs(y - anchor_->y) + 1, kSide)};

   if (next != picked_)
   {
      picked_ = next;
      refresh();
   }
}

void TilesetPanel::pick_color(int x, int y)
{
   picks_color_ = false;
   Document* found = document();
   std::optional<Rgb> color = found != nullptr ? tileset_edits::source_color(*found, sheet_name_, x, y) : std::nullopt;

   if (color)
   {
      set_transparent(color->text());
   }
   else
   {
      say("Could not read that pixel of the source image");
      refresh();
   }
}

std::optional<Carried> TilesetPanel::carried()
{
   std::optional<tileset_edits::TileRows> rows = picked_ ? rows_of(*picked_, 0) : std::nullopt;

   if (!rows)
   {
      return std::nullopt;
   }

   anchor_.reset();
   json::Object text = {{"tileset", tileset_name_}, {"sheet", picked_->sheet}, {"index", picked_->index},
                        {"w", picked_->w}, {"h", picked_->h}};
   return Carried{json::format_flat(text), pictures_->block(*rows)};
}

std::optional<SheetPick> TilesetPanel::dropped(const std::string& text) const
{
   json::Value parsed;

   try
   {
      parsed = json::parse(text);
   }
   catch (const StudioError&)
   {
      return std::nullopt;
   }

   const json::Object* given = parsed.object();

   if (given == nullptr || !given->get("tileset").is(tileset_name_))
   {
      return std::nullopt;
   }

   return SheetPick{given->text_or("sheet", ""), static_cast<int>(given->integer("index", 0)),
                    static_cast<int>(given->integer("w", 1)), static_cast<int>(given->integer("h", 1))};
}

std::optional<tileset_edits::TileRows> TilesetPanel::rows_of(const SheetPick& picked, int flips) const
{
   const Sheet* sheet = pictures_ != nullptr ? pictures_->tileset().sheets.find(picked.sheet) : nullptr;
   return sheet != nullptr ? std::optional(tileset_edits::block(picked, sheet->image.w / Tile::kSize, flips))
                           : std::nullopt;
}

// -- the metatile maker -----------------------------------------------------------------------------------------------

void TilesetPanel::use_maker(const PictureEvent& event)
{
   std::optional<int> slot = slot_at(event.x, event.y);

   switch (event.kind)
   {
   case PictureEvent::Kind::Press:
      if (!event.is_secondary && !picked_)
      {
         say("Pick a tile on the sheet first (or drag tiles here from it)");
         break;
      }

      stroke_ = slot ? std::optional(Stroke{!event.is_secondary, {*slot}}) : std::nullopt;
      refresh();
      break;

   case PictureEvent::Kind::Drag:
      if (slot && stroke_ && std::ranges::find(stroke_->slots, *slot) == stroke_->slots.end())
      {
         stroke_->slots.push_back(*slot);
         refresh();
      }

      break;

   case PictureEvent::Kind::Release:
      if (std::optional<Stroke> done = std::exchange(stroke_, std::nullopt))
      {
         finish(*done);
      }

      break;

   case PictureEvent::Kind::Hover:
      hover(slot);
      break;

   case PictureEvent::Kind::Leave:
      hover(std::nullopt);
      break;

   case PictureEvent::Kind::Key:
      if (hovered_ && (event.key == "h" || event.key == "v"))
      {
         flip(*hovered_, event.key == "h" ? Tile::kFlipH : Tile::kFlipV);
      }

      break;
   }
}

void TilesetPanel::hover(std::optional<int> slot)
{
   if (slot != hovered_)
   {
      hovered_ = slot;
      refresh();
   }
}

void TilesetPanel::finish(const Stroke& stroke)
{
   std::optional<tileset_edits::TileRows> rows = tileset_edits::TileRows{{std::nullopt}};

   if (stroke.stamps)
   {
      rows = picked_ ? rows_of(*picked_, flips_) : std::nullopt;
   }

   if (!rows || (!stroke.stamps && metatile_name_.empty()))
   {
      refresh();
      return;
   }

   std::vector<Placed> blocks;

   for (int slot : stroke.slots)
   {
      blocks.emplace_back(slot, *rows);
   }

   put(stroke.stamps ? "Set tile" : "Clear tile", blocks);
}

bool TilesetPanel::put(const std::string& label, const std::vector<Placed>& blocks)
{
   std::string chosen = metatile_name_;
   bool is_done = change_tileset(chosen.empty() ? "New metatile" : label, [&](Document& document)
   {
      json::Object& data = document.edit_data();
      std::string name = chosen.empty() ? add_metatile(data) : chosen;

      for (const Placed& block : blocks)
      {
         if (is_fixed())
         {
            put_entries(data, name, block);
         }
         else
         {
            tileset_edits::place(data, name, block.first, block.second);
         }
      }

      metatile_name_ = name;
   });

   if (!is_done)
   {
      metatile_name_ = chosen;
      refresh();
   }

   return is_done;
}

void TilesetPanel::put_entries(json::Object& data, const std::string& name, const Placed& block) const
{
   const auto& [slot, rows] = block;
   std::string sheet = fixed_tileset::place_of(data)->text_or("sheet", "");
   int64_t first = fixed_tileset::place_of(data)->integer("tile", 0);
   int columns = static_cast<int>(rows.front().size());

   for (const tileset_edits::Landing& at : tileset_edits::landing(columns, static_cast<int>(rows.size()), slot))
   {
      const std::optional<TileRef>& ref = rows[static_cast<size_t>(at.row)][static_cast<size_t>(at.column)];

      if (ref && ref->sheet != sheet)
      {
         throw DocumentError(message("raw entries name VRAM tiles: pick tiles of the placement's sheet (",
                                     sheet.empty() ? "none" : sheet, "), not ", ref->sheet));
      }

      std::optional<fixed_tileset::Entry> entry;

      if (ref)
      {
         entry = {first + ref->index, ref->flips, bank_};
      }

      fixed_tileset::set_entry(data, name, at.slot, entry);
   }
}

bool TilesetPanel::drop(const std::string& text, int x, int y)
{
   std::optional<int> slot = slot_at(x, y);
   std::optional<SheetPick> pick = dropped(text);
   std::optional<tileset_edits::TileRows> rows = pick ? rows_of(*pick, flips_) : std::nullopt;
   return slot && rows && put("Drop tiles", {{*slot, *rows}});
}

bool TilesetPanel::drop_on_list(const std::string& text)
{
   std::string kept = std::exchange(metatile_name_, "");

   if (drop(text, 0, 0))
   {
      return true;
   }

   metatile_name_ = kept;
   return false;
}

void TilesetPanel::flip(int slot, int flip)
{
   const json::Object* chosen = metatile();

   if (chosen == nullptr)
   {
      return;
   }

   change_tileset("Flip tile", [&](Document& document)
   {
      if (const json::Array* entries = chosen->array("entries"))
      {
         const int64_t* number = (*entries)[static_cast<size_t>(slot)].integer();
         fixed_tileset::Entry entry = fixed_tileset::Entry::from(number != nullptr ? *number : 0);
         entry.flips ^= flip;
         fixed_tileset::set_entry(document.edit_data(), metatile_name_, slot, entry);
      }
      else
      {
         tileset_edits::toggle_flip(document.edit_data(), metatile_name_, slot, flip);
      }
   });
}

// -- what it shows ----------------------------------------------------------------------------------------------------

Node TilesetPanel::view()
{
   update();
   return nodes::split(true, {
      lists_view().with({.width = kListsWidth}),
      nodes::split(false, {sheet_view().with({.fills = true}), formats_view().with({.height = kFormatsHeight})})
         .with({.fills = true}),
      metatiles_view().with({.width = kMetatilesWidth}),
   }).with({.fills = true});
}

Node TilesetPanel::lists_view()
{
   ListNode tilesets;
   tilesets.entries = entries_of(world().tileset_names());
   tilesets.selected = tileset_name_;
   tilesets.select = [this](const std::string& name) { choose_tileset(name); };

   ListNode sheets;
   sheets.entries = entries_of(sheet_names());
   sheets.selected = sheet_name_;
   sheets.select = [this](const std::string& name)
   {
      sheet_name_ = name;
      picked_.reset();
      refresh();
   };

   return nodes::column({
      nodes::label("Tilesets", TextStyle::Heading),
      Node{std::move(tilesets)}.with({.key = kTilesets, .fills = true}),
      nodes::button("New tileset...", [this] { new_tileset(); }),
      nodes::label("Sheets", TextStyle::Heading),
      Node{std::move(sheets)}.with({.key = kSheets, .fills = true}),
      nodes::button("Import sheet image...", [this] { import_sheet(); })
         .with({.tip = "A PNG of 8x8 tiles; its colors become the palette (up to 15)",
                .enabled = tileset() != nullptr}),
      nodes::button("Metatiles from sheet blocks", [this] { add_from_blocks(); })
         .with({.tip = "One metatile per non-empty 16x16 block of the shown sheet", .enabled = !sheet_name_.empty()}),
   });
}

Node TilesetPanel::sheet_view()
{
   const json::Object* shown = sheet_name_.empty() ? nullptr : &tileset_edits::find(*tileset(), "sheets", sheet_name_);
   bool takes_color = shown != nullptr && shown->contains("image") && !is_fixed();
   const std::string* color = shown != nullptr ? shown->text("transparent") : nullptr;
   std::string color_text = color != nullptr ? *color
                                             : shown == nullptr ? "" : takes_color ? "none" : "palette entry 0";
   std::optional<Rgb> parsed = color != nullptr ? Rgb::parse(*color) : std::nullopt;

   PictureNode picture;
   picture.image = sheet_image_ != nullptr
      ? sheet_image_ : std::make_shared<const PixelImage>(PixelImage::blank(Tile::kSize, Tile::kSize));
   picture.zoom = kSheetZoom;
   picture.line_step = Tile::kSize;
   picture.strong_line_step = kMetatile;
   picture.picks_pixel = picks_color_;
   picture.on_event = [this](const PictureEvent& event) { use_sheet(event); };
   picture.carry = [this] { return picks_color_ ? std::nullopt : carried(); };

   if (picked_ && sheet_image_ != nullptr)
   {
      int columns = sheet_image_->w / Tile::kSize;
      picture.frames = {{picked_->index % columns * Tile::kSize, picked_->index / columns * Tile::kSize,
                         picked_->w * Tile::kSize, picked_->h * Tile::kSize}};
   }

   return nodes::column({
      nodes::scroll(Node{std::move(picture)}.with(
         {.key = kSheet, .tip = "Click a tile, or drag across up to 2x2 tiles, then drag them out onto the metatile"}))
         .with({.fills = true}),
      nodes::row({
         nodes::label("Transparent color:"),
         parsed ? std::optional(nodes::swatch(*parsed)) : std::nullopt,
         nodes::label(color_text),
         nodes::check("Pick from sheet", picks_color_, [this](bool is_on)
         {
            picks_color_ = is_on;

            if (is_on)
            {
               say("Click the color on the sheet that should become transparent");
            }

            refresh();
         }).with({.tip = "Click a pixel of the sheet: every pixel of that color becomes transparent",
                  .enabled = takes_color}),
         nodes::button("Choose...", [this, color = color != nullptr ? std::optional(*color) : std::nullopt]
         {
            choose_transparent(color ? &*color : nullptr);
         }).with({.enabled = takes_color}),
         nodes::button("None", [this] { set_transparent(std::nullopt); })
            .with({.tip = "No transparent color", .enabled = takes_color}),
      }),
      is_fixed() ? std::optional(bank_row()) : std::nullopt,
      nodes::row({
         nodes::label(picked_text()).with({.fills = true}),
         flip_check("Flip H", Tile::kFlipH, "left to right"),
         flip_check("Flip V", Tile::kFlipV, "top to bottom"),
      }),
   });
}

std::string TilesetPanel::picked_text() const
{
   if (!picked_)
   {
      return "Pick tiles (click, or drag across up to 2x2), then drag them onto the metatile.";
   }

   std::string size = picked_->w * picked_->h > 1 ? message(" (", picked_->w, "x", picked_->h, " tiles)") : "";
   return message("Picked ", picked_->sheet, ":", picked_->index, size,
                  ": drag it onto the metatile, or click a tile there");
}

Node TilesetPanel::flip_check(const std::string& label, int flip, const std::string& direction)
{
   return nodes::check(label, (flips_ & flip) != 0, [this, flip](bool is_on)
   {
      flips_ = (flips_ & ~flip) | (is_on ? flip : 0);
      refresh();
   }).with({.tip = message("Place the picked tiles mirrored ", direction, " (a 2x2 block mirrors as a whole)")});
}

Node TilesetPanel::bank_row()
{
   return nodes::row({
      nodes::number("Bank", bank_, 0, kMaxPalettes - 1, [this](int64_t bank)
      {
         bank_ = static_cast<int>(bank);
         refresh();
      }).with({.tip = "The palette bank the sheet is shown in, and the bank of the entries picked tiles make"}),
      nodes::label("Pictures drawn with: " + join(world().companions(tileset_name_), ", "), TextStyle::Muted)
         .with({.fills = true}),
   });
}

Node TilesetPanel::formats_view()
{
   Panel& shown = formats_ == kPlace ? static_cast<Panel&>(*place_) : *animations_;
   return nodes::tabs({{kPlace, "Fixed placement"}, {kAnimations, "Animations"}}, formats_,
                      nodes::scroll(nodes::embedded(shown)).with({.key = formats_, .fills = true}),
                      [this](const std::string& id)
   {
      animations_->stop();
      formats_ = id;
      refresh();
   });
}

Node TilesetPanel::metatiles_view()
{
   GalleryNode list;
   list.selected = metatile_name_;

   for (const std::string& name : names_in("metatiles"))
   {
      size_t at = list.items.size();
      list.items.push_back({name, at < gallery_.size() ? gallery_[at] : nullptr});
   }

   list.select = [this](const std::string& name)
   {
      metatile_name_ = name;
      refresh();
   };
   list.drop = [this](const std::string& text) { return drop_on_list(text); };

   const json::Object* chosen = metatile();
   bool has_one = chosen != nullptr;
   std::shared_ptr<const PixelImage> shown;

   if (has_one && pictures_ != nullptr)
   {
      shown = std::make_shared<const PixelImage>(pictures_->metatile(*chosen));
   }

   return nodes::column({
      nodes::label("Metatiles", TextStyle::Heading),
      Node{std::move(list)}.with({.key = kMetatiles, .fills = true}),
      nodes::label(has_one ? "Metatile: " + metatile_name_
                           : "No metatile chosen: drop tiles on the maker below, or New"),
      nodes::row({
         nodes::button("New", [this]
         {
            change_tileset("New metatile", [this](Document& document)
            {
               metatile_name_ = add_metatile(document.edit_data());
            });
         }).with({.enabled = tileset() != nullptr}),
         nodes::button("Rename...", [this] { rename_metatile(); }).with({.enabled = has_one}),
         nodes::button("Delete", [this] { delete_metatile(); }).with({.enabled = has_one}),
      }),
      nodes::row({
         maker_view(shown),
         shown != nullptr ? std::optional(Node{PictureNode{.image = shown, .zoom = kPreviewZoom}}) : std::nullopt,
      }),
      nodes::label("Drag tiles from the sheet onto the metatile (or onto the list above for a new one). Click stamps "
                   "the picked tiles, right click clears, H / V mirror the tile under the mouse.", TextStyle::Muted),
      nodes::label("Metatiles are graphics only. Behavior, collision, elevation, encounters and environment tags are "
                   "painted on the map's attribute layer (Map tab).", TextStyle::Muted),
      error_ ? std::optional(nodes::label("Not compiling: " + *error_, TextStyle::Error)) : std::nullopt,
   });
}

Node TilesetPanel::maker_view(const std::shared_ptr<const PixelImage>& shown)
{
   PictureNode picture;
   picture.image = shown != nullptr ? shown
                                    : std::make_shared<const PixelImage>(PixelImage::blank(kMetatile, kMetatile));
   picture.zoom = kMakerZoom;
   picture.line_step = Tile::kSize;
   picture.is_checkered = true;
   picture.hint = metatile() == nullptr ? "Drop tiles for a new metatile" : "";
   picture.on_event = [this](const PictureEvent& event) { use_maker(event); };
   picture.drop = [this](const std::string& text, int x, int y) { return drop(text, x, y); };

   std::vector<int> marked;

   if (stroke_)
   {
      marked = stroke_->slots;
   }
   else if (hovered_)
   {
      for (const tileset_edits::Landing& at : tileset_edits::landing(picked_ ? picked_->w : 1, picked_ ? picked_->h : 1,
                                                                     *hovered_))
      {
         marked.push_back(at.slot);
      }
   }

   std::ranges::transform(marked, std::back_inserter(picture.frames), area_of);

   if (stroke_ && !stroke_->stamps)
   {
      picture.shaded = picture.frames;
   }

   return Node{std::move(picture)}.with(
      {.key = kMaker, .tip = "Drag tiles here from the sheet, or click to stamp the picked tiles. Right click clears a "
                             "tile; H / V mirror the tile under the mouse."});
}

} // namespace jasper
