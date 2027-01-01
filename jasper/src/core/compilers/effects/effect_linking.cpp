/// @file
/// See effect_compiler.h. Here: what the programs need together, and the point handlers.
#include <algorithm>

#include "collections.h"
#include "compilers/effects/effect_compiler.h"
#include "compilers/effects/effect_limits.h"
#include "compilers/effects/pure_builder.h"
#include "text.h"

namespace jasper::effects
{

namespace
{

/// Puts a program behind every one that calls it.
void place_behind_callers(int index, const std::map<int, std::vector<int>>& callers, std::vector<int>& order)
{
   if (std::ranges::find(order, index) != order.end())
   {
      return;
   }

   for (int caller : callers.at(index))
   {
      place_behind_callers(caller, callers, order);
   }

   order.push_back(index);
}

} // namespace

void Compiler::generate_point(const PointNode& point)
{
   const std::string& name = text_of(*point.node, "point");
   scope_ = Scope();
   context_ = {.label = point.label, .owner_kind = at(owners_, point.owner).kind, .hook = name, .is_in_point = true};
   current_ = point.node;
   points_.push_back({.label = point.label, .point = name, .function = PureBuilder(*this).handler(*point.node)});
   current_ = nullptr;
}

void Compiler::link()
{
   std::map<int, std::vector<int>> callers;

   for (const Program& one : programs_)
   {
      callers[one.index];
   }

   for (const auto& [caller, targets] : calls_)
   {
      for (int target : targets)
      {
         callers[target].push_back(caller);
      }
   }

   std::vector<int> order;

   for (const Program& one : programs_)
   {
      place_behind_callers(one.index, callers, order);
   }

   // A sub's locals go behind those of every program that calls it.
   for (int index : order)
   {
      Program& one = programs_[static_cast<size_t>(index)];

      for (int caller : callers[index])
      {
         const Program& other = at(programs_, caller);
         one.first_local = std::max(one.first_local, other.first_local + other.own_locals);
      }

      for (int place : one.assembler.local_places())
      {
         uint8_t& local = one.code[static_cast<size_t>(place)];
         local = static_cast<uint8_t>(local + one.first_local);
      }
   }

   for (auto index = order.rbegin(); index != order.rend(); ++index)
   {
      measure(programs_[static_cast<size_t>(*index)]);
   }

   for (Program& one : programs_)
   {
      if (!one.is_sub())
      {
         check_events(one);
      }
   }

   for (Program& sub : programs_)
   {
      if (sub.is_sub())
      {
         sub.events = cost(sub.index, 1).worst();
      }
   }
}

void Compiler::measure(Program& one)
{
   std::map<int, int> stacks;
   one.locals = one.first_local + one.own_locals;

   for (int target : calls_[one.index])
   {
      const Program& other = at(programs_, target);
      one.locals = std::max(one.locals, other.locals);
      one.flags |= other.flags;
      stacks[target] = other.stack;
   }

   one.stack = stack_of(one.code, stacks);
   context_ = {};

   if (one.locals > kLocals)
   {
      error("too-many-locals", one.node, {{"label", one.label}, {"count", one.locals}, {"limit", kLocals}});
   }

   if (one.stack > kStack)
   {
      error("stack-depth", one.node, {{"label", one.label}, {"count", one.stack}, {"limit", kStack}});
   }
}

void Compiler::check_events(Program& one)
{
   one.events = cost(one.index, 1).worst();
   bool is_stepped = one.may_yield || (at(owners_, one.owner).kind == hooks::kMove && one.hook == "land");
   int limit = is_stepped ? kStepEvents : kHookEvents;

   if (one.events > limit)
   {
      error(is_stepped ? "step-budget" : "hook-budget", one.node,
            {{"label", one.label}, {"count", one.events}, {"limit", limit}});
   }
}

// Events --------------------------------------------------------------------------------------------------------------

EventCount Compiler::cost(int index, int depth)
{
   std::pair<int, int> key = {index, depth};

   if (auto known = costs_.find(key); known != costs_.end())
   {
      return known->second;
   }

   // Logic that leads back here counts as nothing.
   costs_[key] = {};
   const Program& one = at(programs_, index);
   EventCount found = cost(one.node->array("body"), depth, one, false);
   costs_[key] = found;
   return found;
}

EventCount Compiler::cost(const json::Array* body, int depth, const Program& one, bool is_repeated)
{
   EventCount all;

   for (const json::Object* statement : statements_in(body))
   {
      all = all.then(statement_cost(*statement, depth, one, is_repeated));
   }

   return all;
}

EventCount Compiler::statement_cost(const json::Object& node, int depth, const Program& one, bool is_repeated)
{
   std::string name = node.text_or(kStatement, "");

   if (name == "if" || name == "chance")
   {
      return cost(node.array(name == "if" ? "then" : "body"), depth, one, is_repeated)
         .either(cost(node.array("else"), depth, one, is_repeated));
   }

   if (name == "repeat")
   {
      int64_t most = node.integer("max", 1);
      int rounds = most >= 1 && most <= kMaxRepeat ? static_cast<int>(most) : 1;
      return cost(node.array("body"), depth, one, true).times(rounds);
   }

   if (name == "for")
   {
      return cost(node.array("body"), depth, one, is_repeated).times(kMaxPositions);
   }

   if (name == "call")
   {
      auto target = subs_.find({one.owner, text_of(node, "sub")});
      bool is_counted = target != subs_.end() && !cyclic_.contains(target->second);
      return is_counted ? cost(target->second, depth) : EventCount();
   }

   EventCount asked = EventCount{.through = kAskEvents}.then(EventCount::pause());

   if (name == "yield")
   {
      return EventCount::pause();
   }

   if (name == "ask")
   {
      return asked;
   }

   const ActionSpec* spec = actions().find(name);

   if (spec == nullptr)
   {
      return {};
   }

   EventCount own = action_cost(node, *spec, depth, one);
   std::string mode = node.text_or("mode", "");

   if (name == "switch" && (mode == "ask" || mode == "pass"))
   {
      return asked.then(own);
   }

   return name == "damage" && is_repeated ? own.then(EventCount::pause()) : own;
}

EventCount Compiler::action_cost(const json::Object& node, const ActionSpec& spec, int depth, const Program& one)
{
   int total = spec.events + (spec.name == "reset_stages" ? count_of(catalog_.names_of("stages")) : 0);

   for (const std::string& trigger : spec.triggers)
   {
      if (trigger == "before_damage" && spec.name == "damage_hp" && !is_truthy(node, "typed"))
      {
         continue;
      }

      std::vector<std::string> parts = split(trigger, ':');

      if (trigger == hooks::kRecruited)
      {
         total += own_cost("items", &at(owners_, one.owner).name, {trigger}, depth + 1);
      }
      else if (parts.size() == 1)
      {
         total += hook_cost(trigger, depth + 1);
      }
      else
      {
         const std::string& list = parts[1];
         const std::string& hook = parts.back();

         // Any weather may end when another one starts.
         bool is_any = list == "weathers" && hook == "end";
         const ActionPart* id = spec.id();
         const std::string* name = is_any || id == nullptr ? nullptr : node.text(id->field);
         std::vector<std::string> hooks = hook == "start" ? std::vector<std::string>{"start", "already"}
                                                          : std::vector<std::string>{hook};
         total += own_cost(list, name, hooks, depth + 1);
      }
   }

   return {.through = total};
}

int Compiler::own_cost(const std::string& list, const std::string* name, const std::vector<std::string>& hooks,
                       int depth)
{
   int most = 0;

   if (depth > kHookDepth)
   {
      return most;
   }

   for (const Owner& owner : owners_)
   {
      const std::string* own_list = hooks::owner_kinds().find(owner.kind);

      if (own_list == nullptr || *own_list != list || (name != nullptr && owner.name != *name))
      {
         continue;
      }

      for (const std::string& hook : hooks)
      {
         most = std::max(most, handlers_cost(owner, hook, depth));
      }
   }

   return most;
}

int Compiler::handlers_cost(const Owner& owner, const std::string& hook, int depth)
{
   int number = hooks::number(hook);
   int total = 0;

   for (const Handler& one : owner.handlers)
   {
      total += !one.is_point() && one.hook == number ? cost(one.program, depth).worst() : 0;
   }

   return total;
}

int Compiler::hook_cost(const std::string& hook, int depth)
{
   if (depth > kHookDepth)
   {
      return 0;
   }

   std::pair<std::string, int> key = {hook, depth};

   if (auto known = hook_costs_.find(key); known != hook_costs_.end())
   {
      return known->second;
   }

   hook_costs_[key] = 0;
   std::map<std::string, int> by_kind;

   for (const Owner& owner : owners_)
   {
      if (owner.kind == hooks::kMove)
      {
         continue;
      }

      // Of some kinds a battler has one at most, of the others any number may act.
      int own = handlers_cost(owner, hook, depth);
      int& kind = by_kind[owner.kind];
      kind = contains(hooks::single_kinds(), owner.kind) ? std::max(kind, own) : kind + own;
   }

   int total = 0;

   for (const auto& [kind, own] : by_kind)
   {
      total += own;
   }

   hook_costs_[key] = total;
   return total;
}

} // namespace jasper::effects
