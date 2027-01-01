/// @file
/// The state and actions of the map editor without a window: the map and layer being edited, what is painted, and every
/// tool. The window shows it and passes input on; the command line and the tests drive the same code.
#pragma once

#include <array>
#include <functional>
#include <memory>
#include <optional>
#include <set>
#include <string>
#include <vector>

#include "compilers/compiled_map.h"
#include "documents/document.h"
#include "drawing/metatile_atlas.h"
#include "editing/map_extra.h"
#include "editing/palette.h"
#include "json/value.h"
#include "worlds/map_format.h"
#include "worlds/stamp.h"
#include "worlds/world.h"

namespace jasper
{

/// The map tools.
enum class MapTool
{
   Paint,       ///< Paints cells along a drag.
   Rectangle,   ///< Paints a rectangle.
   Fill,        ///< Fills the area that shows the same thing.
   Clear,       ///< Clears the current layer; the cells stay painted.
   Erase,       ///< Unpaints cells on every layer.
   Pick,        ///< Takes what a cell shows.
};

/// Every tool, in toolbar order.
inline constexpr std::array<MapTool, 6> kMapTools = {
   MapTool::Paint, MapTool::Rectangle, MapTool::Fill, MapTool::Clear, MapTool::Erase, MapTool::Pick,
};

/// A tool's name.
std::string_view name_of(MapTool tool);

/// The map editor's state.
class MapSession
{
public:
   /// Who is told about changes. Each may be empty.
   struct Listeners
   {
      std::function<void()> changed;                     ///< The map, the layers or anything shown changed.
      std::function<void()> pick_changed;                ///< Only what is painted next changed.
      std::function<void(const std::string&)> status;    ///< A line for the status bar.
   };

   /// Starts editing a world, on its first map. The world must outlive the session.
   explicit MapSession(World& world);

   Listeners listeners;

   /// Gives what is worth telling about the map shown, each line starting with how bad it is; may be empty.
   std::function<std::vector<std::string>(const std::string& map)> find_problems;

   /// @name State
   ///@{
   World& world() const;
   const std::optional<std::string>& map_name() const;     ///< The map being edited, or nothing.
   MapTool tool() const;
   const std::optional<Stamp>& stamp() const;              ///< What Paint puts down, or nothing.
   AttributeField field() const;                           ///< The attribute painted and shown.
   int64_t field_value() const;                            ///< The value painted for a numeric attribute.
   const std::optional<std::string>& field_behavior() const;   ///< The behavior painted, or nothing.
   bool attributes_shown() const;                          ///< Whether the attribute is drawn over the cells.
   bool front_faded() const;                               ///< Whether layers in front are drawn see-through.
   const std::vector<std::string>& names() const;          ///< The map's resolved metatile dictionary.
   const std::vector<PaletteSection>& palette() const;     ///< The tilesets the palette shows.
   const MetatileAtlas& atlas() const;                     ///< The metatiles' pictures.
   int atlas_version() const;                              ///< Grows when the pictures are drawn again.
   const std::optional<std::string>& error() const;        ///< Why the map does not compile, or nothing.
   std::vector<std::string> problems() const;              ///< What find_problems() gives for the map.
   const CompiledMap* compiled() const;                    ///< The map compiled, or null.
   Document* document() const;                             ///< The map's document, or null without a map.
   const json::Object* map() const;                        ///< The map's manifest, or null without a map.
   std::vector<const json::Object*> layers() const;        ///< The map's tile layers.
   std::optional<int> layer() const;                       ///< The tile layer's index; nothing on the attributes.
   ///@}

   /// @name Tools and marks for what lies on the map besides its tiles
   ///@{
   using Extras = std::vector<std::unique_ptr<MapExtra>>;

   const Extras& extras() const;
   void set_extras(Extras extras);

   /// The one in use instead of tool(), or null.
   MapExtra* extra() const;

   /// The one whose marks are drawn over the cells instead of the attribute, or null.
   MapExtra* marked() const;

   /// Chooses one by its id; its marks are shown too.
   void select_extra(const std::string& id);

   /// Chooses whose marks are drawn, by the id (empty: the attribute).
   void show_marks(const std::string& id);
   ///@}

   /// @name Choosing
   ///@{

   /// Shows another map. One whose file cannot be read is not shown; the status line says why.
   void select_map(const std::optional<std::string>& name);

   void select_tool(MapTool chosen);

   /// Chooses the layer painted on: a tile layer's index, or nothing for the attribute layer.
   void select_layer(std::optional<int> index);

   void select_stamp(std::optional<Stamp> chosen);
   void select_field(AttributeField chosen);
   void select_value(int64_t value);
   void select_behavior(const std::optional<std::string>& name);

   bool is_shown(int index) const;
   void show_layer(int index, bool shown);
   void show_attributes(bool shown);
   void fade_front(bool faded);

   /// Whether a tile layer is drawn see-through: it lies in front of the current one.
   bool is_faded(int index) const;
   ///@}

   /// @name Undo and files
   ///@{

   /// The document Undo and Redo act on: the map, or the world right after a change to it.
   Document* undo_target() const;
   void undo();
   void redo();

