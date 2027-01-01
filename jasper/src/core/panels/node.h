/// @file
/// What a part of the Studio shows, described without a window. A panel returns a tree of nodes; the application shows
/// every node with one of Haiku's own controls, and tests use the tree as a person uses the window.
///
/// Nodes are plain values. A control's functions run in the thread of the window that owns the panel.
#pragma once

#include <functional>
#include <initializer_list>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <variant>
#include <vector>

#include "compilers/images.h"
#include "worlds/map_format.h"

namespace jasper
{

class MapSession;
class Panel;
struct Node;

/// How a text looks.
enum class TextStyle
{
   Normal,
   Heading,
   Muted,
   Error,
   Warning,
   Mono,
};

/// Nodes one below the other.
struct ColumnNode
{
   std::vector<Node> items;
};

/// Nodes side by side.
struct RowNode
{
   std::vector<Node> items;
};

/// Panes with a border the user can move.
struct SplitNode
{
   bool is_horizontal;   ///< Whether the panes are side by side.
   std::vector<Node> panes;
};

/// A node that scrolls when it is taller than its place.
struct ScrollNode
{
   std::shared_ptr<const Node> content;
};

/// Shows the new content of a part of a page without the rest.
class LivePart
{
public:
   /// Set by the control that shows the part while there is one. It gets a node without embedded panels.
   std::function<void(const Node& content)> show;
};

/// A node that changes often, alone.
struct LiveNode
{
   std::shared_ptr<LivePart> part;
   std::shared_ptr<const Node> content;
};

/// A node in a titled frame.
struct GroupNode
{
   std::string title;
   std::shared_ptr<const Node> content;
};

/// Tabs, of which only the chosen one's content is made.
struct TabsNode
{
   struct Tab
   {
      std::string id;
      std::string title;

      bool operator==(const Tab&) const = default;
   };

   std::vector<Tab> tabs;
   std::string selected;
   std::shared_ptr<const Node> content;
   std::function<void(const std::string& id)> select;
};

/// A text. Long ones wrap.
struct LabelNode
{
   std::string text;
   TextStyle style = TextStyle::Normal;
};

struct ButtonNode
{
   std::string label;
   bool is_primary = false;   ///< Whether the Enter key presses it.
   std::function<void()> click;
};

/// An entry of a menu; one without a label is a separator.
struct MenuEntry
{
   std::string label;
   std::function<void()> click;
   bool is_enabled = true;
   bool is_ticked = false;
   std::vector<MenuEntry> entries = {};   ///< A submenu's.
   char shortcut = 0;                     ///< Its key with the command key: 'k', or 'K' with Shift too (0: none).
};

/// Whether two menus show the same; what their entries do is not compared.
bool looks_same(const std::vector<MenuEntry>& a, const std::vector<MenuEntry>& b);

/// A button that opens a menu.
struct MenuButtonNode
{
   std::string label;
   std::vector<MenuEntry> entries;
};

/// A line of text to enter.
struct TextFieldNode
{
   std::string label;
   std::string value;
   std::function<void(const std::string& text)> commit;   ///< Called on Enter, or when the field is left.
};

/// A whole number to enter.
struct NumberFieldNode
{
   std::string label;
   int64_t value;
   int64_t least;
   int64_t most;
   std::function<void(int64_t number)> commit;
};

/// A whole number to choose by moving a knob; each place it passes counts.
struct SliderNode
{
   std::string label;
   int64_t value;
   int64_t least;
   int64_t most;
   std::function<void(int64_t number)> set;
};

/// One of some texts.
struct ChoiceNode
{
   std::string label;
   std::vector<std::string> options;
   int selected = -1;   ///< -1: none.
   std::function<void(int index)> select;
};

struct CheckNode
{
   std::string label;
   bool value = false;
   std::function<void(bool value)> set;
};

/// An entry of a list, with those below it when the list is a tree.
struct ListEntry
{
   std::string id;
   std::string text;
   std::string detail = {};   ///< Shown after the text.
   TextStyle style = TextStyle::Normal;
   std::optional<bool> ticked = {};   ///< The state of its check box, or nothing without one.
   bool starts_open = true;
   std::vector<ListEntry> entries = {};
   std::string tip = {};              ///< Shown while the mouse rests on it.
   std::shared_ptr<const PixelImage> picture = {};   ///< Shown before the text; null: none.
};

struct ListNode
{
   std::vector<ListEntry> entries;
   std::string selected;   ///< The chosen entry's id (empty: none).
   std::function<void(const std::string& id)> select;
   std::function<void(const std::string& id)> activate;            ///< A double click; may be empty.
   std::function<void(const std::string& id, bool ticked)> tick;   ///< May be empty.

   /// Takes an entry that was dragged to another one of the list; may be empty.
   /// @param is_before  whether it was dropped on the upper edge, to go before the other, not into or behind it
   std::function<void(const std::string& id, const std::string& onto, bool is_before)> drop = {};
};

/// Rows of cells, some of which can be changed in place.
struct TableNode
{
   /// What a column's cells take.
   struct Column
   {
      std::string title;
      bool is_text = false;               ///< Whether its cells take a text.
      std::vector<std::string> options = {};   ///< The texts its cells choose from (empty: they do not).
      float width = 0;                    ///< In characters (0: as wide as its texts).
      std::string tip = {};               ///< Shown while the mouse rests on its title.
   };

