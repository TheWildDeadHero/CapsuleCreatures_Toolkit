/// @file
/// See resource_checks.h.
#include "compilers/battles/resource_checks.h"

#include <algorithm>

#include "collections.h"
#include "compilers/rulesets/formula_bounds.h"
#include "compilers/rulesets/formula_code.h"

namespace jasper::battles
{

namespace
{

Bounds bases_of(const ResourceInfo& pool, const std::vector<MoveInfo>& moves)
{
   std::vector<int64_t> bases = mapped(moves, [&](const MoveInfo& move) { return int64_t{at(move.bases, pool.slot)}; });
   return bases.empty() ? Bounds{0, 0} : Bounds::around(bases);
}

/// Whether a stated cost is nothing.
bool is_zero(const json::Value& value)
{
   return value == json::Value(0) || value == json::Value(0.0) || value == json::Value(false);
}

} // namespace

std::vector<std::string> ResourceChecks::formula_names(const std::vector<ResourceInfo>& resources,
                                                       const std::vector<MoveInfo>& moves)
{
   std::vector<std::string> names;
   auto add = [&](const std::optional<std::string>& name)
   {
      if (name && !contains(names, *name))
      {
         names.push_back(*name);
      }
   };

   for (const ResourceInfo& pool : resources)
   {
      add(pool.max);
      add(pool.regen_formula);
   }

   for (const MoveInfo& move : moves)
   {
      for (const MoveCost& cost : move.cost)
      {
         add(cost.formula);
      }
   }

   if (names.size() > kMaxFormulas)
   {
      refuse(names.size(), " distinct resource formulas; the engine numbers at most ", kMaxFormulas, " (", kNone8,
             " is \"no formula\")");
   }

   return names;
}

std::vector<std::string> ResourceChecks::write_formulas(const std::vector<std::string>& names)
{
   std::vector<std::string> lines;
   lines.emplace_back("int32_t resource_formula(int32_t formula, int32_t a, int32_t b) {");

   if (names.empty())
   {
      for (const char* line : {"    (void)formula;", "    (void)b;", "    return a;   // no resource formulas", "}"})
      {
         lines.emplace_back(line);
      }

      return lines;
   }

   lines.emplace_back("    switch (formula) {");

   for (int i = 0; i < count_of(names); i++)
   {
      lines.push_back(message("    case ", i, ": return ", formula_code::kFormulaPrefix, at(names, i), "(a, b);"));
   }

   for (const char* line : {"    default: return a;", "    }", "}"})
   {
      lines.emplace_back(line);
   }

   return lines;
}

ResourceChecks::ResourceChecks(const std::vector<ResourceInfo>& resources, const std::vector<MoveInfo>& moves,
                               const Ruleset& ruleset, std::string ruleset_name, const RecordLayout& layout,
                               const RulesInfo& rules, const std::vector<StatInfo>& stats) :
   resources_(resources), moves_(moves), ruleset_(ruleset), ruleset_name_(std::move(ruleset_name)), layout_(layout),
   rules_(rules), stats_(stats), formulas_(ruleset.named_formulas())
{
}

void ResourceChecks::check_formulas() const
{
   for (const ResourceInfo& pool : resources_)
   {
      check_pool(pool, cap(pool));
   }

   for (const MoveInfo& move : moves_)
   {
      for (const MoveCost& cost : move.cost)
      {
         if (cost.formula)
         {
            const ResourceInfo& pool = at(resources_, cost.resource);
            std::string what = "a " + pool.name + " cost";
            check_both(formulas_.at(*cost.formula), cap(pool), what);
            within(formulas_.at(*cost.formula), {0, pool.storage_max()}, what);
         }
      }
   }
}

void ResourceChecks::check_kept(const std::string& where) const
{
   for (int i = 0; i < count_of(resources_); i++)
   {
      const ResourceInfo& pool = at(resources_, i);

      if (!pool.persist_name)
      {
         continue;
      }

      int64_t need = reach(pool);
      int width = layout_.find(*pool.persist_name).value().width;
      int64_t held = (int64_t{1} << width) - 1;

      if (need > held)
      {
         std::string why = !pool.of_moves ? "stat " + quote(at(stats_, pool.stat).name)
                           : pool.max     ? "max formula " + quote(*pool.max)
                                          : "largest base";
         refuse(where, ": resources[", i, "] (", pool.name, ").persist: the role ", quote(*pool.persist_name), " is ",
                width, " bits wide (up to ", held, "); its ", why, " reaches ", need,
                ", so the write-back would truncate it");
      }
   }
}

void ResourceChecks::check_costs(const json::Array& entries, const std::string& where) const
{
   int fallback = rules_.fallback_move;

   if (fallback != kNone16 && fallback < count_of(entries))
   {
      json::Value stated = value_in(entries[static_cast<size_t>(fallback)], "cost");

      for (const auto& [name, value] : stated.object() != nullptr ? *stated.object() : json::Object())
      {
         if (!is_zero(value))
         {
            refuse(where, ": moves[", fallback, "] (",
                   shown(value_in(entries[static_cast<size_t>(fallback)], "name")),
                   ") is rules.fallback_move, which pays nothing: give it no cost");
         }
      }
   }

   for (int i = 0; i < count_of(moves_); i++)
   {
      for (const MoveCost& cost : at(moves_, i).cost)
      {
         if (i != fallback && !cost.formula)
         {
            check_cost(i, at(moves_, i), cost, where);
         }
      }
   }
}

int64_t ResourceChecks::reach(const ResourceInfo& pool) const
{
   int64_t most = pool.of_moves ? highest_max(pool, moves_) : at(stats_, pool.stat).bounds.value().high;
   return std::min(most, pool.storage_max());
}

int64_t ResourceChecks::cap(const ResourceInfo& pool) const
{
   int64_t most = pool.storage_max();

   if (!pool.of_moves)
   {
      const std::optional<Bounds>& bounds = at(stats_, pool.stat).bounds;
      most = std::min(bounds ? bounds->high : rules_.stat_cap, kU16Max);
   }

   return pool.persist_name ? std::min(most, layout_.highest_value(*pool.persist_name)) : most;
}

void ResourceChecks::check_cost(int index, const MoveInfo& move, const MoveCost& cost, const std::string& where) const
{
   const ResourceInfo& pool = at(resources_, cost.resource);
   int64_t top = cap(pool);
   std::string why;

   if (!pool.of_moves)
   {
      why = "its stat " + quote(at(stats_, pool.stat).name);
   }
   else if (int base = at(move.bases, pool.slot); pool.max)
   {
      top = std::min(highest_max(pool, {move}), top);
      why = message("its max formula ", quote(*pool.max), " of the move's base ", base, " and the raises");
   }
   else
   {
      top = std::min(int64_t{base}, top);
      why = message("the move's base ", quote(pool.base_field.value()), " is ", base);
   }

   if (cost.amount > top || (pool.faints && cost.amount >= top))
   {
      refuse(where, ": moves[", index, "].cost.", pool.name, ": ", cost.amount, " can never be paid: the ", pool.name,
             " pool holds at most ", top, " (", why, "), and ",
             pool.faints ? "paying never faints the user, so the pool must hold more than the cost"
                         : "the move is usable only while the pool holds at least the cost");
   }
}

Bounds ResourceChecks::raises_of(const ResourceInfo& pool) const
{
   return {0, pool.raises_name ? layout_.highest_value(*pool.raises_name) : 0};
}

int64_t ResourceChecks::highest_max(const ResourceInfo& pool, const std::vector<MoveInfo>& among) const
{
   if (!pool.max)
   {
      return bases_of(pool, among).high;
   }

   const Formula& formula = formulas_.at(*pool.max);
   Ranges ranges;
   ranges[formula.inputs[0]] = bases_of(pool, among);
   ranges[formula.inputs[1]] = raises_of(pool);
   return std::min(bounds_of(formula.tree, ranges, ruleset_.constants, pool.name + " max").high, formula.range.high);
}

void ResourceChecks::check_pool(const ResourceInfo& pool, int64_t most) const
{
   if (pool.max)
   {
      std::string what = pool.name + " max";
      covers(formulas_.at(*pool.max), 0, bases_of(pool, moves_), what);
      covers(formulas_.at(*pool.max), 1, raises_of(pool), what);
      within(formulas_.at(*pool.max), {0, kU8Max}, what);
   }

   if (pool.regen_formula)
   {
      std::string what = pool.name + " regen";
      check_both(formulas_.at(*pool.regen_formula), most, what);
      within(formulas_.at(*pool.regen_formula), {-pool.storage_max(), pool.storage_max()}, what);
   }
}

void ResourceChecks::check_both(const Formula& formula, int64_t most, const std::string& what) const
{
   covers(formula, 0, {0, most}, what);
   covers(formula, 1, {0, most}, what);
}

void ResourceChecks::covers(const Formula& formula, size_t argument, const Bounds& need,
                            const std::string& what) const
{
   const std::string& input = formula.inputs.at(argument);
   const Bounds& have = formula.ranges.at(input);

   if (!have.holds(need))
   {
      refuse(ruleset_name_, ": ", formula.name, " (", what, "): input ", quote(input), " must cover ", need.text(),
             " (the engine passes values in that range); it declares ", have.text());
   }
}

void ResourceChecks::within(const Formula& formula, const Bounds& range, const std::string& what) const
{
   if (!range.holds(formula.range))
   {
      refuse(ruleset_name_, ": ", formula.name, " (", what, "): range must lie within ", range.text());
   }
}

} // namespace jasper::battles
