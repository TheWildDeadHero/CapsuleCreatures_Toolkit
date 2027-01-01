/// @file
/// See call_preview.h.
#include "battles/previews/call_preview.h"

#include <algorithm>

#include "battles/previews/combine_values.h"
#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/rulesets/ruleset_limits.h"

namespace jasper::battle_edits::call_preview
{

namespace
{

using battles::CallChange;
using battles::CallCompiler;
using battles::CallMethod;
using battles::kU16Max;

constexpr const char* kCalls = "calls";
constexpr const char* kUnanswered = "unanswered";

int64_t part_of(const Values& parts, const std::string& name)
{
   auto found = parts.find(name);
   return found != parts.end() ? found->second : 0;
}

class Preview
{
public:
   Preview(const battles::BattleInfo& battle, const Creatures& creatures) : battle_(battle), creatures_(creatures)
   {
   }

   CallOutcome run(const CallMethod& method, const Values& before) const
   {
      Values answered = before;
      answered[kCalls] = std::min(kU16Max, part_of(before, kCalls) + 1);
      const json::Object& callee = creatures_.callee;
      CallOutcome outcome{.holds = value(method.requires_rule, before, callee) != 0,
                          .odds = value(method.odds, before, callee),
                          .out_of = method.out_of,
                          .fee = value(method.fee, before, callee).value_or(0),
                          .after = method.arrives ? std::optional(short_of(method.after, answered)) : std::nullopt,
                          .arrive_odds = value(method.arrive_odds, answered, callee),
                          .arrive_out_of = method.arrive_out_of,
                          .rest = short_of(method.rest, before),
                          .changes = {}};
      const std::vector<std::string>& moments = CallCompiler::moments();

      for (size_t i = 0; i < std::min(moments.size(), method.changes.size()); i++)
      {
         const Values& parts = moments[i] == kUnanswered ? before : answered;
         outcome.changes.emplace_back(moments[i], changed(method.changes[i], parts));
      }

      return outcome;
   }

private:
   /// What some changes leave in the callee's record, each after the ones before it.
   std::vector<std::pair<std::string, int64_t>> changed(const std::vector<CallChange>& rows, const Values& parts) const
   {
      json::Object record = creatures_.callee;
      std::vector<std::pair<std::string, int64_t>> made;

      for (const CallChange& row : rows)
      {
         record.set(row.role_name, std::min(row.top, value(row.value, parts, record).value_or(0)));
      }

      for (const CallChange& row : rows)
      {
         bool is_there = place_of_first(made, [&](const auto& one) { return one.first == row.role_name; }) >= 0;

         if (!is_there)
         {
            made.emplace_back(row.role_name, record.integer(row.role_name, 0));
         }
      }

      return made;
   }

   int64_t short_of(int expression, const Values& parts) const
   {
      return std::min(kU16Max, value(expression, parts, creatures_.callee).value_or(0));
   }

   /// The value of an expression, or nothing without one.
   std::optional<int64_t> value(int expression, const Values& parts, const json::Object& record) const
   {
      if (expression == battles::kNone16)
      {
         return std::nullopt;
      }

      std::vector<json::Object> records = {record};

      if (creatures_.caller)
      {
         records.push_back(*creatures_.caller);
      }

      Values values = combine_values::of_inputs(battle_, CallCompiler::records(), {0, 1}, records);

      for (const std::string& part : CallCompiler::parts())
      {
         values[part] = part_of(parts, part);
      }

      return std::clamp<int64_t>(combine_values::value_of(battle_, expression, values), 0,
                                 ruleset_limits::kCombineValueMax);
   }

   const battles::BattleInfo& battle_;
   const Creatures& creatures_;
};

std::string odds_text(const std::optional<int64_t>& odds, int out_of)
{
   return odds ? message(std::min<int64_t>(*odds, out_of), " in ", out_of) : "always";
}

} // namespace

CallOutcome of(const battles::BattleInfo& battle, const std::string& name, const Creatures& creatures,
               const Values& parts)
{
   const CallMethod* method = nullptr;

   if (battle.calls)
   {
      auto found = std::ranges::find(battle.calls->methods, name, &CallMethod::name);
      method = found != battle.calls->methods.end() ? &*found : nullptr;
   }

   if (method == nullptr)
   {
      battles::refuse(CallCompiler::kKey, ".", CallCompiler::kMethods, ": no ", battles::quote(name));
   }

   return Preview(battle, creatures).run(*method, parts);
}

std::string text_of(const CallOutcome& outcome)
{
   std::vector<std::string> parts;

   if (!outcome.holds)
   {
      parts.push_back("the condition does not hold");
   }

   parts.push_back("odds " + odds_text(outcome.odds, outcome.out_of));
   parts.push_back(message("fee ", outcome.fee));
   parts.push_back(message("rest ", outcome.rest, " steps"));

   if (outcome.after)
   {
      parts.push_back(message("arrives after ", *outcome.after, " steps, ",
                              odds_text(outcome.arrive_odds, outcome.arrive_out_of)));
   }

   for (const auto& [moment, roles] : outcome.changes)
   {
      if (!roles.empty())
      {
         parts.push_back(message(moment, ": ", names_joined(roles, [](const auto& role)
         {
            return message(role.first, " ", role.second);
         })));
      }
   }

   return join(parts, "; ");
}

} // namespace jasper::battle_edits::call_preview
