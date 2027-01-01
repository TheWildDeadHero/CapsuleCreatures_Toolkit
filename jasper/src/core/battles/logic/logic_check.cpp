/// @file
/// See logic_check.h.
#include "battles/logic/logic_check.h"

#include <algorithm>
#include <map>
#include <tuple>

#include "battles/entry_tools.h"
#include "battles/logic/logic_cache.h"
#include "battles/logic/logic_names.h"
#include "battles/logic/logic_owners.h"
#include "battles/logic/logic_parts.h"
#include "battles/logic/logic_tree.h"
#include "compilers/effects/effect_compiler.h"
#include "compilers/effects/effect_hooks.h"
#include "compilers/effects/effect_limits.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::battle_edits
{

struct CheckedLogic
{
   std::string revisions;
   std::vector<SharedSource> sources = {};              ///< The compiler knows their nodes.
   std::optional<effects::Catalog> catalog = {};
   std::optional<effects::Compiler> compiler = {};      ///< Nothing when a source can't be read.
   std::vector<LogicProblem> problems = {};
};

namespace logic_check
{

namespace
{

constexpr const char* kHandlers = "handlers";

/// A source's first line when all sources are read as one text, one after the other.
struct Start
{
   int first;
   std::string file;
};

std::vector<LogicProblem> owner_problems(const BattleProject& project, const std::vector<SharedSource>& sources)
{
   std::vector<LogicProblem> problems;
   std::map<std::pair<std::string, std::string>, std::string> seen;

   for (const SharedSource& source : sources)
   {
      auto add = [&](const OwnerSpan& span, const std::string& text)
      {
         problems.push_back({.file = source->file, .line = span.line, .column = 1, .is_error = true,
                             .message = text});
      };

      for (const auto& [node, span] : source->owners)
      {
         std::string name = json::repr(span.name);

         if (auto other = seen.find({span.kind, span.name}); other != seen.end())
         {
            add(span, message(span.kind, " ", name, " has logic twice (also in ", other->second, ")"));
         }

         seen[{span.kind, span.name}] = source->file;
         bool is_known = span.kind == effects::hooks::kGlobal ||
                         contains(logic_owners::entry_names(project, span.kind), span.name);

         if (!is_known)
         {
            add(span, message("logic of an unknown ", span.kind, " ", name, " (not in the battle manifest's ",
                              logic_owners::list_of(span.kind), ")"));
         }
      }
   }

   return problems;
}

/// A problem of the compiler at its place in its own source.
LogicProblem placed(const effects::Diagnostic& one, const std::vector<Start>& starts)
{
   Start source = {.first = 0, .file = ""};

   for (const Start& start : starts)
   {
      if (one.position.line > start.first)
      {
         source = start;
      }
   }

   return {.file = source.file, .line = one.position.line - source.first, .column = one.position.column,
           .is_error = one.is_error, .message = one.message};
}

std::shared_ptr<const CheckedLogic> check_all(const BattleProject& project, std::string revisions)
{
   auto checked = std::make_shared<CheckedLogic>();
   checked->revisions = std::move(revisions);

   for (const auto& [file, document] : project.effects())
   {
      if (std::optional<LogicProblem> unread = logic_sources::problem_of(project, file))
      {
         checked->problems.push_back(std::move(*unread));
      }
   }

   if (!checked->problems.empty())
   {
      return checked;
   }

   checked->sources = logic_sources::all(project);
   effects::Positions places;
   std::vector<Start> starts;
   std::vector<json::Value> owners;
   int first = 0;

   for (const SharedSource& source : checked->sources)
   {
      starts.push_back({.first = first, .file = source->file});

      for (const auto& [node, place] : source->positions)
      {
         places[node] = {.line = place.line + first, .column = place.column};
      }

      // The nodes are known by their place in memory, which the values of the tree share.
      const json::Array* given = source->tree.array("owners");

      for (size_t i = 0; given != nullptr && i < given->size(); i++)
      {
         const json::Object* node = (*given)[i].object();

         if (node != nullptr && node->contains("owner"))
         {
            owners.push_back((*given)[i]);
         }
      }

      first += static_cast<int>(std::ranges::count(source->text, '\n')) + 1;
   }

   checked->catalog = logic_names::catalog(project);
   checked->compiler.emplace(effects::Compiler::compile(owners, *checked->catalog, {.positions = &places}));
   checked->problems = owner_problems(project, checked->sources);

   for (const effects::Diagnostic& one : checked->compiler->diagnostics())
   {
      checked->problems.push_back(placed(one, starts));
   }

   auto order_of = [&](const LogicProblem& problem)
   {
      auto source = std::ranges::find_if(starts, [&](const Start& start) { return start.file == problem.file; });
      return std::tuple(source - starts.begin(), problem.line, problem.column);
   };

   std::ranges::stable_sort(checked->problems, [&](const LogicProblem& a, const LogicProblem& b)
   {
      return order_of(a) < order_of(b);
   });

   return checked;
}

const CheckedLogic& check(const BattleProject& project)
{
   std::string now = project.revisions();
   std::shared_ptr<const CheckedLogic>& kept = project.logic_cache().checked;

   if (kept == nullptr || kept->revisions != now)
   {
      kept = check_all(project, std::move(now));
   }

   return *kept;
}

HandlerBudget budget_of(int index, const effects::Program& program)
{
   auto has = [&](int flag) { return (program.flags & flag) != 0; };
   return {.index = index, .stack = program.stack, .events = program.events,
           .events_limit = program.may_yield ? effects::kStepEvents : effects::kHookEvents,
           .draws = has(effects::Program::kDraws), .yields = has(effects::Program::kYields),
           .asks = has(effects::Program::kAsks), .locals = program.locals};
}

} // namespace

const std::vector<LogicProblem>& problems(const BattleProject& project)
{
   return check(project).problems;
}

std::optional<std::vector<HandlerBudget>> budgets(const BattleProject& project, const std::string& owner)
{
   const CheckedLogic& checked = check(project);

   if (!checked.compiler || !checked.compiler->errors().empty())
   {
      return std::nullopt;
   }

   logic_owners::Found found = logic_owners::find(project, owner);
   std::vector<const json::Object*> handlers = found.owner().node->objects(kHandlers);
   std::vector<HandlerBudget> budgets;

   for (size_t i = 0; i < handlers.size(); i++)
   {
      int index = static_cast<int>(i);

      if (handlers[i]->contains("point"))
      {
         budgets.push_back({.index = index, .stack = 0, .events = 0, .events_limit = effects::kHookEvents,
                            .draws = false, .yields = false, .asks = false, .locals = 0});
         continue;
      }

      for (const effects::Program& program : checked.compiler->programs())
      {
         if (program.node == handlers[i])
         {
            budgets.push_back(budget_of(index, program));
         }
      }
   }

   return budgets;
}

std::optional<Bounds> range(const BattleProject& project, const json::Object& tree, const NodePath& path,
                            const std::optional<std::string>& text)
{
   constexpr size_t kHandlerPath = 2;   // "handlers" and the handler's place

   if (path.count() <= kHandlerPath || path.steps()[0] != PathStep(kHandlers))
   {
      return std::nullopt;
   }

   try
   {
      const json::Object* handler = logic_tree::node_at(tree, path.first(kHandlerPath)).object();
      const json::Object* holder = logic_tree::node_at(tree, path.parent()).object();
      json::Value expression = text ? logic_parts::expression(*text) : logic_tree::node_at(tree, path);
      static const json::Object kNothing;
      return handler == nullptr ? std::nullopt
                                : effects::Compiler::range_in(logic_names::catalog(project), *handler, expression,
                                                              holder != nullptr ? *holder : kNothing);
   }
   catch (const DocumentError&)
   {
      return std::nullopt;
   }
}

} // namespace logic_check

} // namespace jasper::battle_edits
