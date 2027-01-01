/// @file
/// See build_settings_panel.h.
#include "project_panels/build_settings_panel.h"

#include <algorithm>
#include <optional>

#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

/// Widths in characters: of a setting's name, its value and a choice of wait states.
constexpr float kNameWidth = 26;
constexpr float kValueWidth = 18;
constexpr float kWaitWidth = 44;

/// The powers of two in a setting's range, as texts.
std::vector<std::string> powers(const BuildSetting& setting)
{
   std::vector<std::string> found;

   for (int64_t value = 1; value <= setting.highest; value <<= 1)
   {
      if (value >= setting.lowest)
      {
         found.push_back(std::to_string(value));
      }
   }

   return found;
}

} // namespace

Node BuildSettingsPanel::view()
{
   std::vector<Node> items = {
      nodes::label("Runtime build settings", TextStyle::Heading),
      nodes::label("Unchecked settings use the engine's default. A CMake cache variable of the same name (for example "
                   "CAPSULE_VRAM_BUDGET_CYCLES) overrides every game's value.", TextStyle::Muted),
   };

   try
   {
      for (const project_build::Row& row : project_build::rows(project()))
      {
         std::string key = row.setting->key;
         std::string standard = row.setting->shown(row.setting->standard);

         items.push_back(nodes::row({
            nodes::check(key, row.is_given, [this, key](bool is_own) { use(key, is_own); })
               .with({.key = "use " + key,
                      .tip = message("Set ", key, " for this game (unchecked: engine default ", standard, ")"),
                      .width = kNameWidth}),
            field(row),
            nodes::label(message(row.setting->help, ". Default ", standard, ".")).with({.fills = true}),
         }));

         if (row.error)
         {
            items.push_back(nodes::label(*row.error, TextStyle::Error));
         }
      }

      items.push_back(wait_states(project_build::row(project(), build_settings::kWaitStates)));

      for (const project_build::Problem& problem : project_build::problems(project()))
      {
         items.push_back(nodes::label(message(problem.is_error ? "error: " : "warning: ", problem.text),
                                      problem.is_error ? TextStyle::Error : TextStyle::Warning));
      }
   }
   catch (const DocumentError& e)
   {
      items.push_back(nodes::label(message("error: ", e.what()), TextStyle::Error));
   }

   return nodes::scroll(nodes::column(std::move(items))).with({.fills = true});
}

Node BuildSettingsPanel::field(const project_build::Row& row)
{
   const BuildSetting& setting = *row.setting;
   std::string key = setting.key;
   std::optional<Node> node;

   if (setting.is_hex)
   {
      node = nodes::text("", setting.shown(row.value), [this, key](const std::string& text) { set(key, text); });
   }
   else if (setting.is_power_of_two)
   {
      node = nodes::choice("", powers(setting), std::to_string(row.value),
                           [this, key](const std::string& text) { set(key, text); });
   }
   else
   {
      node = nodes::number("", row.value, setting.lowest, setting.highest,
                           [this, key](int64_t number) { set(key, number); });
   }

   return node->with({.key = key, .enabled = row.is_given, .width = kValueWidth});
}

Node BuildSettingsPanel::wait_states(const project_build::Row& row)
{
   std::vector<Node> fields;

   for (const WaitField& field : build_settings::wait_fields())
   {
      std::vector<std::string> choices;

      for (std::string_view choice : field.choices)
      {
         choices.push_back(field.is_cycles ? message(choice, choice == "1" ? " cycle" : " cycles") : to_text(choice));
      }

      ChoiceNode node = {field.label, choices, static_cast<int>(build_settings::wait_choice(field, row.value)), {}};
      node.select = [this, &field](int choice)
      {
         int64_t value = project_build::row(project(), build_settings::kWaitStates).value;
         set(build_settings::kWaitStates,
             build_settings::with_wait_choice(field, value, static_cast<size_t>(choice)));
      };
      fields.push_back(Node{std::move(node)}.with({.key = field.name, .enabled = row.is_given, .width = kWaitWidth}));
   }

   return nodes::group("WAITCNT fields (GBA)", nodes::column(std::move(fields)));
}

void BuildSettingsPanel::set(const std::string& key, const json::Value& value)
{
   project_build::Row row = project_build::row(project(), key);
   std::string typed = value.text() != nullptr ? trimmed(*value.text()) : json::format_flat(value);
   bool is_same = typed == row.setting->shown(row.value) || typed == std::to_string(row.value);

   // A wrong value in the manifest shows as the default, which can be set.
   if (!is_same || row.error)
   {
      attempt("Set " + key, [&] { project_build::set(project(), key, value); });
   }
}

void BuildSettingsPanel::use(const std::string& key, bool is_own)
{
   if (is_own)
   {
      auto known = remembered_.find(key);
      int64_t value = known != remembered_.end() ? known->second : project_build::row(project(), key).value;
      attempt("Set " + key, [&] { project_build::set(project(), key, value); });
   }
   else
   {
      remembered_[key] = project_build::row(project(), key).value;
      attempt("Use the default " + key, [&] { project_build::clear(project(), key); });
   }
}

} // namespace jasper
