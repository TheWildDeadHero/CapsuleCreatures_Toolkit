/// @file
/// See plan_edits.h.
#include "assets/screens/plans/plan_edits.h"

#include <algorithm>
#include <set>

#include "assets/screens/plans/plan_exit.h"
#include "assets/screens/plans/plan_fields.h"
#include "assets/screens/plans/plan_limits.h"
#include "assets/screens/plans/screen_plan.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr const char* kFadeStyle = "fade_style";
constexpr const char* kTransitions = "transitions";
constexpr const char* kExit = "exit";

bool is_given(const PlanEdits::Fields& fields, std::string_view key)
{
   return std::ranges::any_of(fields, [&](const auto& field) { return field.first == key; });
}

} // namespace

namespace plan_edits
{

void check_name(const json::Value& name)
{
   if (!plan_fields::is_name(name))
   {
      throw DocumentError(message("a plan's name is snake_case (letters, digits, _), got ", json::repr(name)));
   }
}

json::Object default_transitions()
{
   PlanWords words;
   ScreenPlan none({}, words);
   json::Object made;

   for (const char* which : ScreenPlan::kTransitions)
   {
      made.set(which, none.transition(which));
   }

   return made;
}

} // namespace plan_edits

PlanEdits::PlanEdits(Document& plan, const PlanWords& words) : plan_(plan), words_(words)
{
}

void PlanEdits::set_name(const std::string& name)
{
   plan_edits::check_name(name);
   plan_.edit_data().set("name", name);
}

void PlanEdits::set_mode(int mode)
{
   if (mode < 0 || mode >= ScreenPlan::kModes)
   {
      throw DocumentError(message("mode is 0-", ScreenPlan::kModes - 1));
   }

   plan_.edit_data().set("mode", mode);
}

int PlanEdits::add_item(const std::string& section, Fields fields)
{
   items_of(section);
   ScreenPlan plan(plan_.data(), words_);

   if (section == plan_fields::kLayers && !is_given(fields, "bg"))
   {
      std::set<int> taken;

      for (const PlanLayer& layer : plan.layers())
      {
         if (!layer.is_later)
         {
            taken.insert(layer.bg);
         }
      }

      int bg = 0;

      while (bg < plan_limits::kLayers && taken.contains(bg))
      {
         bg++;
      }

      bg %= plan_limits::kLayers;
      fields.emplace_back("bg", bg);

      if (!is_given(fields, "screen_block"))
      {
         fields.emplace_back("screen_block", plan_limits::kScreenBlocks - 1 - bg);
      }
   }

   if (section == plan_fields::kSheets && !is_given(fields, "tag"))
   {
      int highest = 0;
      std::ranges::for_each(plan.sheets(), [&](const PlanSheet& sheet) { highest = std::max(highest, sheet.tag); });
      fields.emplace_back("tag", highest + 1);
   }

   json::Object item = plan_fields::new_item(words_, section, fields);
   json::Array& items = items_of(section);
   items.add(std::move(item));
   return static_cast<int>(items.size()) - 1;
}

void PlanEdits::set_item(const std::string& section, int index, const std::string& key, const json::Value& value)
{
   json::Array& items = items_of(section);

   if (index < 0 || index >= static_cast<int>(items.size()))
   {
      throw DocumentError(message(section, " has no item ", index, " (it has ", items.size(), ")"));
   }

   if (json::Object* item = items.edit(static_cast<size_t>(index)).edit_object())
   {
      item->set(key, plan_fields::check(words_, section, key, value));
   }
}

void PlanEdits::remove_item(const std::string& section, int index)
{
   json::Array& items = items_of(section);

   if (index < 0 || index >= static_cast<int>(items.size()))
   {
      throw DocumentError(message(section, " has no item ", index));
   }

   items.remove_at(static_cast<size_t>(index));
}