   struct Cell
   {
      std::string text;
      TextStyle style = TextStyle::Normal;
      std::optional<bool> ticked = {};   ///< The state of its check box, or nothing without one.
      bool is_fixed = false;             ///< Whether it cannot be changed, though others of its column can.
      bool is_marked = false;            ///< Whether it stands out.
      std::optional<Rgb> back = {};      ///< The color behind its text, or nothing for the usual one.
      std::string tip = {};              ///< Shown while the mouse rests on it.
   };

   std::vector<Column> columns;
   std::vector<std::vector<Cell>> rows;
   int selected = -1;
   std::function<void(int row)> select;
   std::function<void(int row)> activate;   ///< A double click on a cell that takes nothing; may be empty.
   std::function<void(int row, int column, const std::string& text)> commit;
   std::function<void(int row, int column, bool ticked)> tick = {};   ///< May be empty.

   /// Takes each click on a cell, which chooses no row then; may be empty.
   std::function<void(int row, int column)> press = {};
};

/// Something the user did on a picture, in the picture's pixels.
struct PictureEvent
{
   enum class Kind
   {
      Press,
      Drag,      ///< The mouse moved with the button down.
      Release,
      Hover,     ///< The mouse moved with no button down.
      Leave,
      Key,
   };

   Kind kind;
   int x = 0;
   int y = 0;
   bool is_secondary = false;   ///< Whether the right button was pressed.
   std::string key = {};
};

/// What is dragged from one control to another.
struct Carried
{
   std::string text;    ///< For the control it is dropped on.
   PixelImage image;    ///< Shown at the mouse.
};

inline constexpr Rgb kWhite = {255, 255, 255};

/// A text on a picture, in the window's letters.
struct Caption
{
   int x;          ///< Its left edge, in the picture's pixels.
   int y;          ///< The top of its line.
   std::string text;
   Rgb color = kWhite;

   bool operator==(const Caption&) const = default;
};

/// A picture, enlarged, that may react to the mouse.
struct PictureNode
{
   std::shared_ptr<const PixelImage> image;
   int zoom = 1;
   int line_step = 0;          ///< Pixels between thin grid lines (0: none).
   int strong_line_step = 0;   ///< Pixels between strong grid lines (0: none).
   std::vector<CellArea> frames = {};   ///< Areas in a frame, in pixels.
   std::vector<CellArea> shaded = {};   ///< Areas in a shade, in pixels.
   bool is_checkered = false;      ///< Whether see-through pixels show a checkered pattern.
   bool picks_pixel = false;       ///< Whether a click picks one pixel: the pointer is a cross then.
   std::string hint = {};          ///< Shown over the picture.
   std::vector<Caption> captions = {};
   std::function<void(const PictureEvent&)> on_event = {};   ///< May be empty.

   /// What a drag that leaves the picture carries, or nothing; may be empty. It changes nothing the page shows.
   std::function<std::optional<Carried>()> carry = {};

   /// Takes what was dropped at a pixel; may be empty.
   /// @return whether it could be used
   std::function<bool(const std::string& text, int x, int y)> drop = {};
};

/// Small pictures to choose from.
struct GalleryNode
{
   struct Item
   {
      std::string id;
      std::shared_ptr<const PixelImage> image;   ///< Null: only its name shows.
   };

   std::vector<Item> items;
   std::string selected;
   std::function<void(const std::string& id)> select;
   std::function<bool(const std::string& text)> drop = {};   ///< Takes what was dropped on it; may be empty.
};

/// A source text with colors, for scripts.
struct CodeNode
{
   enum class SpanKind
   {
      Keyword,
      Type,
      Text,
      Number,
      Comment,
      Reference,
      Error,
   };

   /// A colored part of a line, in bytes from the start of the text.
   struct Span
   {
      size_t start;
      size_t length;
      SpanKind kind;
   };

   /// A problem at a place, both counted from 1.
   struct Mark
   {
      int line;
      int column;
      bool is_error;
      std::string message;

      bool operator==(const Mark&) const = default;
   };

   /// A place to jump to; a new number jumps once.
   struct Target
   {
      int number;
      int line;
      int column;
      bool takes_focus = true;   ///< Whether the keyboard goes there too.
   };

   /// A text to put in at the cursor; a new number puts it in once.
   struct Insertion
   {
      int number;
      std::string text;
   };

   std::string text;
   bool is_read_only = false;
   bool has_line_numbers = true;
   std::vector<Mark> marks = {};
   std::optional<Target> target = {};
   std::optional<Insertion> insertion = {};
   std::function<void(const std::string& text)> commit;   ///< Called after each change.
   std::function<std::vector<Span>(const std::string& text)> color;

   /// The words that may stand where a text ends, best first; may be empty.
   std::function<std::vector<std::string>(const std::string& before)> complete;

