/// @file
/// See screen_graphics_panel.h.
#include "asset_panels/screen_graphics_panel.h"

#include <algorithm>

#include "assets/asset_list.h"
#include "assets/screens/screen_colors.h"
#include "assets/screens/screen_images.h"
#include "assets/screens/screen_pictures.h"
#include "assets/screens/screen_tiles.h"
#include "errors.h"
#include "text.h"
#include "unicode.h"

namespace jasper
{

namespace
{

constexpr float kListWidth = 32;
constexpr float kFormWidth = 56;
constexpr int kStartZoom = 3;
constexpr int kMaxZoom = 9;
constexpr int kPickerZoom = 2;
constexpr float kStripHeight = 8;
constexpr const char* kGray = "(gray ramp)";
constexpr const char* kNoTiles = "(none)";
constexpr const char* kNewName = "NEW";
constexpr const char* kImport = "Import indexed PNG";

const std::vector<std::string> kImportWays = {"a screen background (tiles, tilemap, palette)",
                                              "sprite frames (tiles in reading order, palette)"};

} // namespace

ScreenGraphicsPanel::ScreenGraphicsPanel(AssetSession& session) :
   AssetPanel(session), zoom_(kStartZoom), tile_form_(form_host()), map_form_(form_host()), palette_form_(form_host())
{
   palette_form_.ask_color = [this](Rgb start, std::function<void(Rgb)> then)
   {
      ask_color("Color", start, std::move(then));
   };
}

ScreenFormHost ScreenGraphicsPanel::form_host()
{
   return {
      .edit = [this](const std::string& label, const ScreenFormHost::Edits& edits)
      {
         return !key_.empty() && edit(label, [&]
         {
            ScreenGraphics graphics(manifest(), session().rules());
            edits(graphics, key_);
         });
      },
      .refresh = [this] { refresh(); },
      .say = [this](const std::string& line) { say(line); },
   };
}

const json::Object* ScreenGraphicsPanel::asset() const
{
   const json::Object* found = key_.empty() ? nullptr : asset_list::find(manifest().data(), key_);
   return found != nullptr && screen_graphics::is_graphics(*found) ? found : nullptr;
}

std::string ScreenGraphicsPanel::kind() const
{
   const json::Object* shown = asset();
   return shown != nullptr ? shown->text_or("kind", "") : "";
}

std::vector<std::string> ScreenGraphicsPanel::keys_of(const std::string& kind) const
{
   return asset_list::keys(manifest().data(), kind);
}

void ScreenGraphicsPanel::keep(Companion& companion, const std::string& kind) const
{
   std::vector<std::string> keys = keys_of(kind);
   bool is_none = companion.is_chosen && companion.key.empty();

   if (!is_none && !contains(keys, companion.key))
   {
      companion.key = keys.empty() ? "" : keys.front();
   }
}

void ScreenGraphicsPanel::show_asset(const std::string& key)
{
   key_ = key;
   tile_form_.reset();
   documents_changed();
   refresh();
}

void ScreenGraphicsPanel::documents_changed()
{
   if (asset() == nullptr)
   {
      key_.clear();

      for (const json::Object* one : asset_list::assets(manifest().data()))
      {
         if (screen_graphics::is_graphics(*one))
         {
            key_ = one->text_or("key", "");
            break;
         }
      }

      tile_form_.reset();
   }

   keep(palette_, screen_graphics::kPalette);
   keep(tiles_, screen_graphics::kTiles);
   const json::Object* shown = asset();
   report_ = shown != nullptr ? asset_checks::compile(manifest(), *shown, session().rules()) : AssetReport{};
}

// -- the list ---------------------------------------------------------------------------------------------------------

Node ScreenGraphicsPanel::view()
{
   return nodes::split(true, {asset_list_view().with({.width = kListWidth}), form().with({.width = kFormWidth}),
                              preview().with({.fills = true})}).with({.fills = true});
}

Node ScreenGraphicsPanel::asset_list_view()
{
   std::vector<ListEntry> entries;

   for (const json::Object* one : asset_list::assets(manifest().data()))
   {
      if (screen_graphics::is_graphics(*one))
      {
         entries.push_back(entry_of(one->text_or("key", "")));
      }
   }

   bool has_asset = asset() != nullptr;

   return nodes::column({
      nodes::label("Tiles, tilemaps and palettes"),
      nodes::list(std::move(entries), key_, [this](const std::string& key) { show_asset(key); })
         .with({.key = kAssets, .fills = true}),
      nodes::row({
         nodes::button("New tiles...", [this] { ask_new(screen_graphics::kTiles); })
            .with({.tip = "An empty canvas of index 0 to draw shapes on"}),
         nodes::button("New tilemap...", [this] { ask_new(screen_graphics::kTilemap); })
            .with({.tip = "32 x 32 cells of tile 0"}),
      }),
      nodes::row({
         nodes::button("New palette...", [this] { ask_new(screen_graphics::kPalette); })
            .with({.tip = "A bank of gray ramp colors"}),
         nodes::button("Import PNG...", [this] { ask_import(); })
            .with({.tip = "An indexed PNG becomes tiles (a file beside the manifest), a tilemap and a palette"}),
      }),
      nodes::row({
         nodes::button("Rename...", [this] { ask_rename(); }).with({.enabled = has_asset}),
         nodes::button("Delete", [this]
         {
            edit("Delete asset", [this] { asset_list::remove(manifest(), key_); });
         }).with({.enabled = has_asset}),
      }),
   });
}

void ScreenGraphicsPanel::ask_new(const std::string& kind)
{
   ask_name(message("New ", kind), "Name", kNewName, [this, kind](const std::string& name)
   {
      std::string added;

      if (edit(message("New ", kind),
               [&] { added = ScreenGraphics(manifest(), session().rules()).create(kind, name); }))
      {
         show_asset(added);
      }
   });
}

void ScreenGraphicsPanel::ask_import()
{
   open_file({kImport, {"png"}}, [this](const std::filesystem::path& path)
   {
      struct Chosen
      {
         int way = 0;
         std::string name;
      };

      auto chosen = std::make_shared<Chosen>(Chosen{0, capitals(path.stem().string())});
      auto form = std::make_shared<FormPanel>([chosen](const FormPanel& panel)
      {
         return nodes::column({
            nodes::choice_at("Import as", kImportWays, chosen->way, [chosen, &panel](int way)
            {
               chosen->way = way;
               panel.refresh();
            }),
            nodes::text("Name", chosen->name, [chosen](const std::string& name) { chosen->name = trimmed(name); }),
         });
      });
      show_form(kImport, form, "Import", [this, chosen, path]
      {
         std::vector<std::string> added;
         bool is_done = edit("Import screen graphics", [&]
         {
            added = screen_images::import(manifest(), session().rules(), chosen->name, path, chosen->way == 0);
         });

         if (is_done)
         {
            show_asset(added.front());
            say(message("Imported ", join(added, ", ")));
         }
      });
   });
}

void ScreenGraphicsPanel::ask_export()
{
   FileQuestion question = {.title = "Export tiles", .extensions = {"png"}, .folder = session().folder(),
                            .name = lowered(screen_graphics::stem(key_)) + ".png"};
   save_file(question, [this, key = key_](const std::filesystem::path& path)
   {
      attempt("Export tiles", [&]
      {
         screen_images::export_tiles(manifest(), session().rules(), key, path, palette_.key, bank_);
         say(message("Wrote ", path.string()));
      });
   });
}

void ScreenGraphicsPanel::ask_rename()
{
   ask_name("Rename", "Key", key_, [this, old = key_](const std::string& key)
   {
      edit("Rename asset", [&]
      {
         asset_list::rename(manifest(), old, key);
         key_ = key;
      });
   });
}

// -- the form ---------------------------------------------------------------------------------------------------------

Node ScreenGraphicsPanel::form()
{
   const json::Object* shown = asset();

   if (shown == nullptr)
   {
      return nodes::label("No screen graphics yet: make or import some.");
   }

   auto first = [](const auto& compiled) { return compiled.empty() ? nullptr : &compiled.front(); };
   const CompiledAssets* compiled = report_.compiled.get();
   std::string kind = shown->text_or("kind", "");
   std::optional<Node> fields;

   if (kind == screen_graphics::kTiles)
   {
      fields = nodes::column({tile_form_.view(*shown),
                              nodes::button("Export PNG...", [this] { ask_export(); })
                                 .with({.tip = "The sheet as an indexed PNG in the preview's palette (import it back "
                                               "after painting)"})});
   }
   else if (kind == screen_graphics::kTilemap)
   {
      fields = map_form_.view(*shown, compiled != nullptr ? first(compiled->tilemaps) : nullptr);
   }
   else
   {
      fields = palette_form_.view(compiled != nullptr ? first(compiled->palettes) : nullptr);
   }

   return nodes::column({
      nodes::scroll(fields->with({.key = message("form ", key_)})).with({.fills = true}),
      nodes::label(report_.error.value_or(""), TextStyle::Error).with({.key = kProblem}),
   });
}

// -- the preview ------------------------------------------------------------------------------------------------------

Node ScreenGraphicsPanel::preview()
{
   auto number = [this](const std::string& label, int& held, int least, int most)
   {
      return nodes::number(label, held, least, most, [this, &held](int64_t chosen)
      {
         held = static_cast<int>(chosen);
         refresh();
      });
   };
   bool is_map = kind() == screen_graphics::kTilemap;

   return nodes::column({
      nodes::row({
         companion("Palette", screen_graphics::kPalette, kGray, palette_).with({.fills = true}),
         number("Bank", bank_, 0, MapEntry::kMaxBank).with({.enabled = kind() == screen_graphics::kTiles}),
         number("Zoom", zoom_, 1, kMaxZoom),
      }),
      nodes::row({
         companion("Tiles", screen_graphics::kTiles, kNoTiles, tiles_).with({.fills = true}),
         number("First tile", first_tile_, 0, MapEntry::kMaxTile)
            .with({.tip = "The tile number the tiles' first tile has (where a layer loads them)"}),
      }).with({.enabled = is_map}),
      picture().with({.fills = true}),
      is_map ? tile_strip() : std::nullopt,
   });
}

Node ScreenGraphicsPanel::companion(const std::string& label, const std::string& kind, const std::string& none,
                                    Companion& held)
{
   std::vector<std::string> options = {none};
   std::ranges::copy(keys_of(kind), std::back_inserter(options));
   int chosen = held.key.empty() ? 0 : index_of(options, held.key);

   return nodes::choice_at(label, options, chosen, [this, options, &held](int place)
   {
      held = {place == 0 ? "" : options.at(static_cast<size_t>(place)), true};
      refresh();
   });
}

Node ScreenGraphicsPanel::picture()
{
   if (asset() == nullptr)
   {
      return nodes::label("");
   }

   try
   {
      screen_pictures::Look look = {palette_.key, bank_, tiles_.key, first_tile_};
      PixelImage image = screen_pictures::preview(manifest(), key_, session().rules(), look);
      PictureNode shown = {.image = std::make_shared<const PixelImage>(std::move(image)), .zoom = zoom_};
      shown.on_event = [this](const PictureEvent& event)
      {
         if (event.kind == PictureEvent::Kind::Press && !event.is_secondary)
         {
            clicked(event.x, event.y);
         }
      };

      if (kind() == screen_graphics::kPalette)
      {
         int place = palette_form_.chosen();
         shown.frames = {{place % screen_colors::kBankSize * screen_pictures::kSwatch,
                          place / screen_colors::kBankSize * screen_pictures::kSwatch, screen_pictures::kSwatch,
                          screen_pictures::kSwatch}};
      }

      return nodes::scroll(Node{std::move(shown)}.with({.key = kPicture}));
   }
   catch (const StudioError& e)
   {
      return nodes::label(e.what(), TextStyle::Error).with({.key = "no picture"});
   }
}

std::optional<Node> ScreenGraphicsPanel::tile_strip()
{
   const json::Object* source = tiles_.key.empty() ? nullptr : asset_list::find(manifest().data(), tiles_.key);

   if (source == nullptr)
   {
      return {};
   }

   AssetReport report = asset_checks::compile(manifest(), *source, session().rules());

   if (report.compiled == nullptr || report.compiled->tiles.empty())
   {
      return {};
   }

   const CompiledTiles& tiles = report.compiled->tiles.front();
   PaletteWords colors = screen_colors::of(manifest(), palette_.key, session().rules());
   PixelImage strip = screen_pictures::sheet(screen_tiles::decode(tiles), colors, map_form_.bank(), tiles.bpp);
   PictureNode shown = {.image = std::make_shared<const PixelImage>(std::move(strip)), .zoom = kPickerZoom};
   shown.on_event = [this](const PictureEvent& event)
   {
      if (event.kind == PictureEvent::Kind::Press && !event.is_secondary)
      {
         map_form_.pick(first_tile_ + event.y / Tile::kSize * screen_pictures::kSheetColumns +
                        event.x / Tile::kSize);
      }
   };

   return nodes::scroll(Node{std::move(shown)}.with({.key = kTiles, .tip = "Click a tile to paint with it"}))
      .with({.height = kStripHeight});
}

void ScreenGraphicsPanel::clicked(int x, int y)
{
   const json::Object* shown = asset();

   if (shown == nullptr)
   {
      return;
   }

   if (kind() == screen_graphics::kPalette)
   {
      palette_form_.choose(y / screen_pictures::kSwatch * screen_colors::kBankSize + x / screen_pictures::kSwatch);
   }
   else if (kind() == screen_graphics::kTilemap && !shown->contains("cells"))
   {
      say("This tilemap reads a data file: Turn into cells first to paint it");
   }
   else if (kind() == screen_graphics::kTilemap)
   {
      map_form_.paint(*shown, x / Tile::kSize, y / Tile::kSize);
   }
}

} // namespace jasper
