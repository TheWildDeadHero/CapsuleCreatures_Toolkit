/// @file
/// See map_session.h.
#include "editing/map_session.h"

#include <algorithm>
#include <map>
#include <unordered_set>

#include "errors.h"
#include "text.h"
#include "worlds/map_border.h"
#include "worlds/map_cells.h"
#include "worlds/map_dictionary.h"
#include "worlds/map_layers.h"

namespace jasper
{

namespace
{

/// Letters of a behavior shown on a cell.
constexpr size_t kShortNameLength = 4;

void erase_cells(json::Object& data, const std::vector<Cell>& cells)
{
   for (Cell cell : cells)
   {
      map_cells::erase(data, cell);
   }

   map_cells::trim(data);
   map_dictionary::compact(data);
   map_dictionary::compact_behaviors(data);
}

void clear_cells(json::Object& data, int layer, const std::vector<Cell>& cells)
{
   for (Cell cell : cells)
   {
      map_cells::paint(data, layer, cell, std::nullopt);
   }

   map_dictionary::compact(data);
}

} // namespace

std::string_view name_of(MapTool tool)
{
   constexpr std::array<std::string_view, kMapTools.size()> kNames = {
      "Paint", "Rectangle", "Fill", "Clear", "Erase", "Pick",
   };
   return kNames[static_cast<size_t>(tool)];
}

MapSession::MapSession(World& world) : world_(world)
{
   select_map(first_map());
}

// -- state ------------------------------------------------------------------------------------------------------------

World& MapSession::world() const
{
   return world_;
}

const std::optional<std::string>& MapSession::map_name() const
{
   return map_name_;
}

MapTool MapSession::tool() const
{
   return tool_;
}

const std::optional<Stamp>& MapSession::stamp() const
{
   return stamp_;
}

AttributeField MapSession::field() const
{
   return field_;
}

int64_t MapSession::field_value() const
{
   return field_value_;
}

const std::optional<std::string>& MapSession::field_behavior() const
{
   return field_behavior_;
}

bool MapSession::attributes_shown() const
{
   return attributes_shown_;
}

bool MapSession::front_faded() const
{
   return front_faded_;
}

const std::vector<std::string>& MapSession::names() const
{
   return names_;
}

const std::vector<PaletteSection>& MapSession::palette() const
{
   return palette_;
}

const MetatileAtlas& MapSession::atlas() const
{
   return atlas_;
}

int MapSession::atlas_version() const
{
   return atlas_version_;
}

const std::optional<std::string>& MapSession::error() const
{
   return result_.error;
}

std::vector<std::string> MapSession::problems() const
{
   return find_problems && map_name_ ? find_problems(*map_name_) : std::vector<std::string>();
}

const CompiledMap* MapSession::compiled() const
{
   return result_.value.get();
}

Document* MapSession::document() const
{
   return map_name_ ? &world_.map(*map_name_) : nullptr;
}

const json::Object* MapSession::map() const
{
   Document* shown = document();
   return shown != nullptr ? &shown->data() : nullptr;
}

std::vector<const json::Object*> MapSession::layers() const
{
   const json::Object* data = map();
   return data != nullptr ? map_layers::of(*data) : std::vector<const json::Object*>();
}

std::optional<int> MapSession::layer() const
{
   if (current_bg_)
   {
      std::vector<const json::Object*> listed = layers();

      for (size_t i = 0; i < listed.size(); i++)
      {
         if (map_layers::bg(*listed[i]) == *current_bg_)
         {
            return static_cast<int>(i);
         }
      }
   }

   return std::nullopt;
}

// -- choosing ---------------------------------------------------------------------------------------------------------

void MapSession::select_map(const std::optional<std::string>& name)
{
   if (name)
   {
      if (std::optional<std::string> problem = world_.map_problem(*name))
      {
         say(message(*name, ": ", *problem));
         return;
      }
   }

   map_name_ = name;
   world_edited_last_ = false;
   refresh();
}

void MapSession::select_tool(MapTool chosen)
{
   tool_ = chosen;
   extra_ = nullptr;
   notify(listeners.pick_changed);
}

const MapSession::Extras& MapSession::extras() const
{
   return extras_;
}

void MapSession::set_extras(Extras extras)
{
   extra_ = nullptr;
   marked_ = nullptr;
   extras_ = std::move(extras);
}

MapExtra* MapSession::extra() const
{
   return extra_;
}

MapExtra* MapSession::marked() const
{
   return marked_;
}

MapExtra* MapSession::find_extra(const std::string& id) const
{
   auto found = std::ranges::find_if(extras_, [&](const auto& one) { return one->id() == id; });
   return found != extras_.end() ? found->get() : nullptr;
}

void MapSession::select_extra(const std::string& id)
{
   extra_ = find_extra(id);
   marked_ = extra_ != nullptr ? extra_ : marked_;
   notify(listeners.changed);
}

void MapSession::show_marks(const std::string& id)
{
   marked_ = find_extra(id);
   notify(listeners.changed);
}

void MapSession::select_layer(std::optional<int> index)
{
   current_bg_ = index ? std::optional(map_layers::bg(*layers().at(static_cast<size_t>(*index)))) : std::nullopt;
   notify(listeners.changed);
}

void MapSession::select_stamp(std::optional<Stamp> chosen)
{
   stamp_ = std::move(chosen);
   notify(listeners.pick_changed);
}

void MapSession::select_field(AttributeField chosen)
{
   field_ = chosen;
   field_value_ = std::min(field_value_, attribute_cell::highest(chosen));
   notify(listeners.pick_changed);
}

void MapSession::select_value(int64_t value)
{
   field_value_ = std::clamp<int64_t>(value, 0, attribute_cell::highest(field_));
   notify(listeners.pick_changed);
}

void MapSession::select_behavior(const std::optional<std::string>& name)
{
   field_behavior_ = name;
   notify(listeners.pick_changed);
}

bool MapSession::is_shown(int index) const
{
   return !hidden_bgs_.contains(map_layers::bg(*layers().at(static_cast<size_t>(index))));
}

void MapSession::show_layer(int index, bool shown)
{
   int bg = map_layers::bg(*layers().at(static_cast<size_t>(index)));

   if (shown ? hidden_bgs_.erase(bg) > 0 : hidden_bgs_.insert(bg).second)
   {
      notify(listeners.changed);
   }
}

void MapSession::show_attributes(bool shown)
{
   attributes_shown_ = shown;
   notify(listeners.changed);
}

void MapSession::fade_front(bool faded)
{
   front_faded_ = faded;
   notify(listeners.changed);
}

bool MapSession::is_faded(int index) const
{
   const json::Object* data = map();
   std::optional<int> current = layer();

   if (!front_faded_ || data == nullptr || !current)
   {
      return false;
   }

   std::vector<int> order = map_layers::draw_order(*data);
   return std::find(order.begin(), order.end(), index) > std::find(order.begin(), order.end(), *current);
}

// -- undo and files ---------------------------------------------------------------------------------------------------

Document* MapSession::undo_target() const
{
   Document& file = world_.file();
   return world_edited_last_ && (file.undo_label() || file.redo_label()) ? &file : document();
}

void MapSession::undo()
{
   Document* target = undo_target();

   if (target != nullptr && target->undo())
   {
      refresh();
   }
}

void MapSession::redo()
{
   Document* target = undo_target();

   if (target != nullptr && target->redo())
   {
      refresh();
   }
}

void MapSession::refresh()
{
   if (!map_name_ || !contains(world_.map_names(), *map_name_))
   {
      map_name_ = first_map();
   }

   std::vector<std::string> behaviors = world_.behavior_names();

   if (!field_behavior_ || !contains(behaviors, *field_behavior_))
   {
      field_behavior_ = behaviors.empty() ? std::nullopt : std::optional(behaviors.front());
   }

   if (const json::Object* data = map())
   {
      names_ = map_dictionary::names(*data, [this](const std::string& name) { return metatiles_of(name); });
      read_palette(*data);
      result_ = world_.compiled_map(*map_name_);

      // A layer that is gone, or none chosen yet: the back tile layer.
      if (!layer() && (current_bg_ || !layer_chosen_))
      {
         std::vector<int> order = map_layers::draw_order(*data);
         layer_chosen_ = !order.empty();
         current_bg_ = layer_chosen_ ? std::optional(map_layers::bg(*layers()[static_cast<size_t>(order.front())]))
                                     : std::nullopt;
      }
   }
   else
   {
      names_.clear();
      palette_.clear();
      result_ = {};
   }

   notify(listeners.changed);
}

void MapSession::read_palette(const json::Object& data)
{
   std::vector<std::string> uses = world_.tilesets_of(data);
   palette_.clear();

   for (const std::string& tileset : uses)
   {
      PaletteSection& section = palette_.emplace_back(PaletteSection{tileset, {}});

      for (const std::string& metatile : metatiles_of(tileset))
      {
         section.names.push_back(message(tileset, "/", metatile));
      }
   }

   // Painted metatiles always draw, also from a tileset the map no longer lists.
   std::vector<std::string> known = world_.tileset_names();
   std::vector<std::string> drawn = uses;

   for (const std::string& name : names_)
   {
      std::string tileset = map_dictionary::tileset_of(name);

      if (!contains(drawn, tileset) && contains(known, tileset))
      {
         drawn.push_back(tileset);
      }
   }

   drawn = distinct(drawn);
   std::string key = to_text(world_.file().revision());

   for (const std::string& tileset : drawn)
   {
      key += "|" + world_.tileset_key(tileset);
   }

   if (atlas_key_ != key)
   {
      std::vector<std::shared_ptr<const CompiledMap>> sources;

      for (const std::string& tileset : drawn)
      {
         if (Compiled<CompiledMap> preview = world_.compiled_preview(tileset, uses); preview.value != nullptr)
         {
            sources.push_back(preview.value);
         }
      }

      // With a broken tileset among them the pictures are drawn again next time.
      atlas_key_ = sources.size() == drawn.size() ? std::optional(key) : std::nullopt;
      atlas_ = MetatileAtlas(sources);
      atlas_version_++;
   }

   // What was picked may be gone.
   std::unordered_set<std::string> offered;

   for (const PaletteSection& section : palette_)
   {
      offered.insert(section.names.begin(), section.names.end());
   }

   std::vector<std::string> picked = stamp_ ? stamp_->names() : std::vector<std::string>();

   if (!stamp_ || !std::all_of(picked.begin(), picked.end(), [&](const auto& name) { return offered.contains(name); }))
   {
      auto first = std::find_if(palette_.begin(), palette_.end(), [](const auto& s) { return !s.names.empty(); });
      stamp_ = first != palette_.end() ? std::optional<Stamp>(first->names.front()) : std::nullopt;
   }
}

// -- tools ------------------------------------------------------------------------------------------------------------

bool MapSession::takes_clicks() const
{
   return extra_ != nullptr ? !extra_->takes_drags() : tool_ == MapTool::Fill || tool_ == MapTool::Pick;
}

bool MapSession::covers_rectangle(bool is_shift_held) const
{
   return extra_ != nullptr ? extra_->takes_drags() && is_shift_held : tool_ == MapTool::Rectangle;
}

const Stamp* MapSession::active_stamp() const
{
   bool is_stamping = tool_ == MapTool::Paint || tool_ == MapTool::Rectangle || tool_ == MapTool::Fill;
   return extra_ == nullptr && is_stamping && stamp_ && layer() ? &*stamp_ : nullptr;
}

std::vector<Cell> MapSession::footprint(const std::vector<Cell>& stroke) const
{
   const Stamp* several = active_stamp();

   if (tool_ != MapTool::Paint || several == nullptr || several->is_single())
   {
      return stroke;
   }

   std::vector<Cell> covered;
   std::unordered_set<Cell, CellHash> seen;

   for (Cell corner : stroke)
   {
      for (Cell cell : several->cells_at(corner))
      {
         if (seen.insert(cell).second)
         {
            covered.push_back(cell);
         }
      }
   }

   return covered;
}

void MapSession::apply(const std::vector<Cell>& cells)
{
   Document* target = document();

   if (target == nullptr || cells.empty())
   {
      return;
   }

   if (extra_ != nullptr)
   {
      extra_->apply(cells, *this);
      notify(listeners.changed);
      return;
   }

   if (tool_ == MapTool::Pick)
   {
      pick(cells.front());
      return;
   }

   if (tool_ == MapTool::Erase)
   {
      run("Erase", *target, [&](json::Object& data) { erase_cells(data, cells); });
      return;
   }

   std::optional<int> on = layer();

   if (!on)
   {
      apply_attribute(*target, cells);
      return;
   }

   if (tool_ == MapTool::Clear)
   {
      run("Clear", *target, [&](json::Object& data) { clear_cells(data, *on, cells); });
      return;
   }

   if (!stamp_)
   {
      say("Pick a metatile in the palette first (Tilesets... chooses what it shows)");
      return;
   }

   std::string label = tool_ == MapTool::Rectangle ? "Paint rectangle" : std::string(jasper::name_of(tool_));
   run(label, *target, [&](json::Object& data) { paint(data, *on, cells, *stamp_); });
}

void MapSession::paint(json::Object& data, int on, const std::vector<Cell>& cells, const Stamp& painted) const
{
   auto metatiles = [this](const std::string& name) { return metatiles_of(name); };

   // Every metatile of the stamp joins the dictionary first; the ones not used leave it again below.
   std::map<std::string, int> index;

   for (const std::string& name : painted.names())
   {
      index[name] = map_dictionary::index_of(data, name, metatiles);
   }

   // The stamp repeats from the stroke's first cell (a rectangle's top-left).
   Cell anchor = cells.front();

   auto tile = [&](Cell cell) -> std::optional<int>
   {
      const Stamp::Entry& entry = painted.at(anchor, cell);
      return entry ? std::optional(index.at(*entry)) : std::nullopt;
   };

   if (tool_ == MapTool::Fill)
   {
      map_cells::fill(data, on, anchor, tile, painted.is_single());
   }
   else
   {
      map_cells::paint_all(data, on, footprint(cells), tile);
   }

   map_dictionary::compact(data);
}

void MapSession::apply_attribute(Document& target, const std::vector<Cell>& cells)
{
   if (tool_ == MapTool::Clear)
   {
      say("Clear removes metatiles; on the attribute layer, paint the value you want (Erase unpaints cells)");
      return;
   }

   if (field_ == AttributeField::Behavior && !field_behavior_)
   {
      say("The world has no behaviors");
      return;
   }

   if (std::none_of(cells.begin(), cells.end(), [&](Cell cell) { return map_cells::is_painted(target.data(), cell); }))
   {
      say("Attributes go on painted cells: paint a metatile there first (unpainted cells show the border and are "
          "always blocked)");
      return;
   }

   run(message("Set ", attribute_cell::name(field_)), target, [&](json::Object& data)
   {
      int64_t value = field_ == AttributeField::Behavior
                         ? map_dictionary::behavior_index(data, *field_behavior_, world_.behavior_names())
                         : field_value_;

      for (Cell cell : cells)
      {
         if (tool_ == MapTool::Fill)
         {
            map_cells::fill_attribute(data, cell, field_, value);
         }
         else
         {
            map_cells::set_attribute(data, cell, field_, value);
         }
      }

      map_dictionary::compact_behaviors(data);
   });
}

void MapSession::pick(Cell cell)
{
   const json::Object* data = map();
   std::optional<int64_t> found = data != nullptr ? map_cells::get_attribute(*data, cell) : std::nullopt;

   if (!found)
   {
      return;
   }

   if (std::optional<int> on = layer())
   {
      if (std::optional<std::string> name = name_of(map_cells::get_tile(*data, *on, cell)))
      {
         select_stamp(Stamp(*name));
      }
   }
   else if (field_ == AttributeField::Behavior)
   {
      select_behavior(map_dictionary::behavior_name(*data, *found, world_.behavior_names()));
   }
   else
   {
      select_value(attribute_cell::get(*found, field_));
   }
}

void MapSession::pick(const CellArea& area)
{
   const json::Object* data = map();
   std::optional<int> on = layer();

   if (data == nullptr || !on || (area.w == 1 && area.h == 1))
   {
      pick(Cell{area.x, area.y});
      return;
   }

   std::vector<std::vector<Stamp::Entry>> rows(static_cast<size_t>(area.h));
   bool is_empty = true;

   for (Cell cell : area.cells())
   {
      Stamp::Entry name = name_of(map_cells::get_tile(*data, *on, cell));
      is_empty = is_empty && !name;
      rows[static_cast<size_t>(cell.y - area.y)].push_back(std::move(name));
   }

   if (is_empty)
   {
      say("Nothing on this layer there to pick");
      return;
   }

   select_stamp(Stamp(std::move(rows)));
   say(message("Picked ", area.w, "x", area.h, " metatiles from the map: paint with them"));
}

std::optional<std::string> MapSession::name_of(std::optional<int> index) const
{
   bool is_known = index && *index >= 0 && *index < static_cast<int>(names_.size());
   return is_known ? std::optional(names_[static_cast<size_t>(*index)]) : std::nullopt;
}

// -- the map's settings -----------------------------------------------------------------------------------------------

void MapSession::add_layer(int bg)
{
   edit_map("Add layer", [&](json::Object& data)
   {
      map_layers::add(data, bg);
      current_bg_ = bg;
   });
}

void MapSession::remove_layer()
{
   if (std::optional<int> on = layer())
   {
      edit_map("Remove layer", [&](json::Object& data) { map_layers::remove(data, *on); });
   }
   else
   {
      say("Pick a tile layer (not Attributes) to remove");
   }
}

void MapSession::set_layer(int bg, int priority, const std::string& purpose)
{
   std::optional<int> on = layer();

   if (!on)
   {
      return;
   }

   int old_bg = *current_bg_;
   edit_map("Layer", [&](json::Object& data)
   {
      map_layers::set(data, *on, bg, priority, purpose);
      current_bg_ = bg;

      if (bg != old_bg && hidden_bgs_.erase(old_bg) > 0)
      {
         hidden_bgs_.insert(bg);
      }
   });
}

void MapSession::paint_border(const std::vector<Cell>& cells)
{
   std::optional<int> on = layer();

   if (!on)
   {
      say("The border has no attributes (it is always blocked): pick a tile layer to paint it");
   }
   else if (tool_ == MapTool::Clear || tool_ == MapTool::Erase)
   {
      edit_map("Clear border", [&](json::Object& data) { MapBorder::clear(data, *on, cells); });
   }
   else if (stamp_ && !cells.empty())
   {
      std::vector<Cell> covered = tool_ == MapTool::Paint ? footprint(cells) : cells;
      edit_map("Paint border", [&](json::Object& data)
      {
         MapBorder::paint(data, *on, covered, *stamp_, cells.front(),
                          [this](const std::string& name) { return metatiles_of(name); });
      });
   }
   else
   {
      say("Pick a metatile in the palette first");
   }
}

void MapSession::pick_border(Cell cell)
{
   const json::Object* data = map();
   std::optional<int> on = layer();

   if (data == nullptr || !on)
   {
      return;
   }

   MapBorder border = MapBorder::of(*data);

   if (!border.area().contains(cell))
   {
      return;
   }

   const MapBorder::LayerPattern& pattern = border.patterns[static_cast<size_t>(*on)];

   if (std::optional<std::string> name = name_of(pattern[static_cast<size_t>(cell.y * border.w + cell.x)]))
   {
      select_stamp(Stamp(*name));
   }
}

void MapSession::resize_border(int w, int h)
{
   edit_map("Border size", [&](json::Object& data) { MapBorder::resize(data, w, h); });
}

void MapSession::set_backdrop(const std::string& color)
{
   edit_map("Backdrop", [&](json::Object& data) { data.set("backdrop", color); });
}

void MapSession::trim()
{
   edit_map("Remove empty chunks", map_cells::trim);
}

void MapSession::set_tilesets(std::vector<std::string> tilesets)
{
   std::vector<std::string> order = world_.tileset_names();
   std::stable_sort(tilesets.begin(), tilesets.end(), [&](const std::string& a, const std::string& b)
   {
      return index_of(order, a) < index_of(order, b);
   });

   edit_map("Map tilesets", [&](json::Object& data)
   {
      map_dictionary::set_tilesets(data, tilesets, order,
                                   [this](const std::string& name) { return metatiles_of(name); });
   });
}

void MapSession::set_uses_all(bool all)
{
   edit_map("Dictionary", [&](json::Object& data)
   {
      map_dictionary::set_uses_all(data, all, [this](const std::string& name) { return metatiles_of(name); });
   });
}

// -- the world's maps -------------------------------------------------------------------------------------------------

void MapSession::add_map(const std::string& name, const std::vector<std::string>& tilesets, const GroupPath& group)
{
   try
   {
      world_.add_map(name, tilesets, group);
   }
   catch (const DocumentError& e)
   {
      say(e.what());
      return;
   }

   select_map(name);
   world_edited_last_ = true;
}

void MapSession::edit_groups(const std::string& label, const Change& change)
{
   run(label, world_.file(), change);
}

// -- text -------------------------------------------------------------------------------------------------------------

std::string MapSession::describe(Cell cell) const
{
   const json::Object* data = map();

   if (data == nullptr)
   {
      return "";
   }

   std::string at = message(cell.x, ", ", cell.y, ": ");
   std::string remarks;

   for (const auto& one : extras_)
   {
      std::optional<std::string> remark = one->describe(cell, *this);
      remarks += remark ? "  |  " + *remark : "";
   }

   std::optional<int64_t> found = map_cells::get_attribute(*data, cell);

   if (!found)
   {
      return at + "unpainted (border, blocked)" + remarks;
   }

   std::vector<const json::Object*> listed = layers();
   std::vector<int> order = map_layers::draw_order(*data);
   std::vector<std::string> shown;

   // The front layer comes first, as in the layer list.
   for (auto on = order.rbegin(); on != order.rend(); ++on)
   {
      if (std::optional<int> tile = map_cells::get_tile(*data, *on, cell))
      {
         shown.push_back(message("BG", map_layers::bg(*listed[static_cast<size_t>(*on)]), " ",
                                 name_of(tile).value_or("?")));
      }
   }

   auto value = [&](AttributeField wanted) { return attribute_cell::get(*found, wanted); };
   std::string text = message(at, shown.empty() ? "no metatiles" : join(shown, ", "), "  |  ",
                              map_dictionary::behavior_name(*data, *found, world_.behavior_names()), ", collision ",
                              value(AttributeField::Collision), ", elevation ", value(AttributeField::Elevation));

   if (value(AttributeField::Encounter) != 0)
   {
      text += message(", encounters (slot ", value(AttributeField::Slot), ")");
   }

   if (value(AttributeField::Env) != 0)
   {
      text += message(", env ", value(AttributeField::Env));
   }

   return text + remarks;
}

std::string MapSession::summary() const
{
   const json::Object* data = map();

   if (data == nullptr)
   {
      return "No map. Use New map...";
   }

   std::string text = message(*map_name_, ": ", map_cells::chunks(*data).size(), " chunks, ", layers().size(),
                              " tile layers, ", names_.size(), " ",
                              map_dictionary::uses_all(*data) ? "every metatile of its tilesets" : "metatiles used",
                              " (of ", kMaxMetatiles, ")");

   if (const CompiledMap* made = compiled())
   {
      text += message(", ", made->tiles.size(), "/", kMaxTiles, " tiles, ", made->palettes.size(), "/", kMaxPalettes,
                      " palettes, ", made->animations.size(), "/", kMaxAnimations, " animations");
   }

   return text;
}

std::string MapSession::attribute_text(int64_t cell) const
{
   constexpr std::string_view kHexDigits = "0123456789ABCDEF";
   int64_t value = attribute_cell::get(cell, field_);

   switch (field_)
   {
   case AttributeField::Elevation:
      return std::string(1, kHexDigits[static_cast<size_t>(value)]);

   case AttributeField::Slot:
      return attribute_cell::get(cell, AttributeField::Encounter) != 0 ? to_text(value) : "";

   case AttributeField::Env:
      return value != 0 ? to_text(value) : "";

   case AttributeField::Behavior:
      return value != 0 ? first_characters(map_dictionary::behavior_name(*map(), cell, world_.behavior_names()),
                                           kShortNameLength)
                        : "";

   default:
      return "";
   }
}

// -- helpers ----------------------------------------------------------------------------------------------------------

void MapSession::notify(const std::function<void()>& listener) const
{
   if (listener)
   {
      listener();
   }
}

void MapSession::say(const std::string& line) const
{
   if (listeners.status)
   {
      listeners.status(line);
   }
}

std::vector<std::string> MapSession::metatiles_of(const std::string& tileset) const
{
   return world_.metatile_names(tileset);
}

std::optional<std::string> MapSession::first_map() const
{
   for (const std::string& name : world_.map_names())
   {
      if (!world_.map_problem(name))
      {
         return name;
      }
   }

   return std::nullopt;
}

bool MapSession::edit_map(const std::string& label, const Change& change)
{
   if (Document* target = document())
   {
      return run(label, *target, change);
   }

   say("There is no map yet: use New map...");
   return false;
}

bool MapSession::run(const std::string& label, Document& target, const Change& change)
{
   std::optional<int> bg_before = current_bg_;
   bool is_done = false;

   try
   {
      target.edit(label, [&] { change(target.edit_data()); });
      world_edited_last_ = &target == &world_.file();
      is_done = true;
   }
   catch (const StudioError& e)
   {
      current_bg_ = bg_before;
      say(e.what());
   }

   refresh();
   return is_done;
}

} // namespace jasper