   /// What a word means after a text, or nothing; may be empty.
   std::function<std::optional<std::string>(const std::string& before, const std::string& word)> help;
};

/// Another panel.
struct EmbeddedNode
{
   Panel* panel;
};

/// The map editor.
struct MapEditorNode
{
   MapSession* session;
};

/// One node with what every kind has.
struct Node
{
   using Kind =
      std::variant<ColumnNode, RowNode, SplitNode, ScrollNode, GroupNode, TabsNode, LabelNode, ButtonNode,
                   MenuButtonNode, TextFieldNode, NumberFieldNode, SliderNode, ChoiceNode, CheckNode, ListNode,
                   TableNode, PictureNode, GalleryNode, CodeNode, EmbeddedNode, MapEditorNode, LiveNode>;

   /// What with() changes; what is not given stays.
   struct Traits
   {
      std::optional<std::string> key = {};
      std::optional<std::string> tip = {};
      std::optional<bool> enabled = {};
      std::optional<bool> fills = {};
      std::optional<float> width = {};
      std::optional<float> height = {};
   };

   Kind kind;
   std::string key = {};     ///< Tells a control from the one shown at its place before: another key, another control.
   std::string tip = {};     ///< Shown while the mouse rests on it.
   bool is_enabled = true;   ///< False: neither it nor what is inside it can be used.
   bool fills = false;       ///< Whether it takes the room its neighbors leave.
   float width = 0;          ///< In characters (0: as wide as it needs).
   float height = 0;         ///< In lines (0: as high as it needs).

   /// The node with some traits changed.
   Node with(Traits traits) const;

   /// The nodes inside this one; an embedded panel's view is made for it.
   std::vector<Node> children() const;
};

/// A tree with each embedded panel replaced by its view, so it can be shown without the panels.
Node expanded(const Node& node);

/// Short ways to write the common nodes.
namespace nodes
{

/// The nodes of a column or row. Those that are missing (nothing) are left out.
struct Items
{
   Items(std::initializer_list<std::optional<Node>> items);
   Items(std::vector<Node> items);

   std::vector<Node> nodes;
};

Node column(Items items);
Node row(Items items);

/// Nodes in rows of some each.
Node rows(const std::vector<Node>& items, size_t across);
Node split(bool is_horizontal, std::vector<Node> panes);
Node scroll(Node content);
Node group(const std::string& title, Node content);
Node live(std::shared_ptr<LivePart> part, Node content);
Node tabs(std::vector<TabsNode::Tab> tabs, const std::string& selected, Node content,
          std::function<void(const std::string&)> select);
Node label(const std::string& text, TextStyle style = TextStyle::Normal);
Node button(const std::string& label, std::function<void()> click);
Node menu_button(const std::string& label, std::vector<MenuEntry> entries);
Node text(const std::string& label, const std::string& value, std::function<void(const std::string&)> commit);

/// A text field beside a menu with texts to pick from.
Node text_or_pick(const std::string& label, const std::string& value, const std::vector<std::string>& names,
                  const std::function<void(const std::string&)>& commit);
Node number(const std::string& label, int64_t value, int64_t least, int64_t most, std::function<void(int64_t)> commit);
Node slider(int64_t value, int64_t least, int64_t most, std::function<void(int64_t)> set);

/// A choice by its text; one that is not among the names chooses none.
Node choice(const std::string& label, const std::vector<std::string>& names, const std::string& chosen,
            std::function<void(const std::string&)> select);
Node check(const std::string& label, bool value, std::function<void(bool)> set);

/// A choice by the place among its names.
Node choice_at(const std::string& label, std::vector<std::string> names, int chosen, std::function<void(int)> select);

/// A text of several lines to enter; it is handed over after each change.
Node lines(const std::string& value, std::function<void(const std::string&)> commit);

/// A list; what was chosen is shown as chosen.
Node list(std::vector<ListEntry> entries, const std::string& selected, std::function<void(const std::string&)> select);

/// A picture at a zoom.
Node picture(PixelImage image, int zoom = 1);

/// A table that only shows texts.
Node table(const std::vector<std::string>& titles, const std::vector<std::vector<std::string>>& rows);
Node embedded(Panel& panel);

/// A square of one color.
Node swatch(Rgb color);

} // namespace nodes

/// @name Using a view as a person does
/// A control is named by its key or its label. One that is missing or disabled throws DocumentError.
/// @{
void press(const Node& view, const std::string& name);
void enter(const Node& view, const std::string& name, const std::string& text);
void enter_number(const Node& view, const std::string& name, int64_t number);
void slide(const Node& view, const std::string& name, int64_t number);
void tick(const Node& view, const std::string& name, bool value);
void pick(const Node& view, const std::string& name, const std::string& option);
void show_tab(const Node& view, const std::string& id);
ListNode list_of(const Node& view, const std::string& name);
TableNode table_of(const Node& view, const std::string& name);
PictureNode picture_of(const Node& view, const std::string& name);
GalleryNode gallery_of(const Node& view, const std::string& name);
CodeNode code_of(const Node& view, const std::string& name);

/// Every text shown, in reading order.
std::vector<std::string> labels_of(const Node& view);
/// @}

} // namespace jasper