int PlanEdits::move_item(const std::string& section, int index, int by)
{
   json::Array& items = items_of(section);
   auto count = static_cast<int>(items.size());
   int to = index + by;

   if (index < 0 || index >= count || to < 0 || to >= count)
   {
      return index;
   }

   std::swap(items.edit(static_cast<size_t>(index)), items.edit(static_cast<size_t>(to)));
   return to;
}

void PlanEdits::set_steps(const std::vector<std::string>& steps)
{
   std::vector<std::string> unknown = steps;
   std::erase_if(unknown, [this](const std::string& step) { return words_.steps.contains(step); });

   if (!unknown.empty())
   {
      throw DocumentError(message("unknown steps ", join(unknown, ", "), " (known: ", join(words_.steps.names(), ", "),
                                  ")"));
   }

   if (steps.size() > static_cast<size_t>(words_.max_steps))
   {
      throw DocumentError(message(steps.size(), " steps; a screen's frame has at most ", words_.max_steps));
   }

   plan_.edit_data().set("steps", json::Array::of(steps));
}

void PlanEdits::set_transition(const std::string& which, const json::Value& value)
{
   if (std::ranges::find(ScreenPlan::kTransitions, which) == ScreenPlan::kTransitions.end())
   {
      throw DocumentError(message("transitions are ", join({ScreenPlan::kTransitions.begin(),
                                                            ScreenPlan::kTransitions.end()}, ", ")));
   }

   PlanFade::of(value);

   if (!plan_.data().contains(kTransitions))
   {
      plan_.edit_data().set(kTransitions, plan_edits::default_transitions());
   }

   plan_.edit_data().child_or_new(kTransitions).set(which, value);
}

void PlanEdits::set_fade_style(const std::optional<FadeStyle>& style)
{
   const FadeStyle& known = words_.handheld;
   FadeStyle given = style.value_or(known);

   if (style)
   {
      for (auto [key, number] : {std::pair("step", given.step), std::pair("finish_calls", given.finish_calls)})
      {
         if (number < 0 || number > PlanFade::kFull)
         {
            throw DocumentError(message(key, ": 0-", PlanFade::kFull));
         }
      }

      if (!words_.roundings.contains(given.rounding))
      {
         throw DocumentError(message("alternate is true / false; rounding ", join(words_.roundings.names(), " or ")));
      }
   }

   json::Object changed;
   auto keep = [&](const char* key, const auto& value, const auto& usual)
   {
      if (value != usual)
      {
         changed.set(key, value);
      }
   };
   keep("step", given.step, known.step);
   keep("finish_calls", given.finish_calls, known.finish_calls);
   keep("alternate", given.is_alternating, known.is_alternating);
   keep("rounding", given.rounding, known.rounding);
   plan_.edit_data().remove(kFadeStyle);

   if (!changed.empty())
   {
      plan_.edit_data().set(kFadeStyle, changed);
   }
}

void PlanEdits::set_exit(const std::string& call, const std::string& next)
{
   json::Object given = {{"call", call}};

   if (PlanExit{call, next}.is_replacing() && !next.empty())
   {
      given.set("next", next);
   }

   PlanExit::check(given, words_);

   if (call == PlanExit::kClose)
   {
      plan_.edit_data().remove(kExit);
   }
   else
   {
      plan_.edit_data().set(kExit, given);
   }
}

json::Array& PlanEdits::items_of(const std::string& section)
{
   if (std::ranges::find(plan_fields::kSections, section) == plan_fields::kSections.end())
   {
      throw DocumentError(message("no section ", json::repr(section), " (known: ",
                                  join({plan_fields::kSections.begin(), plan_fields::kSections.end()}, ", "), ")"));
   }

   if (plan_.data().contains(section) && plan_.data().array(section) == nullptr)
   {
      throw DocumentError(message(section, " is not a list; fix the file by hand"));
   }

   return plan_.edit_data().array_or_new(section);
}

} // namespace jasper
