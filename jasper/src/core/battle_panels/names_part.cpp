/// @file
/// See names_part.h.
#include "battle_panels/names_part.h"

#include <algorithm>
#include <utility>

#include "battle_panels/fields.h"
#include "collections.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr float kLineHeight = 1.4f;
constexpr int kFewestLines = 2;
constexpr int kMostLines = 8;

std::vector<std::string> moved(std::vector<std::string> names, int from, int by)
{
   std::swap(names.at(static_cast<size_t>(from)), names.at(static_cast<size_t>(from + by)));
   return names;
}

} // namespace

NamesPart::NamesPart(BattlePanel& panel, std::string noun) : panel_(panel), noun_(std::move(noun))
{
}

Node NamesPart::node(const std::string& title, const std::vector<std::string>& names,
                     const std::vector<std::string>& offers,
                     const std::function<void(const std::vector<std::string>&)>& set)
{
   return node(title, names, offers, set, Looks{});
}

Node NamesPart::node(const std::string& title, const std::vector<std::string>& names,
                     const std::vector<std::string>& offers,
                     const std::function<void(const std::vector<std::string>&)>& set, const Looks& looks)
{
   std::vector<std::string> others = without(offers, names);

   if (!contains(names, picked_))
   {
      picked_ = names.empty() ? "" : names.front();
   }

   int place = index_of(names, picked_);
   std::vector<ListEntry> entries = mapped(distinct(names), [&](const std::string& name)
   {
      return ListEntry{.id = name, .text = looks.line ? looks.line(name) : name};
   });
   float height = static_cast<float>(std::clamp(count_of(names), kFewestLines, kMostLines)) * kLineHeight;
   Node list = nodes::list(std::move(entries), picked_, [this](const std::string& name)
   {
      picked_ = name;
      panel_.refresh();
   }).with({.key = noun_ + " names", .height = height});

   std::vector<Node> buttons = {
      nodes::button("Add", [this, names, others, set]
      {
         panel_.ask_one("Add " + noun_, noun_, others, [this, names, set](const std::string& name)
         {
            picked_ = name;
            std::vector<std::string> now = names;
            now.push_back(name);
            set(now);
         });
      }).with({.key = "add " + noun_, .enabled = !others.empty() && count_of(names) < looks.most}),
      nodes::button("Remove", [names, place, set]
      {
         std::vector<std::string> now = names;
         now.erase(now.begin() + place);
         set(now);
      }).with({.key = "remove " + noun_, .enabled = place >= 0}),
   };

   if (looks.is_ordered)
   {
      buttons.push_back(nodes::button("Up", [names, place, set] { set(moved(names, place, -1)); })
                           .with({.key = "up " + noun_, .enabled = place > 0}));
      buttons.push_back(nodes::button("Down", [names, place, set] { set(moved(names, place, 1)); })
                           .with({.key = "down " + noun_, .enabled = place >= 0 && place < count_of(names) - 1}));
   }

   std::vector<Node> parts;

   if (!title.empty())
   {
      parts.push_back(nodes::label(title));
   }

   parts.push_back(std::move(list));
   parts.push_back(fields::row(buttons));
   return nodes::column(std::move(parts)).with({.key = noun_});
}

} // namespace jasper::battle_edits::views
