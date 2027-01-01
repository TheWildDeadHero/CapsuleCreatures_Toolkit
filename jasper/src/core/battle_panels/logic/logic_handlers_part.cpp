/// @file
/// See logic_handlers_part.h.
#include "battle_panels/logic/logic_handlers_part.h"

#include <algorithm>
#include <utility>
#include <vector>

#include "battle_panels/fields.h"
#include "battle_panels/logic/effects_panel.h"
#include "battles/logic/logic_catalog.h"
#include "battles/logic/logic_check.h"
#include "battles/logic/logic_owners.h"
#include "collections.h"
#include "compilers/effects/effect_formatter.h"
#include "compilers/effects/effect_hooks.h"
#include "compilers/effects/effect_limits.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kPoint = "point";
constexpr const char* kPhase = "phase";
constexpr const char* kOn = "on";
constexpr const char* kNoBudget = "stack: -\nevents: -";
constexpr const char* kRepeatsTip =
   "switch_in: also runs once per foe on the field; try_switch: runs when a foe of the holder switches out or runs (a "
   "foe's trap), not for the holder's own";

/// The handlers of a tree that is changed.
json::Object& handler_at(json::Object& tree, int place)
{
   return *tree.edit_array(kHandlers)->edit(static_cast<size_t>(place)).edit_object();
}

} // namespace

LogicHandlersPart::LogicHandlersPart(EffectsPanel& panel) : panel_(panel)
{
}

void LogicHandlersPart::follow()
{
   const json::Object* handler = panel_.handler_node();

   if (handler == nullptr)
   {
      return;
   }

   for (const std::string& member : logic_owners::members())
   {
      if (handler->contains(member))
      {
         const bool* repeats = handler->get(effects::hooks::kPerFoe).flag();
         moment_ = Moment{member, handler->text_or(member, ""), ""};
         repeats_ = repeats != nullptr && *repeats;
         return;
      }
   }
}

Node LogicHandlersPart::node(const BattleProject& battle)
{
   auto button = [this](const std::string& label, const std::string& tip, std::function<void()> click)
   {
      return nodes::button(label, std::move(click)).with({.key = "handler " + label, .tip = tip,
                                                          .enabled = panel_.is_editable() && panel_.handler()});
   };
   return nodes::column({
      nodes::label("Handlers", TextStyle::Heading),
      handler_list(),
      nodes::row({button("Up", "Run it earlier", [this] { move(-1); }),
                  button("Down", "Run it later", [this] { move(1); }),
                  button("Remove", "Remove the selected handler", [this] { remove(); })}),
      moments(battle),
      nodes::group("Budget of the handler", budget(battle)),
   });
}

Node LogicHandlersPart::handler_list()
{
   std::vector<ListEntry> entries;
   int place = 0;

   for (const json::Object* one : panel_.tree() != nullptr ? panel_.tree()->objects(kHandlers)
                                                           : std::vector<const json::Object*>())
   {
      if (!is_comment(*one))
      {
         entries.push_back({.id = NodePath{kHandlers, place}.text(), .text = effects::handler_head(*one)});
      }

      place++;
   }

   std::optional<int> now = panel_.handler();
   return nodes::list(std::move(entries), now ? NodePath{kHandlers, *now}.text() : "", [this](const std::string& id)
   {
      panel_.select(NodePath::of(id));
   }).with({.key = kHandlers, .fills = true});
}

Node LogicHandlersPart::moments(const BattleProject& battle)
{
   std::vector<Moment> all;
   bool can_repeat = false;

   if (panel_.owner())
   {
      for (const HookChoice& one : logic_catalog::hooks(panel_.owner()->first))
      {
         all.push_back({one.is_phase() ? kPhase : kOn, one.hook->name, one.text()});
      }

      for (const PointChoice& one : logic_catalog::points(battle))
      {
         all.push_back({kPoint, one.name, one.text()});
      }
   }

   int at = place_of_first(all, [this](const Moment& one)
   {
      return moment_ && one.member == moment_->member && one.name == moment_->name;
   });

   if (!all.empty())
   {
      at = std::max(at, 0);
      moment_ = jasper::at(all, at);
      can_repeat = contains(effects::hooks::per_foe_hooks(), moment_->name);
   }

   std::vector<std::string> names = mapped(all, [](const Moment& one)
   {
      return one.member == kPhase ? one.name : one.member + " " + one.name;
   });
   return fields::group("Hook / point", {
      nodes::choice_at("", names, at, [this, all](int chosen)
      {
         moment_ = jasper::at(all, chosen);
         panel_.refresh();
      }).with({.key = "hook", .tip = "The hook, move phase or ruleset point the handler runs on"}),
      all.empty() ? std::nullopt : std::optional(nodes::label(moment_->text)),
      nodes::check("per_foe (for each foe)", can_repeat && repeats_, [this](bool is_on) { set_repeats(is_on); })
         .with({.tip = kRepeatsTip, .enabled = panel_.is_editable() && can_repeat}),
      nodes::row({
         nodes::button("Add handler", [this] { add(); })
            .with({.tip = "Add a handler on the hook, phase or point picked above",
                   .enabled = panel_.is_editable() && !all.empty()}),
         nodes::button("Set hook", [this] { set_hook(); })
            .with({.tip = "Move the selected handler to the hook, phase or point picked above",
                   .enabled = panel_.is_editable() && panel_.handler() && !all.empty()}),
      }),
   });
}

