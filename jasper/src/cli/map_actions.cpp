/// @file
/// See map_actions.h.
#include "map_actions.h"

#include <algorithm>
#include <array>
#include <functional>
#include <utility>

#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::map_actions
{

namespace
{

using Action = json::Object;

std::string text(const Action& action, std::string_view key)
{
   const std::string* found = action.text(key);

   if (found == nullptr)
   {
      throw DocumentError(message(action.text_or("action", ""), " needs ", json::repr(json::Value(key))));
   }

   return *found;
}

int number(const Action& action, std::string_view key, int missing)
{
   return static_cast<int>(action.integer(key, missing));
}

std::string lower(std::string_view text)
{
   constexpr char kToLower = 'a' - 'A';
   std::string lowered(text);
   std::transform(lowered.begin(), lowered.end(), lowered.begin(),
                  [](char c) { return c >= 'A' && c <= 'Z' ? static_cast<char>(c + kToLower) : c; });
   return lowered;
}

/// The entry of a list whose name an action gives.
template <typename List, typename NameOf>
auto named(const List& list, const NameOf& name_of, const Action& action, std::string_view key)
{
   std::string wanted = lower(text(action, key));
   auto found = std::find_if(list.begin(), list.end(), [&](auto entry) { return lower(name_of(entry)) == wanted; });

   if (found == list.end())
   {
      throw DocumentError(message("unknown ", key, " ", json::repr(wanted)));
   }

   return *found;
}

MapTool tool(const Action& action)
{
   return named(kMapTools, [](MapTool entry) { return name_of(entry); }, action, "tool");
}

std::vector<Cell> cells(const Action& action)
{
   std::vector<Cell> found;
   const json::Array* listed = action.array("cells");

   for (size_t i = 0; listed != nullptr && i < listed->size(); i++)
   {
      const json::Array* pair = (*listed)[i].array();

      if (pair == nullptr || pair->size() != kPairSize || !(*pair)[0].integer() || !(*pair)[1].integer())
      {
         throw DocumentError("cells are [x, y]");
      }

      found.push_back({static_cast<int>(*(*pair)[0].integer()), static_cast<int>(*(*pair)[1].integer())});
   }

   return found;
}

Stamp stamp(const json::Array& rows)
{
   std::vector<std::vector<Stamp::Entry>> entries;

   for (const json::Value& row : rows)
   {
      if (row.array() == nullptr)
      {
         throw DocumentError("a stamp is a list of rows");
      }

      std::vector<Stamp::Entry>& names = entries.emplace_back();

      for (const json::Value& name : *row.array())
      {
         names.push_back(name.text() != nullptr ? Stamp::Entry(*name.text()) : std::nullopt);
      }
   }

   return Stamp(std::move(entries));
}

void apply(MapSession& session, const Action& action)
{
   const int64_t* layer = action.get("layer").integer();
   session.select_layer(layer != nullptr ? std::optional(static_cast<int>(*layer)) : std::nullopt);
   session.select_tool(tool(action));

   if (const json::Array* rows = action.array("stamp"))
   {
      session.select_stamp(stamp(*rows));
   }

   if (action.text("field") != nullptr)
   {
      const std::string* behavior = action.text("behavior");
      session.select_field(named(kAttributeFields, attribute_cell::name, action, "field"));
      session.select_value(action.integer("value", 0));
      session.select_behavior(behavior != nullptr ? std::optional(*behavior) : std::nullopt);
   }

   session.apply(cells(action));
}

void paint_border(MapSession& session, const Action& action)
{
   session.select_layer(number(action, "layer", 0));
   session.select_tool(tool(action));
   session.paint_border(cells(action));
}

void remove_layer(MapSession& session, const Action& action)
{
   session.select_layer(number(action, "layer", 0));
   session.remove_layer();
}

void set_layer(MapSession& session, const Action& action)
{
   session.select_layer(number(action, "layer", 0));
   session.set_layer(number(action, "bg", 0), number(action, "priority", 0), text(action, "purpose"));
}

void set_tilesets(MapSession& session, const Action& action)
{
   const json::Array* listed = action.array("tilesets");
   session.set_tilesets(listed != nullptr ? listed->texts() : std::vector<std::string>());
}

void set_uses_all(MapSession& session, const Action& action)
{
   const bool* all = action.get("all").flag();
   session.set_uses_all(all != nullptr && *all);
}

using Run = void (*)(MapSession&, const Action&);

const std::vector<std::pair<std::string_view, Run>> kActions = {
   {"apply", apply},
   {"paint_border", paint_border},
   {"resize_border", [](MapSession& s, const Action& a) { s.resize_border(number(a, "w", 1), number(a, "h", 1)); }},
   {"add_layer", [](MapSession& s, const Action& a) { s.add_layer(number(a, "bg", 0)); }},
   {"remove_layer", remove_layer},
   {"set_layer", set_layer},
   {"set_tilesets", set_tilesets},
   {"set_uses_all", set_uses_all},
   {"set_backdrop", [](MapSession& s, const Action& a) { s.set_backdrop(text(a, "color")); }},
   {"trim", [](MapSession& s, const Action&) { s.trim(); }},
   {"undo", [](MapSession& s, const Action&) { s.undo(); }},
   {"redo", [](MapSession& s, const Action&) { s.redo(); }},
};

} // namespace

void run(MapSession& session, const Action& action)
{
   const std::string* name = action.text("action");

   if (name == nullptr)
   {
      throw DocumentError("an action needs an \"action\" name");
   }

   auto found = std::find_if(kActions.begin(), kActions.end(), [&](const auto& entry) { return entry.first == *name; });

   if (found == kActions.end())
   {
      throw DocumentError("unknown action " + json::repr(*name));
   }

   found->second(session, action);
}

} // namespace jasper::map_actions
