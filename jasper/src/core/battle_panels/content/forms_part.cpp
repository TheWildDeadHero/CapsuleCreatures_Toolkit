/// @file
/// See forms_part.h.
#include "battle_panels/content/forms_part.h"

#include "battle_panels/content/transforms_part.h"
#include "battle_panels/fields.h"
#include "battles/structure/named_list.h"
#include "collections.h"
#include "compilers/battles/growth_compiler.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kTypes = "types";
constexpr const char* kBase = "base";
constexpr const char* kFront = "front";

/// The condition of the rule back to a species' own form at first: it always holds.
constexpr const char* kAlways = "1";

} // namespace

FormsPart::FormsPart(BattlePanel& panel) : panel_(panel), rows_(panel, "forms")
{
}

Node FormsPart::node(const BattleProject& battle, const std::string& species)
{
   std::vector<FormRow> forms = growth_edits::forms(battle, species);
   RowActions actions;
   actions.add = [this, species]
   {
      panel_.ask_name("Add form", "", [this, species](const std::string& name)
      {
         bool is_base = lowered(name) == battles::GrowthCompiler::kBaseForm;
         panel_.edit("Add form", [&]
         {
            growth_edits::add_form(panel_.project(), species, {.name = name, .when = is_base ? kAlways : ""});
         });
      }, "Name (base: the rule back to the species' own form)");
   };
   actions.remove = [this, species, forms](int row) { remove(species, at(forms, row).name); };
   actions.more = [this, species, forms](std::optional<int> row) -> std::vector<Node>
   {
      std::string name = row ? at(forms, *row).name : "";
      return {nodes::button("Rename", [this, species, name] { rename(species, name); })
                 .with({.key = "rename form", .enabled = row.has_value()})};
   };

   Node table = rows_.node(
      {{.title = "Form"}, {.title = "Name"}, {.title = "Overrides"}, {.title = "When"}, {.title = "On"}},
      mapped(forms, [](const FormRow& one)
      {
         return Cells{{std::to_string(one.form)}, {one.name},
                      {one.overrides.empty() ? "-" : join(one.overrides, ", ")},
                      {one.when.value_or("(effect logic)")}, {one.on ? join(*one.on, ", ") : "(auto)"}};
      }), actions);
   std::optional<int> now = rows_.picked(count_of(forms));
   return nodes::column({table, now ? std::optional(form(battle, species, at(forms, *now))) : std::nullopt});
}

void FormsPart::remove(const std::string& species, const std::string& name) const
{
   constexpr const char* kTitle = "Remove form";
   std::optional<std::string> question = growth_edits::removal_warning(panel_.project(), species, name);

   if (question)
   {
      question = message(*question, "\n\nRemove it anyway?");
   }

   panel_.ask_first(kTitle, question, "Remove", [this, species, name]
   {
      panel_.edit(kTitle, [&] { growth_edits::remove_form(panel_.project(), species, name); });
   });
}

void FormsPart::rename(const std::string& species, const std::string& old) const
{
   panel_.ask_name("Rename form", old, [this, species, old](const std::string& name)
   {
      panel_.edit("Rename form", [&] { growth_edits::rename_form(panel_.project(), species, old, name); });
   });
}

Node FormsPart::form(const BattleProject& battle, const std::string& species, const FormRow& row) const
{
   const json::Object& one = growth_edits::form(battle, species, row.name);
   auto put = [this, species, name = row.name](const std::string& field, const json::Value& value)
   {
      panel_.edit("Set form", [&] { growth_edits::set_form(panel_.project(), species, name, field, value); });
   };
   std::optional<Node> changes;

   if (!row.is_base)
   {
      const json::Array* base = one.array(kBase);
      std::vector<std::string> stats = base != nullptr ? mapped(*base, fields::shown) : std::vector<std::string>{};
      changes = fields::row({
         fields::names("Types (empty: the species')", one.texts(kTypes), [put](const std::vector<std::string>& names)
         {
            put(kTypes, names.empty() ? json::Value() : json::Value(json::Array::of(names)));
         }),
         fields::names("Base stats, one per stat (empty: the species')", stats,
                       [this, put](const std::vector<std::string>& texts)
         {
            json::Array values;

            for (const std::string& text : texts)
            {
               std::optional<int64_t> value = fields::typed(text);

               if (!value)
               {
                  panel_.report("base: whole numbers, comma separated");
                  return;
               }

               values.add(*value);
            }

            put(kBase, values.empty() ? json::Value() : json::Value(values));
         }),
         fields::text("Front sprite (empty: the species')", one.get(kFront),
                      [put](const std::optional<std::string>& sprite)
         {
            put(kFront, sprite ? json::Value(trimmed(*sprite)) : json::Value());
         }),
      });
   }

   return fields::group(row.name, {
      changes,
      fields::expression("When (empty: only effect logic `form WHO NAME` chooses it)",
                         row.when ? json::Value(*row.when) : json::Value(), [put](const std::string& text)
      {
         put(growth_edits::kWhen, text.empty() ? json::Value() : json::Value(text));
      }),
      row.when ? std::optional(trigger_checks(row.on, [put](const json::Value& wanted)
      {
         put(growth_edits::kOn, wanted);
      })) : std::nullopt,
      fields::note(message("Effect logic naming it: ", or_none(growth_edits::form_users(battle, row.name)))),
   });
}

} // namespace jasper::battle_edits::views
