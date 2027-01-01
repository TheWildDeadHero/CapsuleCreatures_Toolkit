/// @file
/// See node.h.
#include "panels/node.h"

#include <algorithm>
#include <type_traits>

#include "errors.h"
#include "panels/panel.h"
#include "text.h"

namespace jasper
{

namespace
{

std::shared_ptr<const Node> shared(Node node)
{
   return std::make_shared<const Node>(std::move(node));
}

/// The text that names a control, or an empty one.
std::string label_of(const Node& node)
{
   return std::visit([](const auto& kind) -> std::string
   {
      if constexpr (requires { kind.label; })
      {
         return kind.label;
      }
      else
      {
         return "";
      }
   }, node.kind);
}

/// Every node of a tree, in reading order. What is inside a disabled node is disabled too.
void collect(const Node& node, std::vector<Node>& found)
{
   found.push_back(node);

   for (const Node& child : node.children())
   {
      collect(child.with({.enabled = child.is_enabled && node.is_enabled}), found);
   }
}

std::vector<Node> all_of(const Node& view)
{
   std::vector<Node> found;
   collect(view, found);
   return found;
}

/// A control as a user would find it.
template <typename Kind>
Kind use(const Node& view, const std::string& name)
{
   for (const Node& node : all_of(view))
   {
      const Kind* kind = std::get_if<Kind>(&node.kind);

      if (kind != nullptr && (node.key == name || label_of(node) == name))
      {
         if (!node.is_enabled)
         {
            throw DocumentError(message(name, " is disabled"));
         }

         return *kind;
      }
   }

   throw DocumentError(message("no control ", name, " is shown"));
}

} // namespace

Node Node::with(Traits traits) const
{
   Node made = *this;
   made.key = traits.key.value_or(key);
   made.tip = traits.tip.value_or(tip);
   made.is_enabled = traits.enabled.value_or(is_enabled);
   made.fills = traits.fills.value_or(fills);
   made.width = traits.width.value_or(width);
   made.height = traits.height.value_or(height);
   return made;
}

std::vector<Node> Node::children() const
{
   return std::visit([](const auto& held) -> std::vector<Node>
   {
      using Held = std::decay_t<decltype(held)>;

      if constexpr (std::is_same_v<Held, ColumnNode> || std::is_same_v<Held, RowNode>)
      {
         return held.items;
      }
      else if constexpr (std::is_same_v<Held, SplitNode>)
      {
         return held.panes;
      }
      else if constexpr (requires { held.content; })
      {
         return {*held.content};
      }
      else if constexpr (std::is_same_v<Held, EmbeddedNode>)
      {
         return {held.panel->view()};
      }
      else
      {
         return {};
      }
   }, kind);
}

bool looks_same(const std::vector<MenuEntry>& a, const std::vector<MenuEntry>& b)
{
   return std::equal(a.begin(), a.end(), b.begin(), b.end(), [](const MenuEntry& x, const MenuEntry& y)
   {
      return x.label == y.label && x.is_enabled == y.is_enabled && x.is_ticked == y.is_ticked &&
             x.shortcut == y.shortcut && looks_same(x.entries, y.entries);
   });
}

Node expanded(const Node& node)
{
   auto expand_all = [](std::vector<Node>& children)
   {
      for (Node& child : children)
      {
         child = expanded(child);
      }
   };

   if (const EmbeddedNode* embedded = std::get_if<EmbeddedNode>(&node.kind))
   {
      // The panel's view takes the place, and what was said about the place.
      Node view = expanded(embedded->panel->view());
      return view.with({.key = node.key.empty() ? view.key : node.key, .enabled = node.is_enabled && view.is_enabled,
                        .fills = node.fills || view.fills, .width = node.width > 0 ? node.width : view.width,
                        .height = node.height > 0 ? node.height : view.height});
   }

   Node made = node;
   std::visit([&](auto& kind)
   {
      if constexpr (requires { kind.items; } && requires { expand_all(kind.items); })
      {
         expand_all(kind.items);
      }
      else if constexpr (requires { kind.panes; })
      {
         expand_all(kind.panes);
      }
      else if constexpr (requires { kind.content; })
      {
         kind.content = shared(expanded(*kind.content));
      }
   }, made.kind);
   return made;
}

namespace nodes
{

Items::Items(std::initializer_list<std::optional<Node>> items)
{
   for (const std::optional<Node>& item : items)
   {
      if (item)
      {
         nodes.push_back(*item);
      }
   }
}

Items::Items(std::vector<Node> items) : nodes(std::move(items))
{
}

Node column(Items items)
{
   return {ColumnNode{std::move(items.nodes)}};
}

Node row(Items items)
{
   return {RowNode{std::move(items.nodes)}};
}

Node rows(const std::vector<Node>& items, size_t across)
{
   std::vector<Node> made;

   for (size_t start = 0; start < items.size(); start += across)
   {
      auto first = items.begin() + static_cast<std::ptrdiff_t>(start);
      auto last = items.begin() + static_cast<std::ptrdiff_t>(std::min(start + across, items.size()));
      made.push_back(row(std::vector<Node>(first, last)));
   }

   return column(std::move(made));
}

Node split(bool is_horizontal, std::vector<Node> panes)
{
   return {SplitNode{is_horizontal, std::move(panes)}};
}

Node scroll(Node content)
{
   return {ScrollNode{shared(std::move(content))}};
}

Node group(const std::string& title, Node content)
{
   return {GroupNode{title, shared(std::move(content))}};
}

Node live(std::shared_ptr<LivePart> part, Node content)
{
   return {LiveNode{std::move(part), shared(std::move(content))}};
}

Node tabs(std::vector<TabsNode::Tab> tabs, const std::string& selected, Node content,
          std::function<void(const std::string&)> select)
{
   return {TabsNode{std::move(tabs), selected, shared(std::move(content)), std::move(select)}};
}

Node label(const std::string& text, TextStyle style)
{
   return {LabelNode{text, style}};
}

Node button(const std::string& label, std::function<void()> click)
{
   return {ButtonNode{label, false, std::move(click)}};
}

Node menu_button(const std::string& label, std::vector<MenuEntry> entries)
{
   return {MenuButtonNode{label, std::move(entries)}};
}

Node text(const std::string& label, const std::string& value, std::function<void(const std::string&)> commit)
{
   return {TextFieldNode{label, value, std::move(commit)}};
}

Node text_or_pick(const std::string& label, const std::string& value, const std::vector<std::string>& names,
                  const std::function<void(const std::string&)>& commit)
{
   std::vector<MenuEntry> entries;

   for (const std::string& name : names)
   {
      entries.push_back({name, [commit, name] { commit(name); }, true, name == value, {}});
   }

   return row({text(label, value, commit).with({.fills = true}),
               menu_button("Pick", std::move(entries)).with({.enabled = !names.empty()})});
}

Node number(const std::string& label, int64_t value, int64_t least, int64_t most, std::function<void(int64_t)> commit)
{
   return {NumberFieldNode{label, value, least, most, std::move(commit)}};
}

Node slider(int64_t value, int64_t least, int64_t most, std::function<void(int64_t)> set)
{
   return {SliderNode{"", value, least, most, std::move(set)}};
}

Node choice(const std::string& label, const std::vector<std::string>& names, const std::string& chosen,
            std::function<void(const std::string&)> select)
{
   return {ChoiceNode{label, names, index_of(names, chosen), [names, select = std::move(select)](int index)
   {
      select(names.at(static_cast<size_t>(index)));
   }}};
}

Node check(const std::string& label, bool value, std::function<void(bool)> set)
{
   return {CheckNode{label, value, std::move(set)}};
}

Node choice_at(const std::string& label, std::vector<std::string> names, int chosen, std::function<void(int)> select)
{
   return {ChoiceNode{label, std::move(names), chosen, std::move(select)}};
}

Node lines(const std::string& value, std::function<void(const std::string&)> commit)
{
   CodeNode code = {.text = value, .has_line_numbers = false, .commit = std::move(commit), .color = {},
                    .complete = {}, .help = {}};
   return {std::move(code)};
}

Node list(std::vector<ListEntry> entries, const std::string& selected, std::function<void(const std::string&)> select)
{
   return {ListNode{std::move(entries), selected, std::move(select), {}, {}}};
}

Node picture(PixelImage image, int zoom)
{
   return {PictureNode{.image = std::make_shared<const PixelImage>(std::move(image)), .zoom = zoom}};
}

Node table(const std::vector<std::string>& titles, const std::vector<std::vector<std::string>>& rows)
{
   TableNode made = {};

   for (const std::string& title : titles)
   {
      made.columns.push_back({title});
   }

   for (const std::vector<std::string>& texts : rows)
   {
      std::vector<TableNode::Cell>& row = made.rows.emplace_back();

      for (const std::string& text : texts)
      {
         row.push_back({text});
      }
   }

   return {std::move(made)};
}

Node embedded(Panel& panel)
{
   return {EmbeddedNode{&panel}};
}

Node swatch(Rgb color)
{
   constexpr int kSide = 22;
   auto image = std::make_shared<PixelImage>(PixelImage::blank(1, 1));
   image->set(0, color);
   return {PictureNode{.image = std::move(image), .zoom = kSide}};
}

} // namespace nodes

void press(const Node& view, const std::string& name)
{
   use<ButtonNode>(view, name).click();
}

void enter(const Node& view, const std::string& name, const std::string& text)
{
   use<TextFieldNode>(view, name).commit(text);
}

void enter_number(const Node& view, const std::string& name, int64_t number)
{
   use<NumberFieldNode>(view, name).commit(number);
}

void slide(const Node& view, const std::string& name, int64_t number)
{
   use<SliderNode>(view, name).set(number);
}

void tick(const Node& view, const std::string& name, bool value)
{
   use<CheckNode>(view, name).set(value);
}

void pick(const Node& view, const std::string& name, const std::string& option)
{
   ChoiceNode choice = use<ChoiceNode>(view, name);
   int index = index_of(choice.options, option);

   if (index < 0)
   {
      throw DocumentError(message(name, " has no option ", option));
   }

   choice.select(index);
}

void show_tab(const Node& view, const std::string& id)
{
   for (const Node& node : all_of(view))
   {
      const TabsNode* tabs = std::get_if<TabsNode>(&node.kind);

      if (tabs != nullptr && std::ranges::any_of(tabs->tabs, [&](const TabsNode::Tab& tab) { return tab.id == id; }))
      {
         tabs->select(id);
         return;
      }
   }

   throw DocumentError(message("no tab ", id, " is shown"));
}

ListNode list_of(const Node& view, const std::string& name)
{
   return use<ListNode>(view, name);
}

TableNode table_of(const Node& view, const std::string& name)
{
   return use<TableNode>(view, name);
}

PictureNode picture_of(const Node& view, const std::string& name)
{
   return use<PictureNode>(view, name);
}

GalleryNode gallery_of(const Node& view, const std::string& name)
{
   return use<GalleryNode>(view, name);
}

CodeNode code_of(const Node& view, const std::string& name)
{
   return use<CodeNode>(view, name);
}

std::vector<std::string> labels_of(const Node& view)
{
   std::vector<std::string> texts;

   for (const Node& node : all_of(view))
   {
      if (const LabelNode* label = std::get_if<LabelNode>(&node.kind))
      {
         texts.push_back(label->text);
      }
   }

   return texts;
}

} // namespace jasper
