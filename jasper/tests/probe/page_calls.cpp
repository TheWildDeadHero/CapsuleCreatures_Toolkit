/// @file
/// Uses a page of the Studio at random, the way a careless person would: every button, field and list. What the page
/// shows is not judged; it must neither end the program nor let a refusal escape.
#include <algorithm>
#include <random>

#include "calls.h"
#include "errors.h"
#include "pages/battle_page.h"
#include "pages/studio.h"
#include "panels/silent_host.h"
#include "text.h"

namespace jasper::probe
{

namespace
{

class Monkey
{
public:
   Monkey(const std::string& file, const std::string& engine, uint32_t seed) :
      random_(seed), studio_(&host_, ProgramFiles{.engine = engine})
   {
      studio_.open(file);
   }

   std::string use(const std::string& page, int steps, const std::string& tab)
   {
      studio_.show_page(page);

      auto* battle = dynamic_cast<BattlePage*>(&studio_.page());

      if (battle != nullptr && !tab.empty())
      {
         battle->show_panel(tab);
      }
      else if (!tab.empty())
      {
         show_tab(studio_.page().view(), tab);
      }

      for (int i = 0; i < steps; i++)
      {
         std::vector<Node> nodes;
         collect(studio_.page().view(), nodes);
         std::erase_if(nodes, [&](const Node& node)
         {
            const TabsNode* tabs = std::get_if<TabsNode>(&node.kind);
            bool is_way_out = tabs != nullptr &&
                              std::ranges::any_of(tabs->tabs, [&](const TabsNode::Tab& one) { return one.id == tab; });
            return (!tab.empty() && (is_way_out || node.key == BattlePage::kNavigator)) || takes_long(node);
         });
         answer();

         if (nodes.empty())
         {
            break;
         }

         const Node node = nodes[below(nodes.size())];
         act(node);
         host_.run_waiting();

         constexpr size_t kUndoChance = 12;

         if (below(kUndoChance) == 0)
         {
            below(kCoin) == 0 ? studio_.page().undo() : studio_.page().redo();
         }
      }

      return message(actions_, " actions, ", host_.asked().size(), " questions");
   }

   const std::string& last() const
   {
      return last_;
   }

private:
   static constexpr size_t kCoin = 2;

   /// Whether a button builds a program.
   static bool takes_long(const Node& node)
   {
      const ButtonNode* button = std::get_if<ButtonNode>(&node.kind);
      return button != nullptr && (button->label == "Run" || button->label == "Check");
   }

   static void flatten(const std::vector<ListEntry>& entries, std::vector<std::string>& ids)
   {
      for (const ListEntry& entry : entries)
      {
         ids.push_back(entry.id);
         flatten(entry.entries, ids);
      }
   }

   size_t below(size_t count)
   {
      return std::uniform_int_distribution<size_t>(0, count - 1)(random_);
   }

   /// The nodes a person can use.
   void collect(const Node& node, std::vector<Node>& found)
   {
      if (!node.is_enabled)
      {
         return;
      }

      bool is_layout = !node.children().empty() && !std::holds_alternative<TabsNode>(node.kind);

      if (!is_layout && !std::holds_alternative<LabelNode>(node.kind))
      {
         found.push_back(node);
      }

      for (const Node& child : node.children())
      {
         collect(child, found);
      }
   }

   std::string some_text()
   {
      static const std::vector<std::string> kTexts = {
         "", "x", "sprite:A", "text:B", "0", "12", "-1", "#ff00ff", "a, b, c", "1, 2, 3", "W\u00e4h{x", "{wait}",
         "text_box:C", "door:D", "stand", "0x10", "two\nlines", "CREDITS"};
      return kTexts[below(kTexts.size())];
   }

   void answer()
   {
      switch (below(kCoin + 1))
      {
      case 0:
         host_.answer(SilentHost::Yes{});
         break;

      case 1:
         host_.answer(some_text());
         break;

      default:
         host_.answer([this](Panel& form)
         {
            constexpr int kTouches = 3;

            for (int i = 0; i < kTouches; i++)
            {
               std::vector<Node> nodes;
               collect(form.view(), nodes);

               if (!nodes.empty())
               {
                  act(Node(nodes[below(nodes.size())]));
               }
            }
         });
         break;
      }
   }

   void click(const std::vector<MenuEntry>& entries)
   {
      if (entries.empty())
      {
         return;
      }

      const MenuEntry& entry = entries[below(entries.size())];

      if (!entry.entries.empty())
      {
         click(entry.entries);
      }
      else if (entry.click && entry.is_enabled)
      {
         last_ += "/" + entry.label;
         entry.click();
      }
   }

