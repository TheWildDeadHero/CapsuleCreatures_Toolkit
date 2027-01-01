/// @file
/// Changes of tilesets, for compare_tilesets.py.
#include "calls.h"
#include "compilers/tileset_compiler.h"
#include "errors.h"
#include "json/json_text.h"
#include "tilesets/fixed_tileset_edits.h"
#include "tilesets/tile_animation_edits.h"
#include "tilesets/tileset_edits.h"
#include "worlds/map_format.h"

namespace jasper::probe
{

namespace
{

/// Runs a change of an animation.
/// @return whether the call was one
bool change_animation(json::Object& data, const std::string& call, const json::Object& request, int index)
{
   if (call == "set animation")
   {
      tile_animations::Fields fields(request.child("fields")->begin(), request.child("fields")->end());
      tile_animations::set(data, index, fields);
   }
   else if (call == "remove animation")
   {
      tile_animations::remove(data, index);
   }
   else if (call == "targets")
   {
      std::vector<json::Object> targets;

      for (const json::Object* target : request.array("targets")->objects())
      {
         targets.push_back(*target);
      }

      tile_animations::set_targets(data, index, targets);
   }
   else if (call == "drop targets")
   {
      tile_animations::drop_targets(data, index);
   }
   else if (call == "use targets")
   {
      tile_animations::use_targets(data, index);
   }
   else if (call == "remove target")
   {
      tile_animations::remove_target(data, index, static_cast<int>(request.integer("slot", 0)));
   }
   else
   {
      return false;
   }

   return true;
}

/// Runs a change of a fixed tileset.
/// @return whether the call was one
bool change_fixed(json::Object& data, const std::string& call, const json::Object& request, int index)
{
   int slot = static_cast<int>(request.integer("slot", 0));

   if (call == "set place")
   {
      fixed_tileset::set_place(data, {request.child("fields")->begin(), request.child("fields")->end()});
   }
   else if (call == "bank color")
   {
      fixed_tileset::set_color(data, index, slot, request.text_or("color", ""));
   }
   else if (call == "remove bank")
   {
      fixed_tileset::remove_last_bank(data);
   }
   else if (call == "add fixed")
   {
      fixed_tileset::add_metatile(data, request.text_or("name", ""));
   }
   else if (call == "set entry")
   {
      fixed_tileset::set_entry(data, request.text_or("name", ""), slot, fixed_tileset::Entry::from(index));
   }
   else
   {
      return false;
   }

   return true;
}

void change(const Document& document, json::Object& data, const json::Object& request)
{
   std::string call = request.text_or("do", "");
   std::string name = request.text_or("name", "");
   int index = static_cast<int>(request.integer("index", 0));
   int slot = static_cast<int>(request.integer("slot", 0));
   int flips = static_cast<int>(request.integer("flips", 0));

   if (change_animation(data, call, request, index) || change_fixed(data, call, request, index))
   {
      return;
   }

   if (call == "transparent")
   {
      const std::string* color = request.text("color");
      tileset_edits::set_transparent(data, name, color != nullptr ? std::optional(*color) : std::nullopt);
   }
   else if (call == "place")
   {
      SheetPick picked = {name, index, static_cast<int>(request.integer("w", 1)),
                          static_cast<int>(request.integer("h", 1))};
      int columns = static_cast<int>(request.integer("columns", 1));
      tileset_edits::place(data, request.text_or("metatile", ""), slot, tileset_edits::block(picked, columns, flips));
   }
   else if (call == "flip")
   {
      tileset_edits::toggle_flip(data, name, slot, flips);
   }
   else if (call == "add")
   {
      tileset_edits::add_metatile(data, name);
   }
   else if (call == "rename")
   {
      tileset_edits::rename_metatile(data, name, request.text_or("new", ""));
   }
   else if (call == "remove")
   {
      tileset_edits::remove_metatile(data, name);
   }
   else if (call == "blocks")
   {
      Tileset compiled = tileset_compiler::compile("t", document.path(), data);
      const Sheet* sheet = compiled.sheets.find(name);

      if (sheet == nullptr)
      {
         throw DocumentError("no sheet");
      }

      tileset_edits::add_metatiles(data, *sheet);
   }
   else
   {
      throw DocumentError("unknown change");
   }
}

} // namespace

json::Value edit_tileset(const json::Object& request)
{
   std::unique_ptr<Document> document = Document::open(request.text_or("path", ""), kTilesetSchema);
   document->edit("change", [&] { change(*document, document->edit_data(), request); });
   return document->data();
}

} // namespace jasper::probe
