/// @file
/// The Formats panel: how many battlers stand where.
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/entry_part.h"
#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "battle_panels/stage_drawing.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/battle_entries.h"
#include "battles/structure/formats.h"
#include "battles/structure/record.h"
#include "collections.h"
#include "compilers/battles/turn_compiler.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

namespace turns = battles::turn_compiler;

constexpr int kXColumn = 2;
constexpr int kZoom = 2;

EntryActions format_actions()
{
   return {
      .names = formats::names,
      .add = [](BattleProject& battle, const std::string& name) { formats::add(battle, name); },
      .copy = [](BattleProject& battle, const std::string& name, const std::string& made)
      {
         formats::add(battle, made, name);
      },
      .rename = [](BattleProject& battle, const std::string& old, const std::string& name)
      {
         battle_entries::rename(battle, formats::kKey, old, name);
      },
      .remove = formats::remove,
      .move = [](BattleProject& battle, const std::string& name, int by)
      {
         battle_entries::move(battle, formats::kKey, name, by);
      },
   };
}

/// The side a position belongs to.
std::string side_of(const FormatRow& row, int64_t position)
{
   int side = place_of_first(row.sides, [&](const std::vector<int64_t>& one)
   {
      return place_of_first(one, [&](int64_t each) { return each == position; }) >= 0;
   });
   return side < 0 ? "?" : std::to_string(side);
}

class FormatsPanel : public BattlePanel
{
public:
   explicit FormatsPanel(BattlePage& page)
      : BattlePanel(page, "formats", "Formats"), formats_(*this, "format", format_actions())
   {
   }

   bool pick(const std::string& name) override
   {
      formats_.pick(name);
      refresh();
      return true;
   }

protected:
   Node build(BattleProject& battle) override
   {
      return nodes::column({
         fields::note(message("A format puts ", turns::kMinSides, "-", turns::kMaxSides, " sides on the field, at "
                              "most ", turns::kMaxPositions, " positions in all, numbered side by side. Each position "
                              "has a screen place; each side's presenters stand at its stand (default: its first "
                              "position).")),
         formats_.beside(battle, [&](const std::string& name) { return form(battle, name); }),
      }).with({.fills = true});
   }

private:
   Node form(const BattleProject& battle, const std::string& name)
   {
      std::vector<FormatRow> rows = formats::rows(battle);
      const FormatRow& row = at(rows, index_of(mapped(rows, &FormatRow::name), name));
      std::vector<std::string> owners;

      for (size_t i = 0; i < row.layout.size(); i++)
      {
         owners.push_back(side_of(row, static_cast<int64_t>(i)));
      }

      auto give = [this, name](const char* key)
      {
         return [this, name, key](const std::string& value) { set(name, key, value); };
      };
      return nodes::column({
         nodes::label(name, TextStyle::Heading),
         sides(name, mapped(row.sides, [](const std::vector<int64_t>& side) { return count_of(side); })),
         fields::row({
            fields::choice("Range", turns::format_ranges(), row.range, give(formats::kRange)),
            fields::choice("Target fainted", turns::on_target_fainted(), row.on_target_fainted,
                           give(formats::kFainted)),
            fields::optional_number("Most per " + word("party"), row.party_max,
                                    {.least = 1, .most = record::party_size(battle), .usual = "party size"},
                                    [this, name](const std::optional<int64_t>& value)
            {
               set(name, formats::kPartyMax, value ? json::Value(*value) : json::Value());
            }),
         }),
         nodes::row({
            nodes::column({nodes::label("Screen places"),
                           points(name, formats::kLayout, {{.title = "Position"}, {.title = "Side"}}, row.layout,
                                  owners)}),
            nodes::column({nodes::label(row.has_stands ? "Presenter stands" : "Presenter stands (engine default)",
                                        row.has_stands ? TextStyle::Normal : TextStyle::Muted),
                           points(name, formats::kStands, {{.title = "Side"}, {.title = ""}}, row.stands, {}),
                           nodes::button("At first positions", [this, name]
                           {
                              edit("Format stands", [&] { formats::clear_stands(project(), name); });
                           }).with({.tip = "Drop the format's own stands: each side stands at its first position",
                                    .enabled = row.has_stands})}),
         }),
         nodes::picture(stage_drawing::of(row.layout, row.stands), kZoom).with({.key = "stage"}),
         row.problem ? nodes::label(*row.problem, TextStyle::Error)
                     : fields::note(message(name, ": ", row.positions(), " positions")),
      });
   }

   Node sides(const std::string& name, const std::vector<int>& counts)
   {
      auto set_sides = [this, name](const std::vector<int>& wanted)
      {
         edit("Format sides", [&] { formats::set_sides(project(), name, wanted); });
      };
      std::vector<Node> parts = {
         nodes::number("Sides", count_of(counts), turns::kMinSides, turns::kMaxSides, [set_sides, counts](int64_t value)
         {
            std::vector<int> wanted = counts;
            wanted.resize(static_cast<size_t>(value), 1);
            set_sides(wanted);
         }),
         nodes::label("positions per side:"),
      };

      for (size_t i = 0; i < counts.size(); i++)
      {
         parts.push_back(nodes::number(message("Side ", i), counts[i], 1, turns::kMaxPositions,
                                       [set_sides, counts, i](int64_t value)
         {
            std::vector<int> wanted = counts;
            wanted[i] = static_cast<int>(value);
            set_sides(wanted);
         }));
      }

      return fields::row(parts);
   }

   Node points(const std::string& name, const std::string& what, Columns columns,
               const std::vector<ScreenPlace>& places, const std::vector<std::string>& owners)
   {
      columns.push_back({.title = "X", .is_text = true});
      columns.push_back({.title = "Y", .is_text = true});
      TableNode table = {};
      table.columns = std::move(columns);

      for (size_t i = 0; i < places.size(); i++)
      {
         table.rows.push_back({{std::to_string(i)}, {i < owners.size() ? owners[i] : ""},
                               {std::to_string(places[i].first)}, {std::to_string(places[i].second)}});
      }

      table.commit = [this, name, what, places](int row, int column, const std::string& text)
      {
         std::optional<int64_t> value = fields::typed(text);

         if (!value)
         {
            refuse("Screen coordinates are whole numbers.");
            return;
         }

         ScreenPlace place = at(places, row);
         (column == kXColumn ? place.first : place.second) = *value;
         edit("Format place", [&] { formats::set_place(project(), name, what, row, place); });
      };
      return Node{std::move(table)}.with({.key = what});
   }

   void set(const std::string& name, const std::string& key, const json::Value& value)
   {
      edit("Format " + key, [&] { formats::set(project(), name, key, value); });
   }

   EntryPart formats_;
};

} // namespace

std::unique_ptr<BattlePanel> formats_panel(BattlePage& page)
{
   return std::make_unique<FormatsPanel>(page);
}

} // namespace jasper::battle_edits::views
