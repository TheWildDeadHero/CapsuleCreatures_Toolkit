/// @file
/// Where a fixed tileset loads, its palette banks, and the raw entries of the chosen metatile.
#pragma once

#include <functional>
#include <string>
#include <vector>

#include "json/value.h"
#include "panels/panel.h"
#include "tilesets/fixed_tileset_edits.h"

namespace jasper
{

class TilesetPanel;

class FixedPlacePanel : public Panel
{
public:
   /// The key of the palette banks' picture.
   static constexpr const char* kBanks = "banks";

   /// @param owner  the tileset editor it is part of
   explicit FixedPlacePanel(TilesetPanel& owner);

   Node view() override;

   /// The key of a control of a raw entry.
   /// @param part  the control's label
   static std::string key(int slot, const std::string& part);

private:
   Node import_button();
   Node place_form(const json::Object& place);
   Node banks_view(const json::Object& place);
   Node entries_view();
   Node entry_row(const std::string& name, int slot, const std::string& label, const fixed_tileset::Entry& entry);

   void set(const std::string& key, const json::Value& value);
   void change_color(int bank, int entry);

   TilesetPanel& owner_;
};

} // namespace jasper