   /// Reads the world again after a change: palette, pictures and compile result.
   void refresh();
   ///@}

   /// @name Tools
   ///@{

   /// Whether the tool in use works on the cell clicked rather than along a drag.
   bool takes_clicks() const;

   /// Whether the tool in use covers the rectangle of a drag; with Shift held, extras that take drags do.
   bool covers_rectangle(bool is_shift_held) const;

   /// The stamp the current tool puts down on the current layer, or null.
   const Stamp* active_stamp() const;

   /// The cells a stroke covers: with Paint, each cell gets the whole stamp.
   std::vector<Cell> footprint(const std::vector<Cell>& stroke) const;

   /// Applies the current tool to cells, as one undo step.
   void apply(const std::vector<Cell>& cells);

   /// Takes a cell's metatile on the current layer, or its attribute, as what is painted next.
   void pick(Cell cell);

   /// Takes a rectangle of the current layer as a stamp; its empty cells paint nothing.
   void pick(const CellArea& area);

   /// A dictionary entry's name, or nothing.
   std::optional<std::string> name_of(std::optional<int> index) const;
   ///@}

   /// @name The map's settings
   ///@{

   /// Adds a tile layer on a free background and chooses it.
   void add_layer(int bg);

   /// Removes the current tile layer with everything painted on it.
   void remove_layer();

   /// Changes the current tile layer; a hidden layer stays hidden on its new background.
   void set_layer(int bg, int priority, const std::string& purpose);

   /// Paints border cells of the current tile layer, or clears them.
   void paint_border(const std::vector<Cell>& cells);

   /// Takes a border cell's metatile on the current layer as what is painted next.
   void pick_border(Cell cell);

   void resize_border(int w, int h);

   /// Changes the color behind every layer ("#rrggbb").
   void set_backdrop(const std::string& color);

   /// Removes the chunks without a painted cell.
   void trim();

   /// Sets the tilesets the map draws from.
   void set_tilesets(std::vector<std::string> tilesets);

   /// Makes the map's dictionary every metatile of its tilesets, or the metatiles painted.
   void set_uses_all(bool all);
   ///@}

   /// @name The world's maps
   ///@{

   /// Adds a blank map and shows it.
   void add_map(const std::string& name, const std::vector<std::string>& tilesets, const GroupPath& group);

   /// Changes the world's map groups, as one undo step.
   void edit_groups(const std::string& label, const std::function<void(json::Object& world)>& change);
   ///@}

   /// Shows a line in the status bar.
   void say(const std::string& line) const;

   /// Changes the map, as one undo step.
   /// @return whether it went through; the status line says why not
   bool edit_map(const std::string& label, const std::function<void(json::Object& map)>& change);

   /// @name Text
   ///@{

   /// What a cell holds, for the line under the map.
   std::string describe(Cell cell) const;

   /// The map's size and what it uses of the GBA's limits.
   std::string summary() const;

   /// The text drawn on a painted cell for the attribute shown (empty: none).
   std::string attribute_text(int64_t cell) const;
   ///@}

private:
   using Change = std::function<void(json::Object&)>;

   void notify(const std::function<void()>& listener) const;

   /// The names of a tileset's metatiles, for the dictionary's functions.
   std::vector<std::string> metatiles_of(const std::string& tileset) const;

   MapExtra* find_extra(const std::string& id) const;

   /// The first map whose file can be read, or nothing.
   std::optional<std::string> first_map() const;

   void read_palette(const json::Object& data);
   void paint(json::Object& data, int on, const std::vector<Cell>& cells, const Stamp& painted) const;
   void apply_attribute(Document& target, const std::vector<Cell>& cells);
   /// Runs an edit as one undo step; a refused one leaves everything as it was and says why.
   /// @return whether it went through
   bool run(const std::string& label, Document& target, const Change& change);

   World& world_;
   std::optional<std::string> map_name_;
   MapTool tool_ = MapTool::Paint;
   Extras extras_;
   MapExtra* extra_ = nullptr;
   MapExtra* marked_ = nullptr;
   std::optional<Stamp> stamp_;
   AttributeField field_ = AttributeField::Collision;
   int64_t field_value_ = 1;
   std::optional<std::string> field_behavior_;
   bool attributes_shown_ = true;
   bool front_faded_ = false;

   /// Backgrounds of the layers not drawn.
   std::set<int> hidden_bgs_;

   /// The current tile layer's background, or nothing for the attribute layer.
   std::optional<int> current_bg_;

   /// False until a map with tile layers was shown: it starts on its back one, not the attributes.
   bool layer_chosen_ = false;

   std::vector<std::string> names_;
   std::vector<PaletteSection> palette_;
   MetatileAtlas atlas_{{}};
   int atlas_version_ = 0;

   /// What the atlas was drawn for (nothing: draw it again).
   std::optional<std::string> atlas_key_;

   Compiled<CompiledMap> result_;

   /// Whether the last edit changed the world file, which Undo then takes back first.
   bool world_edited_last_ = false;
};

} // namespace jasper
