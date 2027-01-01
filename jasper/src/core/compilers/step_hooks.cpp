/// @file
/// See step_hooks.h.
#include "compilers/step_hooks.h"

#include <algorithm>
#include <bit>
#include <map>
#include <set>

#include "compilers/manifests.h"
#include "text.h"
#include "unicode.h"

namespace jasper
{

using manifests::refuse;

namespace
{

const manifests::Keys kKeys = {"name", "period", "phase"};

/// The phase of a hook that names none, until every hook is read.
constexpr int kNoPhase = -1;

StepHook read_hook(const json::Value& value, const std::vector<StepHook>& others, const std::string& place)
{
   const json::Object& fields = manifests::check_keys(value, kKeys, place);
   const std::string* name = fields.text("name");
   bool is_own = name != nullptr && is_identifier(*name) &&
                 std::ranges::find(others, *name, &StepHook::name) == others.end();

   if (!is_own)
   {
      refuse(place, ": needs a unique identifier name");
   }

   int period = manifests::integer(fields.get("period"), 1, StepHook::kMaxPeriod, place + " period");

   if (!std::has_single_bit(static_cast<unsigned>(period)))
   {
      refuse(place, ": period ", period, " is not a power of two (a counter of its own is game code)");
   }

   int phase = fields.contains("phase") ? manifests::integer(fields.get("phase"), 0, period - 1, place + " phase")
                                        : kNoPhase;
   return {*name, period, phase};
}

} // namespace

std::vector<StepHook> StepHook::read(const json::Value& value)
{
   if (value.is_null())
   {
      return {};
   }

   if (value.array() == nullptr || value.array()->size() > kMaxHooks)
   {
      refuse("world step_hooks: a list of up to ", kMaxHooks, " hooks");
   }

   std::vector<StepHook> hooks;
   std::map<int, std::set<int>> taken;

   for (const json::Value& entry : *value.array())
   {
      hooks.push_back(read_hook(entry, hooks, message("world step hook ", hooks.size())));

      if (hooks.back().phase != kNoPhase)
      {
         taken[hooks.back().period].insert(hooks.back().phase);
      }
   }

   for (StepHook& hook : hooks)
   {
      if (hook.phase != kNoPhase)
      {
         continue;
      }

      std::set<int>& used = taken[hook.period];
      int free = 0;

      while (used.contains(free))
      {
         free++;
      }

      hook.phase = free < hook.period ? free : 0;
      used.insert(hook.phase);
   }

   return hooks;
}

} // namespace jasper
