/// @file
/// The Field effects panel: what runs for some steps or minutes.
#include <memory>
#include <string>
#include <vector>

#include "battle_panels/entry_part.h"
#include "battle_panels/fields.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/structure/field_effects.h"
#include "battles/structure/named_list.h"
#include "collections.h"
#include "compilers/battles/field_compiler.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kSet = "Set field effect";
constexpr const char* kNote =
   "A field effect runs for a number of steps or minutes after an item's use_field logic or a script says "
   "`field_effect start NAME N;`. Effect logic reads it (field.effect_active(NAME), e.g. in an encounter hook); its "
   "message shows when it ends. The script compiler keeps what it has left in a permanent script variable, so the save "
   "image holds it (record the save shapes when the list changes: script save-shapes).";

EntryActions effect_actions()
{
   return {
      .names = [](const BattleProject& battle) { return field_effects::list().names(battle); },
      .add = [](BattleProject& battle, const std::string& name) { field_effects::add(battle, name); },
      .rename = [](BattleProject& battle, const std::string& old, const std::string& name)
      {
         field_effects::rename(battle, old, name);
      },
      .remove = field_effects::remove,
      .move = [](BattleProject& battle, const std::string& name, int by)
      {
         field_effects::list().move(battle, name, by);
      },
   };
}

class FieldEffectsPanel : public BattlePanel
{
public:
   explicit FieldEffectsPanel(BattlePage& page)
      : BattlePanel(page, "field_effects", "Field effects"), effects_(*this, "field effect", effect_actions())
   {
   }

   bool pick(const std::string& name) override
   {
      effects_.pick(name);
      refresh();
      return true;
   }

protected:
   Node build(BattleProject& battle) override
   {
      return nodes::column({fields::note(kNote), effects_.beside(battle, [&](const std::string& name)
      {
         return form(battle, name);
      })}).with({.fills = true});
   }

private:
   Node form(const BattleProject& battle, const std::string& name)
   {
      std::vector<FieldEffectRow> rows = field_effects::rows(battle);
      const FieldEffectRow& row = at(rows, index_of(mapped(rows, &FieldEffectRow::name), name));
      auto give = [this, name](auto setter)
      {
         return [this, name, setter](const auto& value) { edit(kSet, [&] { setter(project(), name, value); }); };
      };
      return nodes::column({
         nodes::label(name, TextStyle::Heading),
         nodes::text("Label", row.label, [this, name](const std::string& text)
         {
            edit(kSet, [&]
            {
               field_effects::list().set_label(project(), name, trimmed(text), battles::field_compiler::kMaxLabel);
            });
         }),
         fields::row({
            fields::choice("Counts", battles::field_compiler::units(), row.unit, give(field_effects::set_unit)),
            fields::choice("Started again", battles::field_compiler::stacks(), row.stack,
                           give(field_effects::set_stack)),
         }),
         nodes::text("When it ends", row.expiry, give(field_effects::set_expiry)).with({.tip = "Empty: no message"}),
         nodes::check("Survives a save (off: a loaded save starts without it)", row.persists,
                      give(field_effects::set_persists)),
         nodes::label(message("Script names: variable ", row.variable,
                              row.end_script.empty() ? "" : ", expiry script " + row.end_script)),
         fields::note(message(name, " is used by: ", row.users.empty() ? "nothing" : join(row.users, ", "))),
      });
   }

   EntryPart effects_;
};

} // namespace

std::unique_ptr<BattlePanel> field_effects_panel(BattlePage& page)
{
   return std::make_unique<FieldEffectsPanel>(page);
}

} // namespace jasper::battle_edits::views
