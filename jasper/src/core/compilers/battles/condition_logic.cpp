/// @file
/// See condition_logic.h.
#include "compilers/battles/condition_logic.h"

#include "collections.h"
#include "compilers/battles/condition_compiler.h"
#include "json/json_text.h"

namespace jasper::battles::condition_logic
{

namespace
{

constexpr const char* kIndent = "   ";
constexpr const char* kStart = "start";
constexpr const char* kAlready = "already";
constexpr const char* kEnd = "end";

using Handlers = std::vector<std::string>;

/// A branch of a handler; one without a condition is always taken.
struct Branch
{
   std::optional<std::string> condition;
   std::string body;
};

std::string type_test(const std::vector<std::string>& types)
{
   return join(mapped(types, [](const std::string& type) { return "holder.has_type(" + quoted(type) + ")"; }), " or ");
}

/// The test of some odds, or nothing when they always come true.
std::optional<std::string> odds_test(const Odds& odds)
{
   return odds.number >= odds.of ? std::nullopt
                                 : std::optional(message("chance(", odds.number, ", ", odds.of, ")"));
}

std::string show(const ConditionInfo& one, const std::string& slot)
{
   const ConditionText& text = one.texts.at(slot);
   return text.message ? "say " + quoted(*text.message) + " at holder;" : "text " + quoted(slot) + ";";
}

std::string owner(const std::string& kind, const std::string& name, const Handlers& handlers)
{
   if (handlers.empty())
   {
      return "";
   }

   std::string text = kind + " " + quoted(name) + " {\n";

   for (const std::string& handler : handlers)
   {
      text += kIndent + handler + "\n";
   }

   return text + "}\n";
}

std::string chained(const std::vector<Branch>& branches)
{
   std::vector<std::string> parts;

   for (const Branch& branch : branches)
   {
      bool is_first = parts.empty();
      parts.push_back(branch.condition ? message(is_first ? "if " : "else if ", *branch.condition, " { ", branch.body,
                                                 " }")
                      : is_first       ? branch.body
                                       : "else { " + branch.body + " }");
   }

   return join(parts, " ");
}

std::vector<Branch> before_move(const StatusTemplate& logic)
{
   std::vector<Branch> branches;

   if (logic.thaw_flag)
   {
      branches.push_back({"move.has(" + quoted(*logic.thaw_flag) + ")", "cure holder;"});
   }

   if (logic.turns.high != 0)
   {
      branches.push_back({std::nullopt, "if holder.status_counter > 0 { holder.status_counter -= 1; } "
                                        "if holder.status_counter == 0 { cure holder; } else { text skip; stop; }"});
      return branches;
   }

   for (const auto& [odds, body] : {std::pair(logic.cure, "cure holder;"), std::pair(logic.skip, "text skip; stop;")})
   {
      if (odds.number == 0)
      {
         continue;
      }

      branches.push_back({odds_test(odds), body});

      // After a branch that is always taken, the next one never runs.
      if (odds.number >= odds.of)
      {
         break;
      }
   }

   return branches;
}

Handlers chain_handlers(const VolatileInfo& one, const std::string& counter)
{
   if (!one.chain)
   {
      return {};
   }

   std::vector<std::string> table;
   int64_t power = 1;

   for (int i = 0; i < one.chain->cap; i++)
   {
      power *= one.chain->den;
      table.push_back(std::to_string(power));
   }

   std::string roll = message("let n = ", counter, "; if n > 0 and not chance(1, pick(n - 1, ", join(table, ", "),
                              ")) { ", counter, " = 0; fail; } ", counter, " = min(n + 1, ", one.chain->cap, ");");
   Handlers handlers = {"on try_start { " + roll + " }", "on already { " + roll + " }"};

   if (one.chain->kept_by)
   {
      handlers.push_back(message("on before_move when not move.has(", quoted(*one.chain->kept_by), ") { ", counter,
                                 " = 0; }"));
   }

   return handlers;
}

} // namespace

std::string of(const StatusInfo& status)
{
   const StatusTemplate& logic = status.logic;
   Handlers handlers;

   if (!logic.immune.empty())
   {
      handlers.push_back("on try_start when " + type_test(logic.immune) + " { immune; }");
   }

   if (logic.turns.high != 0)
   {
      handlers.push_back(message("on start { holder.status_counter = between(", logic.turns.low, ", ",
                                 logic.turns.high, "); }"));
   }

   if (std::vector<Branch> branches = before_move(logic); !branches.empty())
   {
      handlers.push_back("on before_move { " + chained(branches) + " }");
   }

   if (logic.thaw_type)
   {
      handlers.push_back("on damaging_hit when move.type == " + quoted(*logic.thaw_type) + " { cure holder; }");
   }

   if (logic.residual != 0)
   {
      bool grows = logic.escalation_cap != 0;
      std::string grow = grows ? message("holder.status_aux = min(holder.status_aux + 1, ", logic.escalation_cap,
                                         "); ")
                               : "";
      handlers.push_back(message("on residual { ", grow, "text residual; damage_hp holder max(1, holder.max_hp * ",
                                 logic.residual, grows ? " * holder.status_aux" : "", " >> 8); }"));
   }

   std::vector<std::string> leaving;

   if (logic.escalation_cap != 0)
   {
      leaving.emplace_back("holder.status_aux = 0;");
   }

   if (logic.cured_on_switch)
   {
      leaving.emplace_back("cure holder quiet;");
   }

   if (!leaving.empty())
   {
      handlers.push_back("on switch_out { " + join(leaving, " ") + " }");
   }

   return owner("status", status.source_name, handlers);
}

std::string of(const WeatherInfo& weather)
{
   if (weather.residual == 0)
   {
      return "";
   }

   std::string when = weather.immune.empty() ? "" : " when not (" + type_test(weather.immune) + ")";
   return owner("weather", weather.source_name,
                {message("on field_residual", when, " { text hurts; damage_hp holder max(1, holder.max_hp * ",
                         weather.residual, " >> 8); }")});
}

std::string of(const VolatileInfo& one)
{
   std::string me = quoted(one.source_name);
   std::string counter = "holder.counter(" + me + ")";
   Handlers handlers = chain_handlers(one, counter);
   std::vector<std::string> start;

   if (one.rolled)
   {
      start.push_back(message("if value > 0 { ", counter, " = value; } else { ", counter, " = between(",
                              one.rolled->low, ", ", one.rolled->high, "); }"));
   }

   if (one.texts.contains(kStart))
   {
      start.push_back(show(one, kStart));
   }

   if (!start.empty())
   {
      handlers.push_back("on start { " + join(start, " ") + " }");
   }

   for (const char* slot : {kAlready, kEnd})
   {
      if (one.texts.contains(slot))
      {
         handlers.push_back(message("on ", slot, " { ", show(one, slot), " }"));
      }
   }

   if (one.rolled)
   {
      handlers.push_back(message("on ", one.counts_before_move ? "before_move" : "residual", " { if ", counter,
                                 " == 0 { vol_off holder ", me, "; } else { ", counter, " -= 1; } }"));
   }

   if (one.skip)
   {
      std::vector<std::string> tests;

      if (one.rolled)
      {
         tests.push_back("holder.has(" + me + ")");
      }

      if (std::optional<std::string> test = odds_test(*one.skip))
      {
         tests.push_back(*test);
      }

      std::string when = tests.empty() ? "" : " when " + join(tests, " and ");
      handlers.push_back(message("on before_move", when, " { ", show(one, condition_compiler::kSkip), " stop; }"));
   }

   return owner("volatile", one.source_name, handlers);
}

std::string of_texts(const std::string& kind, const ConditionInfo& one)
{
   Handlers handlers;

   for (const char* slot : {kStart, kAlready, kEnd})
   {
      if (one.texts.contains(slot))
      {
         handlers.push_back(message("on ", slot, " { ", show(one, slot), " }"));
      }
   }

   return owner(kind, one.source_name, handlers);
}

std::string quoted(const std::string& name)
{
   return json::format_flat(name);
}

} // namespace jasper::battles::condition_logic