   void act(const Node& node)
   {
      actions_++;
      last_ = node.key;
      std::visit([&](const auto& held) { use_one(held); }, node.kind);
   }

   void use_one(const auto&)
   {
   }

   void use_one(const ButtonNode& held)
   {
      last_ += "/" + held.label;
      held.click();
   }

   void use_one(const MenuButtonNode& held)
   {
      click(held.entries);
   }

   void use_one(const TextFieldNode& held)
   {
      last_ += "/" + held.label;
      held.commit(some_text());
   }

   void use_one(const NumberFieldNode& held)
   {
      last_ += "/" + held.label;
      held.commit(std::uniform_int_distribution<int64_t>(held.least, std::max(held.least, held.most))(random_));
   }

   void use_one(const SliderNode& held)
   {
      last_ += "/slider";
      held.set(std::uniform_int_distribution<int64_t>(held.least, std::max(held.least, held.most))(random_));
   }

   void use_one(const ChoiceNode& held)
   {
      last_ += "/" + held.label;

      if (!held.options.empty())
      {
         held.select(static_cast<int>(below(held.options.size())));
      }
   }

   void use_one(const CheckNode& held)
   {
      last_ += "/" + held.label;
      held.set(!held.value);
   }

   void use_one(const TabsNode& held)
   {
      held.select(held.tabs[below(held.tabs.size())].id);
   }

   void use_one(const ListNode& held)
   {
      if (held.entries.empty())
      {
         return;
      }

      std::vector<std::string> ids;
      flatten(held.entries, ids);
      const std::string id = ids[below(ids.size())];
      last_ += "/" + id;

      if (held.drop && below(kCoin) == 0)
      {
         held.drop(id, ids[below(ids.size())], below(kCoin) == 0);
      }
      else if (held.tick && below(kCoin) == 0)
      {
         held.tick(id, below(kCoin) == 0);
      }
      else if (held.activate && below(kCoin) == 0)
      {
         held.activate(id);
      }
      else if (held.select)
      {
         held.select(id);
      }
   }

   void use_one(const TableNode& held)
   {
      if (held.rows.empty())
      {
         return;
      }

      int row = static_cast<int>(below(held.rows.size()));
      size_t column = below(held.columns.size());
      const TableNode::Column& kind = held.columns[column];
      const TableNode::Cell& cell = held.rows[static_cast<size_t>(row)].at(column);

      last_ += message("/row ", row, " ", kind.title);

      if (held.press && below(kCoin) == 0)
      {
         held.press(row, static_cast<int>(column));
         return;
      }

      if (cell.is_fixed)
      {
         return;
      }

      if (cell.ticked && held.tick)
      {
         held.tick(row, static_cast<int>(column), !*cell.ticked);
      }
      else if (held.commit && !kind.options.empty())
      {
         held.commit(row, static_cast<int>(column), kind.options[below(kind.options.size())]);
      }
      else if (held.commit && kind.is_text)
      {
         held.commit(row, static_cast<int>(column), some_text());
      }
      else if (held.activate && below(kCoin) == 0)
      {
         held.activate(row);
      }
      else if (held.select)
      {
         held.select(row);
      }
   }

   void use_one(const PictureNode& held)
   {
      using Kind = PictureEvent::Kind;

      if (!held.on_event || held.image == nullptr || held.image->count() == 0)
      {
         return;
      }

      for (Kind kind : {Kind::Press, Kind::Drag, Kind::Release, Kind::Hover, Kind::Leave})
      {
         held.on_event({.kind = kind, .x = static_cast<int>(below(static_cast<size_t>(held.image->w))),
                        .y = static_cast<int>(below(static_cast<size_t>(held.image->h)))});
      }
   }

   void use_one(const GalleryNode& held)
   {
      if (!held.items.empty())
      {
         held.select(held.items[below(held.items.size())].id);
      }
   }

   void use_one(const CodeNode& held)
   {
      if (held.color)
      {
         held.color(held.text);
      }

      if (held.commit && !held.is_read_only)
      {
         held.commit(held.text.substr(0, held.text.size() / kCoin) + some_text());
      }
   }

   std::mt19937 random_;
   SilentHost host_;
   Studio studio_;
   int actions_ = 0;
   std::string last_;
};

} // namespace

json::Value use_page(const json::Object& request)
{
   Monkey monkey(request.text_or("file", ""), request.text_or("engine", ""),
                 static_cast<uint32_t>(request.integer("seed", 0)));

   try
   {
      return monkey.use(request.text_or("page", ""), static_cast<int>(request.integer("steps", 1)),
                        request.text_or("tab", ""));
   }
   catch (const std::exception& e)
   {
      throw DocumentError(message("after ", monkey.last(), ": ", e.what()));
   }
}

} // namespace jasper::probe
