/// @file
/// Walks through the Battle page: every panel, every tab in it and the entries of its lists. Each has to show what it
/// is for; a panel that can't shows an error alone.
#include <algorithm>
#include <memory>

#include "calls.h"
#include "errors.h"
#include "pages/battle_page.h"
#include "panels/silent_host.h"
#include "text.h"

namespace jasper::probe
{

namespace
{

class Walk
{
public:
   Walk(const std::string& file, const std::string& engine) : page_(engine)
   {
      page_.set_host(&host_);
      page_.open(file);
   }

   json::Object run(const std::string& wanted)
   {
      json::Object found;

      for (Panel* inner : page_.inner_panels())
      {
         auto& panel = dynamic_cast<battle_edits::views::BattlePanel&>(*inner);

         if (!wanted.empty() && panel.id() != wanted)
         {
            continue;
         }

         views_ = 0;
         problems_ = {};
         page_.show_panel(panel.id());

         try
         {
            show(panel, "", true);
         }
         catch (const std::exception& error)
         {
            problems_.add(message("FAILED: ", error.what()));
         }

         json::Object result;
         result.set("views", views_);
         result.set("problems", problems_);
         found.set(panel.id(), result);
      }

      found.set("dirty", page_.dirty());
      return found;
   }

private:
   static constexpr size_t kMostEntries = 12;

   static void collect(const Node& node, std::vector<Node>& found)
   {
      found.push_back(node);

      for (const Node& child : node.children())
      {
         collect(child, found);
      }
   }

   static void flatten(const std::vector<ListEntry>& entries, std::vector<std::string>& ids)
   {
      for (const ListEntry& entry : entries)
      {
         ids.push_back(entry.id);
         flatten(entry.entries, ids);
      }
   }

   template <typename T>
   static std::vector<T> all_of(Panel& panel)
   {
      std::vector<Node> nodes;
      std::vector<T> found;
      collect(panel.view(), nodes);

      for (const Node& node : nodes)
      {
         if (const T* one = std::get_if<T>(&node.kind))
         {
            found.push_back(*one);
         }
      }

      return found;
   }

   void look(Panel& panel, const std::string& path)
   {
      views_++;
      Node view = panel.view();
      const LabelNode* label = std::get_if<LabelNode>(&view.kind);

      if (label != nullptr)
      {
         problems_.add(path + ": " + label->text);
      }
   }

   void show(Panel& panel, const std::string& path, bool goes_into_tabs)
   {
      look(panel, path);
      std::vector<TabsNode> tabs = all_of<TabsNode>(panel);

      if (goes_into_tabs && !tabs.empty())
      {
         for (const TabsNode::Tab& tab : tabs.front().tabs)
         {
            all_of<TabsNode>(panel).front().select(tab.id);
            show(panel, path + "/tab " + tab.id, false);
         }

         return;
      }

      for (size_t i = 0; i < all_of<ListNode>(panel).size(); i++)
      {
         std::vector<std::string> ids;
         flatten(all_of<ListNode>(panel)[i].entries, ids);
         ids.resize(std::min(ids.size(), kMostEntries));

         for (const std::string& id : ids)
         {
            std::vector<ListNode> lists = all_of<ListNode>(panel);

            if (i < lists.size() && lists[i].select)
            {
               lists[i].select(id);
               look(panel, message(path, "/list ", i, " ", id));
            }
         }
      }
   }

   SilentHost host_;
   BattlePage page_;
   int views_ = 0;
   json::Array problems_;
};

} // namespace

json::Value walk_battle_page(const json::Object& request)
{
   return Walk(request.text_or("path", ""), request.text_or("engine", "")).run(request.text_or("panel", ""));
}

} // namespace jasper::probe