void LogicHandlersPart::add()
{
   json::Object handler;
   handler.set(moment_->member, moment_->name);
   handler.set(kBody, json::Array());

   if (repeats_ && contains(effects::hooks::per_foe_hooks(), moment_->name))
   {
      handler.set(effects::hooks::kPerFoe, true);
   }

   panel_.change("Add handler", [&](json::Object& tree)
   {
      json::Array& all = tree.array_or_new(kHandlers);
      all.add(handler);
      return NodePath{kHandlers, count_of(all) - 1};
   });
}

void LogicHandlersPart::set_hook()
{
   Moment moment = *moment_;
   change("Set hook", [&](json::Object& handler)
   {
      for (const std::string& member : logic_owners::members())
      {
         handler.remove(member);
      }

      handler.remove(effects::hooks::kPerFoe);
      handler.set(moment.member, moment.name);
   });
}

void LogicHandlersPart::set_repeats(bool is_on)
{
   repeats_ = is_on;
   const json::Object* handler = panel_.handler_node();

   if (!moment_ || handler == nullptr || !handler->get(moment_->member).is(moment_->name))
   {
      panel_.refresh();
      return;
   }

   change(effects::hooks::kPerFoe, [is_on](json::Object& changed)
   {
      changed.remove(effects::hooks::kPerFoe);

      if (is_on)
      {
         changed.set(effects::hooks::kPerFoe, true);
      }
   });
}

void LogicHandlersPart::change(const std::string& label, const std::function<void(json::Object& handler)>& change)
{
   if (std::optional<int> at = panel_.handler())
   {
      panel_.change(label, [&](json::Object& tree)
      {
         change(handler_at(tree, *at));
         return NodePath{kHandlers, *at};
      });
   }
}

void LogicHandlersPart::remove()
{
   if (std::optional<int> at = panel_.handler())
   {
      panel_.change("Remove handler", [&](json::Object& tree)
      {
         tree.edit_array(kHandlers)->remove_at(static_cast<size_t>(*at));
         return NodePath{kHandlers, 0};
      });
   }
}

void LogicHandlersPart::move(int by)
{
   std::optional<int> at = panel_.handler();
   int count = at ? count_of(*panel_.tree()->array(kHandlers)) : 0;

   if (!at || *at + by < 0 || *at + by >= count)
   {
      return;
   }

   panel_.change("Move handler", [&](json::Object& tree)
   {
      json::Array& all = *tree.edit_array(kHandlers);
      std::swap(all.edit(static_cast<size_t>(*at)), all.edit(static_cast<size_t>(*at + by)));
      return NodePath{kHandlers, *at + by};
   });
}

Node LogicHandlersPart::budget(const BattleProject& battle) const
{
   std::optional<int> at = panel_.handler();

   if (!panel_.is_editable() || !at)
   {
      return fields::note(kNoBudget);
   }

   std::optional<std::vector<HandlerBudget>> budgets = logic_check::budgets(battle, panel_.owner_id());

   if (!budgets)
   {
      return fields::note("Fix the logic's errors to see its budget.");
   }

   auto found = std::ranges::find(*budgets, *at, &HandlerBudget::index);

   if (found == budgets->end())
   {
      return fields::note(kNoBudget);
   }

   const json::Object* handler = panel_.handler_node();
   const effects::HookSpec* hook = effects::hooks::find(handler->text_or(kOn, handler->text_or(kPhase, "")));
   std::string engine = hook != nullptr && !hook->draws.empty() ? "; the engine: " + hook->draws : "";
   std::vector<std::string> lines = {
      message("stack ", found->stack, " / ", effects::kStack),
      message("events ", found->events, " / ", found->events_limit),
      (found->draws ? "may draw random numbers" : "draws nothing itself") + engine,
      message(found->yields ? "events per step (it may yield)" : "events per run (no yield)",
              found->asks ? ", asks" : ""),
      message("locals ", found->locals, " / ", effects::kLocals),
   };
   return nodes::label(join(lines, "\n")).with({.key = "budget"});
}

} // namespace jasper::battle_edits::views
