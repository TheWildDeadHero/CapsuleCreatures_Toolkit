/// @file
/// See overrides_panel.h.
#include "world_panels/overrides_panel.h"

#include <algorithm>

#include "collections.h"
#include "json/json_text.h"
#include "text.h"
#include "worlds/map_cells.h"
#include "worlds/map_dictionary.h"

namespace jasper
{

using namespace override_edits;

namespace
{

constexpr const char* kNothing = "(nothing)";

/// How long a set lasts, in the order of kKinds.
const std::vector<std::string>& kind_words()
{
   static const std::vector<std::string> kWords = {"until the map is left", "through a flag", "through a variable"};
   return kWords;
}

/// @name Sizes: widths in characters
///@{
constexpr float kListWidth = 40;
constexpr float kFormWidth = 44;
constexpr float kTickWidth = 4;
constexpr float kCellWidth = 9;
constexpr float kLayerWidth = 7;
constexpr int kZoom = 3;
///@}

std::string layer_text(const json::Object& entry)
{
   return message(layer_of(entry));
}

} // namespace

OverridesPanel::OverridesPanel(World& world, WorldScripts& scripts, OverrideSelection& selection) :
   MapPanel(world), scripts_(scripts), selection_(selection)
{
}

void OverridesPanel::settle_set(const json::Object& data)
{
   if (!selection_.of(map_name(), data))
   {
      std::vector<std::string> known = names(data);
      selection_.map = map_name();
      selection_.set = known.empty() ? "" : known.front();
      ticked_.clear();
   }

   int layers = count_of(data.objects("layers"));
   selection_.layer = std::clamp(selection_.layer, 0, std::max(0, layers - 1));
}

void OverridesPanel::choose(const std::string& set)
{
   selection_.map = map_name();
   selection_.set = set;
   ticked_.clear();
   refresh();
}

Node OverridesPanel::view()
{
   settle_map();
   Document* shown = map();
   Node top = nodes::row({map_choice(), follow_check()});

   if (shown == nullptr)
   {
      return nodes::column({top, nodes::label("This world has no map to show.")});
   }

   const json::Object& data = shown->data();
   settle_set(data);
   return nodes::column({
      top,
      nodes::split(true, {list(data).with({.width = kListWidth}), form(data).with({.width = kFormWidth}),
                          preview().with({.fills = true})}).with({.fills = true}),
   }).with({.fills = true});
}

Node OverridesPanel::list(const json::Object& data)
{
   std::vector<ListEntry> entries = mapped(sets(data), [](const json::Object* set)
   {
      Persistence lasts = persistence(*set);
      std::string name = json::words(set->get("name"));
      std::string how = lasts.kind == kUntilLeft ? ""
         : message(" (", lasts.name.value_or("None"), lasts.value.is_null() ? "" : "=" + json::words(lasts.value), ")");
      return ListEntry{.id = name, .text = message(name, ": ", set->objects(override_edits::kCells).size(), " cell(s)",
                                                   how)};
   });
   bool has_set = !selection_.set.empty();
   return nodes::column({
      nodes::label("Sets (scripts: override apply NAME; and override clear NAME;)"),
      nodes::list(std::move(entries), selection_.set, [this](const std::string& set) { choose(set); })
         .with({.key = kSets, .fills = true}),
      nodes::row({
         nodes::button("Add...", [this] { add(); }).with({
            .tip = "A new set with the first cell of the map's first chunk; paint its cells with the Override sets "
                   "tool of the Map tab"}),
         nodes::button("Rename...", [this] { rename(); }).with({.tip = "Scripts that name it follow",
                                                                .enabled = has_set}),
         nodes::button("Remove", [this] { remove(); }).with({.tip = "Refused while scripts name it",
                                                             .enabled = has_set}),
      }),
   });
}

Node OverridesPanel::form(const json::Object& data)
{
   bool has_set = !selection_.set.empty();
   Persistence lasts = has_set ? persistence(find(data, selection_.set)) : Persistence();
   int layers = count_of(data.objects("layers"));
   std::vector<std::string> metatiles = {kNothing};
   append(metatiles, map_dictionary::names(data, [this](const std::string& tileset)
   {
      return world().metatile_names(tileset);
   }));

   return nodes::column({
      lasting(lasts),
      nodes::number(kLayer, selection_.layer, 0, std::max(0, layers - 1), [this](int64_t layer)
      {
         selection_.layer = static_cast<int>(layer);
         refresh();
      }),
      nodes::text_or_pick(kMetatile, selection_.metatile.value_or(kNothing), metatiles,
                          [this, metatiles](const std::string& name)
      {
         if (!contains(metatiles, name))
         {
            say(message("The map's dictionary has no metatile ", json::repr(name)));
         }
         else
         {
            selection_.metatile = name == kNothing ? std::nullopt : std::optional(name);
         }

         refresh();
      }),
      cell_table(data),
      nodes::row({
         nodes::button("Take out", [this] { take_out(); }).with({.tip = "Take the ticked cells out of the set",
                                                                 .enabled = has_set}),
         nodes::button("Repaint", [this] { repaint(); }).with({
            .tip = "The ticked cells show the paint metatile on the paint layer", .enabled = has_set}),
      }),
   });
}

Node OverridesPanel::lasting(const Persistence& lasts)
{
   const WorldScripts::Names& known = scripts_.names();
   bool has_set = !selection_.set.empty();
   bool is_variable = lasts.kind == kVariable;
   auto kind = std::ranges::find(kKinds, lasts.kind) - kKinds.begin();
   const int64_t* value = lasts.value.integer();

   return nodes::column({
      nodes::choice_at(kLasting, kind_words(), static_cast<int>(kind), [this, lasts](int chosen)
      {
         set_kind(lasts, kKinds.at(static_cast<size_t>(chosen)));
      }).with({.enabled = has_set}),
      nodes::text_or_pick(kName, lasts.name.value_or(""), is_variable ? known.variable_names() : known.flags,
                          [this, lasts](const std::string& name)
      {
         Persistence wanted = lasts;
         wanted.name = trimmed(name);
         set_lasting(wanted);
      }).with({.enabled = has_set && lasts.kind != kUntilLeft}),
      nodes::number("Value", value != nullptr ? *value : kUsualValue, INT16_MIN, INT16_MAX,
                    [this, lasts](int64_t number)
      {
         Persistence wanted = lasts;
         wanted.value = number;
         set_lasting(wanted);
      }).with({.enabled = is_variable}),
   });
}

Node OverridesPanel::cell_table(const json::Object& data)
{
   TableNode table;
   table.columns = {{.title = "", .width = kTickWidth}, {.title = "Cell", .width = kCellWidth},
                    {.title = "Layer", .width = kLayerWidth}, {.title = "Shows"}};

   if (!selection_.set.empty())
   {
      for (const json::Object* entry : cells(data, selection_.set))
      {
         std::optional<Cell> at = cell_of(*entry);
         bool is_ticked = ticked_.contains(count_of(table.rows));
         table.rows.push_back({{.text = "", .ticked = is_ticked}, {.text = at ? message(at->x, ",", at->y) : "?,?"},
                               {.text = layer_text(*entry)}, {.text = shown(*entry, kNothing)}});
      }
   }

   table.tick = [this](int row, int, bool is_on) { tick(row, is_on); };
   table.press = [this](int row, int) { tick(row, !ticked_.contains(row)); };
   return Node{std::move(table)}.with({.key = kCells, .fills = true});
}

Node OverridesPanel::preview()
{
   std::optional<PixelImage> image;
   std::vector<std::string> found;

   if (!selection_.set.empty())
   {
      image = override_edits::picture(world(), map_name(), selection_.set, is_applied_);
      found = problems(world(), scripts_, map_name());
   }

   return nodes::column({
      nodes::check(kApplied, is_applied_, [this](bool is_on)
      {
         is_applied_ = is_on;
         refresh();
      }),
      image ? std::optional(nodes::scroll(nodes::picture(std::move(*image), kZoom).with({.key = kPicture}))
                               .with({.fills = true}))
            : std::nullopt,
      problem_list(found, "No override problems."),
   });
}

// -- the sets ---------------------------------------------------------------------------------------------------------

void OverridesPanel::add()
{
   ask_text("Add override set", "Name (unique in the world)", "", [this](const std::string& name)
   {
      Document* document = map();

      if (document == nullptr || name.empty())
      {
         return;
      }

      std::vector<const json::Object*> chunks = map_cells::chunks(document->data());
      Cell chunk = chunks.empty() ? Cell() : map_cells::position(*chunks.front());
      Cell first = {chunk.x * kChunk, chunk.y * kChunk};
      bool is_done = change_map("Add override set", [&](json::Object&)
      {
         override_edits::add(world(), map_name(), name, first, selection_.layer, selection_.metatile);
      });

      if (is_done)
      {
         choose(name);
      }
   });
}

void OverridesPanel::rename()
{
   ask_text("Rename override set", "New name", selection_.set, [this, old = selection_.set](const std::string& name)
   {
      Document* document = map();
      std::vector<std::string> followed;

      if (document == nullptr || name.empty() || !edit("Rename override set", *document, [&]
      {
         followed = override_edits::rename(world(), scripts_, map_name(), old, name);
      }))
      {
         return;
      }

      choose(name);
      say(message("Override set ", old, " is ", name,
                  followed.empty() ? "" : "; changed lines in the scripts: " + join(followed, ", ")));
   });
}

void OverridesPanel::remove()
{
   std::string name = selection_.set;
   change_map("Remove override set", [&](json::Object&)
   {
      override_edits::remove(world(), scripts_, map_name(), name);
   });
}

void OverridesPanel::set_kind(const Persistence& lasts, const std::string& kind)
{
   if (kind == lasts.kind)
   {
      return;
   }

   // A flag's name is no variable's: the first one there is stands in until one is picked.
   const WorldScripts::Names& known = scripts_.names();
   std::vector<std::string> offered = kind == kFlag ? known.flags
                                      : kind == kVariable ? known.variable_names() : std::vector<std::string>();

   if (kind != kUntilLeft && offered.empty())
   {
      say(message("Override set persistence: the scripts have no ", kind == kFlag ? "flag" : "variable"));
      refresh();
      return;
   }

   Persistence wanted = {.kind = kind};

   if (!offered.empty())
   {
      wanted.name = offered.front();
   }

   if (kind == kVariable)
   {
      wanted.value = kUsualValue;
   }

   set_lasting(wanted);
}

void OverridesPanel::set_lasting(const Persistence& lasts)
{
   if (lasts.kind != kUntilLeft && lasts.name.value_or("").empty())
   {
      refresh();
      return;
   }

   change_map("Override set persistence",
              [&](json::Object& data) { set_persistence(data, selection_.set, lasts); });
}

// -- their cells ------------------------------------------------------------------------------------------------------

void OverridesPanel::tick(int row, bool is_on)
{
   if (is_on)
   {
      ticked_.insert(row);
   }
   else
   {
      ticked_.erase(row);
   }

   refresh();
}

std::vector<std::pair<Cell, int>> OverridesPanel::take_ticked(const std::string& action)
{
   Document* document = map();
   std::vector<std::pair<Cell, int>> chosen;

   if (document != nullptr && selection_.of(map_name(), document->data()))
   {
      std::vector<const json::Object*> all = cells(document->data(), selection_.set);

      for (int row : ticked_)
      {
         if (row < count_of(all))
         {
            const json::Object& entry = *at(all, row);
            chosen.emplace_back(cell_of(entry).value_or(Cell()), layer_of(entry));
         }
      }
   }

   if (chosen.empty())
   {
      say(action + ": no cell is ticked");
   }

   ticked_.clear();
   return chosen;
}

void OverridesPanel::take_out()
{
   std::vector<std::pair<Cell, int>> chosen = take_ticked("Take out");

   if (!chosen.empty())
   {
      change_map("Erase override cells", [&](json::Object& data)
      {
         for (const auto& [cell, layer] : chosen)
         {
            erase(data, selection_.set, {cell}, layer);
         }
      });
   }
}

void OverridesPanel::repaint()
{
   std::vector<std::pair<Cell, int>> chosen = take_ticked("Repaint");

   if (!chosen.empty())
   {
      change_map("Paint override cells", [&](json::Object& data)
      {
         for (const auto& [cell, layer] : chosen)
         {
            paint(data, selection_.set, {cell}, selection_.layer, selection_.metatile);

            if (layer != selection_.layer)
            {
               erase(data, selection_.set, {cell}, layer);
            }
         }
      });
   }
}

} // namespace jasper
