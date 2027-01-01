/// @file
/// See plan_checks.h.
#include "assets/screens/plans/plan_checks.h"

#include <algorithm>
#include <map>
#include <optional>

#include "assets/boxes/box_settings.h"
#include "assets/screens/plans/plan_asset_checks.h"
#include "assets/screens/plans/plan_assets.h"
#include "assets/screens/plans/plan_fields.h"
#include "assets/screens/plans/plan_files.h"
#include "assets/screens/plans/plan_memory.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

/// The checks a plan passes on its own.
class PlanChecks
{
public:
   PlanChecks(const ScreenPlan& plan, std::optional<std::filesystem::path> manifest)
      : plan_(plan), manifest_(std::move(manifest))
   {
   }

   PlanProblems check()
   {
      const json::Value& name = plan_.data().get("name");

      if (!plan_fields::is_name(name))
      {
         error("plan", message("name ", json::repr(name), " is not snake_case"));
      }

      if (!plan_.given_mode())
      {
         error("plan", message("mode ", json::repr(plan_.data().get("mode")), ": 0-", ScreenPlan::kModes - 1));
         return std::move(found_);
      }

      check_fields();
      check_names(plan_fields::kWindows, plan_.windows());
      check_names(plan_fields::kSprites, plan_.sprites());
      check_layers();
      check_steps();

      for (const char* which : ScreenPlan::kTransitions)
      {
         attempt(message("transition ", which), [&] { PlanFade::of(plan_.transition(which)); });
      }

      check_exit();
      check_windows();
      return std::move(found_);
   }

private:
   void error(const std::string& where, const std::string& text)
   {
      found_.push_back({true, where, text});
   }

   void warn(const std::string& where, const std::string& text)
   {
      found_.push_back({false, where, text});
   }

   template <typename Check>
   bool attempt(const std::string& where, const Check& check)
   {
      try
      {
         check();
         return true;
      }
      catch (const DocumentError& e)
      {
         error(where, e.what());
         return false;
      }
   }

   void check_fields()
   {
      for (const char* section : plan_fields::kSections)
      {
         size_t i = 0;

         for (const json::Object* item : plan_.data().objects(section))
         {
            for (const auto& [key, value] : *item)
            {
               attempt(message(section, " ", i), [&, &name = key, &given = value]
                       { plan_fields::check(plan_.words(), section, name, given); });
            }

            i++;
         }
      }
   }

   template <typename Item>
   void check_names(const char* section, const std::vector<Item>& items)
   {
      std::map<std::string, size_t> seen;

      for (size_t i = 0; i < items.size(); i++)
      {
         auto [first, is_new] = seen.try_emplace(items[i].name, i);

         if (!is_new)
         {
            error(message(section, " ", i), message("the name ", json::repr(items[i].name), " is ", section, " ",
                                                    first->second, "'s too (the export names a constant after it)"));
         }
      }
   }

   void check_layers()
   {
      std::map<int, size_t> seen;
      std::vector<std::string> shown;
      std::ranges::transform(ScreenPlan::layers_of(plan_.mode()), std::back_inserter(shown),
                             [](int bg) { return message("BG", bg); });
      std::vector<PlanLayer> layers = plan_.layers();

      for (size_t i = 0; i < layers.size(); i++)
      {
         const PlanLayer& layer = layers[i];
         std::string where = message("layers ", i);

         if (!layer.is_later)
         {
            if (auto other = seen.find(layer.bg); other != seen.end())
            {
               error(where, message("BG", layer.bg, " is in the plan twice (layers ", other->second, " and ", i, ")"));
            }

            seen[layer.bg] = i;
         }

         if (!contains(shown, message("BG", layer.bg)))
         {
            error(where, message("mode ", plan_.mode(), " has no BG", layer.bg, " (it shows ", join(shown, ", "), ")"));
         }

         if (layer.is_affine && !layer.is_set_to_8bpp)
         {
            warn(where, message("BG", layer.bg, " is affine in mode ", plan_.mode(), ": its tiles are 8bpp (bpp8 on)"));
         }
      }
   }

   void check_windows()
   {
      std::vector<PlanWindow> windows = plan_.windows();

      for (size_t i = 0; i < windows.size(); i++)
      {
         if (int64_t tiles = windows[i].tiles(); tiles < 1 || tiles > box_limits::kMaxTiles)
         {
            error(message("windows ", i), message("it covers ", tiles, " cells; a window has at most ",
                                                  box_limits::kMaxTiles, " tiles (window::kMaxTiles)"));
         }
      }
   }

   void check_steps()
   {
      const PlanWords& words = plan_.words();
      std::optional<std::vector<std::string>> steps = plan_.steps();

      if (!steps)
      {
         error("steps", "steps is a list of words");
      }
      else if (steps->size() > static_cast<size_t>(words.max_steps) ||
               std::ranges::any_of(*steps, [&](const std::string& step) { return !words.steps.contains(step); }))
      {
         error("steps", message("steps are at most ", words.max_steps, " of ", join(words.steps.names(), ", ")));
      }
   }

   void check_exit()
   {
      const std::string where = "exit";

      if (plan_.data().contains(where) &&
          !attempt(where, [&] { PlanExit::check(plan_.data().get(where), plan_.words()); }))
      {
         return;
      }

      PlanExit exit = plan_.exit();
      int calls = 0;

      try
      {
         calls = plan_.out_calls();
      }
      catch (const DocumentError&)
      {
         // The transition's own problem says it.
      }

      if (exit.is_unfaded() && calls > 0)
      {
         warn(where, message(exit.call, "() never plays the out fade (", calls, " calls): the screen must fade itself "
                             "first (or set out to none, or leave with close())"));
      }

      if (exit.is_replacing() && exit.next.empty())
      {
         warn(where, message(exit.call, "() names no next screen"));
      }
      else if (exit.is_replacing() && manifest_ && !contains(plan_files::names(*manifest_), exit.next))
      {
         warn(where, message("next screen ", json::repr(exit.next), " is no plan beside the manifest"));
      }
   }

   const ScreenPlan& plan_;
   std::optional<std::filesystem::path> manifest_;
   PlanProblems found_;
};

PlanProblems errors_first(PlanProblems problems)
{
   std::ranges::stable_partition(problems, &PlanProblem::is_error);
   return problems;
}

} // namespace

std::string PlanProblem::text() const
{
   return jasper::message(is_error ? "error" : "warning", ": ", where, ": ", message);
}

namespace plan_checks
{

PlanProblems check(const ScreenPlan& plan)
{
   return errors_first(PlanChecks(plan, std::nullopt).check());
}

PlanProblems check(const ScreenPlan& plan, const Document& manifest, const AssetRules& rules, bool is_later)
{
   PlanProblems found = PlanChecks(plan, manifest.path()).check();

   if (plan.given_mode())
   {
      PlanAssets assets(manifest, rules);
      PlanMemory memory(plan, assets, is_later);
      std::ranges::move(plan_asset_checks::check(plan, assets, memory), std::back_inserter(found));
   }

   return errors_first(std::move(found));
}

} // namespace plan_checks

} // namespace jasper
