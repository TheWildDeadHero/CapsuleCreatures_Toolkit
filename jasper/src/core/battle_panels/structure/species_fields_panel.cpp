/// @file
/// The Species fields panel: numbers every species has.
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/structure/named_list.h"
#include "battles/structure/species_fields.h"
#include "collections.h"
#include "compilers/battles/species_compiler.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr int64_t kNewWidth = 8;
constexpr const char* kNote =
   "Numeric data every species has (Content > Species gives each species' values; a species that gives none has the "
   "default). The generation list's derived expressions read a field as species.NAME. Type a name, width or default to "
   "change it. A field with named values takes one of these names.";

enum Column
{
   kNameColumn = 1,
   kWidthColumn,
   kDefaultColumn,
   kHighestColumn,
   kValuesColumn,
};

class SpeciesFieldsPanel : public BattlePanel
{
public:
   explicit SpeciesFieldsPanel(BattlePage& page)
      : BattlePanel(page, "species_fields", "Species fields"), table_(*this, "species fields")
   {
   }

protected:
   Node build(BattleProject& battle) override
   {
      std::vector<FieldInfo> rows = species_fields::all(battle);
      RowActions actions;
      actions.commit = [this, rows](int row, int column, const std::string& text)
      {
         change(at(rows, row), column, trimmed(text));
      };
      actions.add = [this]
      {
         ask_name("Add species field", "", [this](const std::string& name)
         {
            edit("Add species field", [&] { species_fields::add(project(), name, kNewWidth); });
         }, "Name (lower-case, such as gender_ratio)");
      };
      actions.remove = [this, rows](int row)
      {
         edit("Remove species field", [&] { species_fields::remove(project(), at(rows, row).name); });
      };
      actions.move = [this, rows](int row, int by)
      {
         edit("Move species field", [&] { species_fields::move(project(), at(rows, row).name, by); });
      };

      Rows cells;

      for (const FieldInfo& one : rows)
      {
         bool is_stated = one.is_usual_stated;
         cells.push_back({{std::to_string(cells.size())}, {one.name}, {fields::shown(one.width)},
                          styled(fields::shown(one.usual), is_stated ? TextStyle::Normal : TextStyle::Muted,
                                 is_stated ? "" : "Not stated: the engine's 0"),
                          {std::to_string(one.max())}, {join(one.values, ", ")},
                          {join(species_fields::users(battle, one.name), ", ")},
                          {join(species_fields::readers(battle, one.name), ", ")}});
      }

      namespace limits = battles::species_compiler;
      return fields::page({
         fields::note(kNote),
         fields::note(message(rows.size(), "/", limits::kMaxFields, " species fields (the engine's limit); each up to ",
                              limits::kMaxFieldBits, " bits; read as species.NAME")),
         table_.node({{.title = "#"}, {.title = "Name", .is_text = true},
                      {.title = "Width (bits)", .is_text = true, .tip = message("1-", limits::kMaxFieldBits, " bits")},
                      {.title = "Default", .is_text = true}, {.title = "Highest"},
                      {.title = "Named values", .is_text = true,
                       .tip = "names in order, with commas between; none: numbers"},
                      {.title = word("species", true) + " with their own"}, {.title = "Read by"}},
                     std::move(cells), actions),
      });
   }

private:
   void change(const FieldInfo& field, int column, const std::string& text)
   {
      std::optional<int64_t> number = fields::typed(text);

      switch (column)
      {
      case kNameColumn:
         edit("Rename species field", [&] { species_fields::rename(project(), field.name, text); });
         break;

      case kWidthColumn:
         if (number)
         {
            edit("Species field", [&] { species_fields::set_width(project(), field.name, *number); });
         }
         else
         {
            refuse("width: a whole number");
         }

         break;

      case kDefaultColumn:
         if (text.empty() || number || !field.values.empty())
         {
            json::Value value = text.empty() ? json::Value() : number ? json::Value(*number) : json::Value(text);
            edit("Species field", [&] { species_fields::set_default(project(), field.name, value); });
         }
         else
         {
            refuse("default: a whole number");
         }

         break;

      case kValuesColumn:
         change_values(field, asked::names(text));
         break;

      default:
         break;
      }
   }

   /// One changed name in its place renames the value; what names it follows.
   void change_values(const FieldInfo& field, const std::vector<std::string>& wanted)
   {
      std::vector<size_t> changed;

      for (size_t i = 0; wanted.size() == field.values.size() && i < wanted.size(); i++)
      {
         if (wanted[i] != field.values[i])
         {
            changed.push_back(i);
         }
      }

      if (changed.size() == 1 && !contains(field.values, wanted[changed.front()]))
      {
         edit("Rename value", [&]
         {
            species_fields::rename_value(project(), field.name, field.values[changed.front()],
                                         wanted[changed.front()]);
         });
      }
      else
      {
         edit("Species field values", [&] { species_fields::set_values(project(), field.name, wanted); });
      }
   }

   RowPart table_;
};

} // namespace

std::unique_ptr<BattlePanel> species_fields_panel(BattlePage& page)
{
   return std::make_unique<SpeciesFieldsPanel>(page);
}

} // namespace jasper::battle_edits::views
