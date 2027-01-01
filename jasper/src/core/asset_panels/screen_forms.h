/// @file
/// The fields of the graphics a full screen loads: one form for tiles, one for maps and one for palettes.
#pragma once

#include <functional>
#include <optional>
#include <string>

#include "assets/screens/map_entry.h"
#include "assets/screens/screen_graphics.h"
#include "compilers/assets/asset_records.h"
#include "panels/node.h"

namespace jasper
{

/// What a form asks of its panel.
struct ScreenFormHost
{
   /// The edits of an asset.
   using Edits = std::function<void(ScreenGraphics& graphics, const std::string& key)>;

   /// Changes the asset shown, as one undo step.
   /// @return whether it went through
   std::function<bool(const std::string& label, const Edits& edits)> edit;
   std::function<void()> refresh;
   std::function<void(const std::string& line)> say;

   /// Sets a field of the asset; null takes it out.
   void set(const std::string& name, const json::Value& value) const;
};

class TileForm
{
public:
   /// The key of the shapes' text; the asset's key follows.
   static constexpr const char* kShapes = "shapes:";

   explicit TileForm(ScreenFormHost host);

   /// Forgets a text that was not applied: another asset is shown.
   void reset();

   Node view(const json::Object& asset);

private:
   Node size(const json::Object& asset, const std::string& label, const std::string& name) const;
   Node blocks(const json::Object& asset) const;
   Node shapes(const json::Object& asset, bool is_file);
   void apply();

   ScreenFormHost host_;
   std::optional<std::string> typed_;   ///< The shapes as typed, while they are not applied.
   std::string problem_;                ///< Why they are no JSON.
};

/// The fields of a map and the brush it is painted with.
class MapForm
{
public:
   explicit MapForm(ScreenFormHost host);

   /// The palette bank painted with.
   int bank() const;

   /// @param compiled  what the map compiled to, or null
   Node view(const json::Object& asset, const CompiledTilemap* compiled);

   /// Takes a tile to paint with.
   void pick(int tile);

   /// Paints the brush's rectangle from a cell on, as far as the map goes.
   void paint(const json::Object& asset, int x, int y);

private:
   int entry_of(const json::Object& asset) const;

   /// A number that changes the brush.
   Node part(const std::string& label, int& held, int least, int most);

   ScreenFormHost host_;
   MapEntry brush_;
   int across_ = 1;
   int down_ = 1;
   int step_ = 0;
};

class PaletteForm
{
public:
   static constexpr const char* kColor = "color";

   explicit PaletteForm(ScreenFormHost host);

   /// Opens a color dialog.
   std::function<void(Rgb start, std::function<void(Rgb)> then)> ask_color;

   /// The chosen color's place.
   int chosen() const;
   void choose(int color);

   Node view(const CompiledPalette* palette);

private:
   void set(const json::Value& color) const;

   ScreenFormHost host_;
   int chosen_ = 0;
};

} // namespace jasper
