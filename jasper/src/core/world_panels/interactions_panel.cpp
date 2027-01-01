/// @file
/// See interactions_panel.h.
#include "world_panels/interactions_panel.h"

#include "json/json_text.h"
#include "text.h"
#include "world_edits/behavior_edits.h"
#include "world_edits/interaction_edits.h"
#include "world_edits/mode_edits.h"
#include "worlds/direction.h"

namespace jasper
{

namespace
{

/// The form's width in characters.
constexpr float kFormWidth = 52;
constexpr const char* kAny = "(any)";
constexpr const char* kNoFlag = "(none)";

/// A rule as a row of the table.
std::vector<TableNode::Cell> row_of(const json::Object& rule)
{
   auto named = [&](const char* key, const char* none)
   {
      return TableNode::Cell{rule.get(key).is_truthy() ? json::words(rule.get(key)) : none};
   };
   auto switched = [&](const char* key) { return TableNode::Cell{rule.get(key).is_truthy() ? "yes" : ""}; };

   return {{json::words(rule.get(interaction_edits::kBehavior))},
           named(interaction_edits::kFacing, kAny),
           named(interaction_edits::kVehicle, kAny),
           named(interaction_edits::kFlag, kNoFlag),
           switched(interaction_edits::kSameLevel),
           switched(interaction_edits::kAfterActions),
           {json::words(rule.get(interaction_edits::kScript))}};
}

} // namespace

InteractionsPanel::InteractionsPanel(World& world, WorldScripts& scripts)
   : WorldPanel(world),
     scripts_(scripts)
{
}

Node InteractionsPanel::view()
{
   int count = static_cast<int>(interaction_edits::rules(data()).size());
   selected_ = selected_ < count ? selected_ : -1;

   return nodes::split(true, {rules_view().with({.fills = true}),
                              nodes::scroll(form_view()).with({.width = kFormWidth})}).with({.fills = true});
}

Node InteractionsPanel::rules_view()
{
   TableNode table;
   table.columns = {{"Behavior"}, {"Facing"}, {"Mode"}, {"Flag"}, {"Same level"}, {"After actions"}, {"Script"}};
   table.selected = selected_;
   table.select = [this](int row) { pick(row); };

   for (const json::Value& entry : interaction_edits::rules(data()))
   {
      table.rows.push_back(row_of(entry.object() != nullptr ? *entry.object() : json::Object()));
   }

   bool has_one = selected_ >= 0;

   return nodes::column({
      nodes::label("Facing a cell when no object or sign answers: the first rule that holds runs its script. Rules are "
                   "tried top to bottom.", TextStyle::Muted),
      Node{std::move(table)}.with({.key = kRules, .fills = true}),
      nodes::row({
         nodes::button("Up", [this] { move(-1); }).with({.tip = "Try the chosen rule earlier", .enabled = has_one}),
         nodes::button("Down", [this] { move(1); }).with({.tip = "Try the chosen rule later", .enabled = has_one}),
         nodes::button("Remove", [this] { remove(); }).with({.enabled = has_one}),
      }),
   });
}

Node InteractionsPanel::choice(const std::string& label, const char* key, std::vector<std::string> options,
                               const std::string& none)
{
   std::string now = form_.text_or(key, "");

   if (!none.empty())
   {
      options.insert(options.begin(), none);
   }

   // A name that is gone stays pickable.
   if (!now.empty() && !contains(options, now))
   {
      options.push_back(now);
   }

   return nodes::choice(label, options, now.empty() ? none : now, [this, key, none](const std::string& picked)
   {
      form_.set(key, picked == none ? json::Value() : json::Value(picked));
      refresh();
   });
}

Node InteractionsPanel::check(const std::string& label, const char* key)
{
   return nodes::check(label, form_.get(key).is_truthy(), [this, key](bool is_on)
   {
      form_.set(key, is_on);
      refresh();
   });
}

Node InteractionsPanel::name_field(const std::string& label, const char* key, const std::vector<std::string>& names)
{
   return nodes::text_or_pick(label, form_.text_or(key, ""), names, [this, key](const std::string& text)
   {
      form_.set(key, trimmed(text));
      refresh();
   });
}

Node InteractionsPanel::form_view()
{
   const WorldScripts::Names& names = scripts_.names();
   std::vector<Node> checked;

   for (const std::string& line : interaction_edits::problems(data(), names))
   {
      checked.push_back(nodes::label(line, line.starts_with("error") ? TextStyle::Error : TextStyle::Warning));
   }

   if (checked.empty())
   {
      checked.push_back(nodes::label(message(interaction_edits::rules(data()).size(),
                                             " rule(s); the map compiler takes them."), TextStyle::Muted));
   }

   return nodes::column({
      choice("Behavior", interaction_edits::kBehavior, behavior_edits::names(data()), "")
         .with({.tip = "The behavior of the cell the player faces (the Behaviors tab)"}),
      name_field("Script", interaction_edits::kScript, names.scripts)
         .with({.tip = "A script, also one to be written later"}),
      choice("Facing", interaction_edits::kFacing, direction::names(), kAny),
      choice("Movement mode", interaction_edits::kVehicle, mode_edits::names(data()), kAny),
      name_field("Flag set", interaction_edits::kFlag, names.flags).with({.tip = "Empty: no flag is needed"}),
      check("The faced cell is on the player's level", interaction_edits::kSameLevel),
      check("Only after the field actions had nothing to do", interaction_edits::kAfterActions),
      nodes::row({
         nodes::button("Add", [this] { add(); })
            .with({.tip = "Add the form's rule after the chosen one (or last)"}),
         nodes::button("Apply", [this] { apply(); })
            .with({.tip = "Change the chosen rule to the form's", .enabled = selected_ >= 0}),
      }),
      nodes::column(std::move(checked)),
   });
}

// -- changing ---------------------------------------------------------------------------------------------------------

void InteractionsPanel::pick(int index)
{
   json::Array rules = interaction_edits::rules(data());
   bool is_there = index >= 0 && static_cast<size_t>(index) < rules.size();
   const json::Object* rule = is_there ? rules[static_cast<size_t>(index)].object() : nullptr;

   selected_ = index;
   form_ = rule != nullptr ? *rule : json::Object();
   refresh();
}

void InteractionsPanel::add()
{
   json::Object rule = form_;
   int count = static_cast<int>(interaction_edits::rules(data()).size());
   int place = selected_ >= 0 ? selected_ + 1 : count;

   if (rule.text(interaction_edits::kBehavior) == nullptr)
   {
      rule.set(interaction_edits::kBehavior, behavior_edits::names(data()).front());
   }

   if (change("Add interaction", [&](json::Object& data) { interaction_edits::add(data, rule, place); }))
   {
      pick(place);
   }
}

void InteractionsPanel::apply()
{
   change("Interaction", [&](json::Object& data) { interaction_edits::set(data, selected_, form_); });
}

void InteractionsPanel::remove()
{
   change("Remove interaction", [&](json::Object& data) { interaction_edits::remove(data, selected_); });
}

void InteractionsPanel::move(int delta)
{
   int place = selected_;
   change("Move interaction", [&](json::Object& data) { place = interaction_edits::move(data, selected_, delta); });
   selected_ = place;
   refresh();
}

} // namespace jasper
