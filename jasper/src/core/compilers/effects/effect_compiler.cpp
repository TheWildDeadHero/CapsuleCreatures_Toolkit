/// @file
/// See effect_compiler.h. Here: owners and handlers, subs' calls, messages.
#include "compilers/effects/effect_compiler.h"

#include <algorithm>

#include "collections.h"
#include "compilers/effects/effect_limits.h"
#include "compilers/effects/pure_builder.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::effects
{

namespace
{

/// The messages that name what they are about themselves.
bool has_own_label(std::string_view code)
{
   static const std::vector<std::string> codes =
   {
      "too-many-locals", "stack-depth", "hook-budget", "step-budget", "program-size",
   };
   return contains(codes, code);
}

bool pauses_itself(const json::Object& statement)
{
   if (is_statement(statement, "yield") || is_statement(statement, "ask"))
   {
      return true;
   }

   if (is_statement(statement, "switch"))
   {
      std::string mode = statement.text_or("mode", "");
      return mode == "ask" || mode == "pass";
   }

   // Damage in a loop waits after each hit.
   auto is_damage = [](const json::Object* one) { return is_statement(*one, "damage"); };
   return is_statement(statement, "repeat") && std::ranges::any_of(all_statements(statement.array("body")), is_damage);
}

} // namespace

Compiler::Compiler(const Catalog& catalog, const LogicOrigin& origin) :
   catalog_(catalog),
   origin_(origin)
{
}

Compiler Compiler::compile(const std::vector<json::Value>& owners, const Catalog& catalog, const LogicOrigin& origin)
{
   Compiler compiler(catalog, origin);
   compiler.run(owners);
   return compiler;
}

PureHandler Compiler::point_function(const json::Object& handler, const Catalog& catalog)
{
   Compiler compiler(catalog, {});
   std::string point = handler.text_or("point", "");
   compiler.context_ = {.label = "point " + point, .hook = point, .is_in_point = true};
   PureHandler function = PureBuilder(compiler).handler(handler);

   if (compiler.has_errors())
   {
      auto words = [](const Diagnostic& one) { return message(one.severity(), ": ", one.message); };
      throw EffectError(join(mapped(compiler.errors(), words), "; "));
   }

   return function;
}

const std::vector<Diagnostic>& Compiler::diagnostics() const
{
   return diagnostics_;
}

std::vector<Diagnostic> Compiler::errors() const
{
   return kept(diagnostics_, [](const Diagnostic& one) { return one.is_error; });
}

bool Compiler::has_errors() const
{
   return std::ranges::any_of(diagnostics_, [](const Diagnostic& one) { return one.is_error; });
}

const std::vector<Owner>& Compiler::owners() const
{
   return owners_;
}

const std::vector<Program>& Compiler::programs() const
{
   return programs_;
}

const std::vector<PointFunction>& Compiler::points() const
{
   return points_;
}

std::vector<std::string> Compiler::point_names() const
{
   return catalog_.points().names();
}

void Compiler::run(const std::vector<json::Value>& owners)
{
   trees_ =
      kept(owners, [](const json::Value& one) { return one.object() != nullptr && one.object()->contains("owner"); });
   std::set<std::pair<std::string, std::string>> seen;

   for (const json::Value& tree : trees_)
   {
      declare_owner(*tree.object(), seen);
   }

   check_calls();

   for (Program& one : programs_)
   {
      generate(one);
   }

   for (const PointNode& point : point_nodes_)
   {
      generate_point(point);
   }

   context_ = {};

   if (!has_errors())
   {
      link();
   }
}

// Messages ------------------------------------------------------------------------------------------------------------

void Compiler::error(std::string_view code, const json::Object* node, const MessageValues& values)
{
   report(true, code, node, values);
}

void Compiler::warn(std::string_view code, const json::Object* node, const MessageValues& values)
{
   if (warned_.emplace(code, node).second)
   {
      report(false, code, node, values);
   }
}

void Compiler::report(bool is_error, std::string_view code, const json::Object* node, const MessageValues& values)
{
   auto position_of = [&](const json::Object* one)
   {
      bool is_known = one != nullptr && origin_.positions != nullptr && origin_.positions->contains(one);
      return is_known ? origin_.positions->at(one) : Position();
   };

   Position position = position_of(node);

   if (position.line == 0)
   {
      position = position_of(current_);
   }

   std::string own_file;

   if (node != nullptr && origin_.files != nullptr && origin_.files->contains(node))
   {
      own_file = origin_.files->at(node);
   }

   std::string label = context_.label.empty() || has_own_label(code) ? "" : context_.label + ": ";
   diagnostics_.push_back({.code = std::string(code),
                           .is_error = is_error,
                           .message = label + message_of(code, values),
                           .file = !own_file.empty() ? own_file : !context_.file.empty() ? context_.file : origin_.file,
                           .position = position});
}

// Owners and their handlers -------------------------------------------------------------------------------------------

void Compiler::declare_owner(const json::Object& node, std::set<std::pair<std::string, std::string>>& seen)
{
   const std::string& kind = text_of(child_of(node, "owner"), "kind");
   const std::string& name = text_of(child_of(node, "owner"), "name");
   std::string label = message(kind, " ", json::format_flat(name));
   context_ = {.label = label};

   if (!seen.emplace(kind, name).second)
   {
      error("duplicate-owner", &node, {{"kind", kind}, {"name", name}});
   }

   int id = owner_id(node, kind, name);
   int tags = tags_of(node);
   int index = count_of(owners_);
   owners_.push_back({.kind = kind,
                      .name = name,
                      .id = id,
                      .tags = tags,
                      .flags = is_set(node, "announce") ? Owner::kAnnounce : 0});
   Owner& owner = owners_.back();

   std::vector<const json::Object*> members =
      kept(node.objects("handlers"), [](const json::Object* member) { return !is_statement(*member, kComment); });

   // The subs first: a handler may call one that stands below it.
   for (const json::Object* member : members)
   {
      if (member->contains("sub"))
      {
         declare_sub(*member, index, label);
      }
   }

   for (const json::Object* member : members)
   {
      if (member->contains("sub"))
      {
         continue;
      }

      if (member->text("point") != nullptr)
      {
         declare_point(*member, owner, index, label);
      }
      else
      {
         declare_handler(*member, owner, index, label);
      }
   }
}

int Compiler::owner_id(const json::Object& node, const std::string& kind, const std::string& name)
{
   const std::string* list = hooks::owner_kinds().find(kind);

   if (list == nullptr)
   {
      error("syntax", &node, {{"text", "unknown owner kind " + json::repr(kind)}});
      return 0;
   }

   if (list->empty())
   {
      return count_of(kept(owners_, [](const Owner& owner) { return owner.kind == hooks::kGlobal; }));
   }

   if (std::optional<int> id = catalog_.find(*list, name))
   {
      return *id;
   }

   error("unknown-owner", &node, {{"kind", kind}, {"name", name}, {"list", *list}});
   return 0;
}

int Compiler::tags_of(const json::Object& node)
{
   std::vector<std::string> names = node.texts("tags");
   uint32_t tags = 0;

   for (const std::string& name : names)
   {
      tags |= 1U << (lookup("tags", name, node, "tag", kMaxId8) & kMaxShift);
   }

   if (count_of(names) > kMaxTags)
   {
      error("too-many-tags", &node, {{"limit", kMaxTags}});
   }

   return static_cast<int>(tags & kMaxWord);
}

void Compiler::declare_sub(const json::Object& node, int owner, const std::string& label)
{
   const std::string& name = text_of(node, "sub");

   if (!subs_.try_emplace({owner, name}, count_of(programs_)).second)
   {
      error("duplicate-sub", &node, {{"name", name}});
      return;
   }

   programs_.push_back({.index = count_of(programs_),
                        .owner = owner,
                        .label = message(label, " sub ", name),
                        .node = &node,
                        .hook = ""});
}

void Compiler::declare_point(const json::Object& node, Owner& owner, int index, const std::string& label)
{
   const std::string& point = text_of(node, "point");
   int number = index_of(point_names(), point);

   if (number < 0)
   {
      error("unknown-point", &node, {{"name", point}});
      return;
   }

   owner.handlers.push_back({.hook = number, .flags = Handler::kPoint, .program = count_of(point_nodes_)});
   point_nodes_.push_back({.owner = index, .node = &node, .label = message(label, " point ", point)});
}

void Compiler::declare_handler(const json::Object& node, Owner& owner, int index, const std::string& label)
{
   bool is_hook = node.contains("on");
   const std::string& hook = text_of(node, is_hook ? "on" : "phase");

   if (!check_handler(node, owner.kind, hook, is_hook))
   {
      return;
   }

   bool may_yield = (owner.kind == hooks::kMove && contains(hooks::yield_phases(), hook)) ||
      (contains(hooks::condition_kinds(), owner.kind) && contains(hooks::yield_hooks(), hook));
   owner.handlers.push_back({.hook = hooks::number(hook),
                             .flags = is_set(node, hooks::kPerFoe) ? Handler::kPerFoe : 0,
                             .program = count_of(programs_)});
   programs_.push_back({.index = count_of(programs_),
                        .owner = index,
                        .label = message(label, is_hook ? " on " : " ", hook),
                        .node = &node,
                        .hook = hook,
                        .may_yield = may_yield});
}

bool Compiler::check_handler(const json::Object& node, const std::string& kind, const std::string& hook, bool is_hook)
{
   bool is_move = kind == hooks::kMove;

   if (!is_hook)
   {
      if (!is_move)
      {
         error("phase-owner", &node, {{"phase", hook}});
      }

      return is_move;
   }

   const HookSpec* spec = hooks::find(hook);

   if (spec == nullptr)
   {
      error("unknown-hook", &node, {{"name", hook}});
      return false;
   }

   if (is_move)
   {
      error("move-hook", &node, {{"phases", join(hooks::move_phases(), ", ")}, {"hook", hook}});
      return false;
   }

   if (!contains(spec->owners, kind))
   {
      error("hook-owner", &node, {{"kind", kind}, {"hook", hook}});
      return false;
   }

   if (is_set(node, hooks::kPerFoe) && !contains(hooks::per_foe_hooks(), hook))
   {
      error("per-foe", &node, {{"hook", hook}});
      return false;
   }

   return true;
}

// Calls of subs -------------------------------------------------------------------------------------------------------

void Compiler::check_calls()
{
   for (const Program& one : programs_)
   {
      calls_[one.index] = calls_of(one);
   }

   std::map<int, std::optional<int>> depths;

   for (const Program& one : programs_)
   {
      int depth = depth_of(one.index, {}, depths);

      if (!one.is_sub() && depth > kCallDepth)
      {
         context_ = {.label = one.label};
         error("call-depth", one.node, {{"depth", depth}, {"limit", kCallDepth}});
      }
   }

   std::map<int, bool> known;

   for (Program& sub : programs_)
   {
      if (sub.is_sub())
      {
         sub.may_yield = pauses(sub.index, known);
      }
   }
}

std::vector<int> Compiler::calls_of(const Program& one)
{
   context_ = {.label = one.label};
   std::vector<int> targets;

   for (const json::Object* call : all_statements(one.node->array("body")))
   {
      if (!is_statement(*call, "call"))
      {
         continue;
      }

      const std::string& name = text_of(*call, "sub");

      if (auto found = subs_.find({one.owner, name}); found != subs_.end())
      {
         targets.push_back(found->second);
      }
      else
      {
         error("unknown-sub", call, {{"name", name}});
      }
   }

   return targets;
}

int Compiler::depth_of(int index, const std::vector<int>& path, std::map<int, std::optional<int>>& depths)
{
   if (auto known = depths.find(index); known != depths.end())
   {
      if (known->second)
      {
         return *known->second;
      }

      // It is being counted: the path leads back to it.
      std::vector<int> cycle(std::ranges::find(path, index), path.end());
      cycle.push_back(index);
      auto name = [&](int i)
      {
         const Program& one = at(programs_, i);
         return one.node->text_or("sub", one.hook);
      };
      const Program& own = at(programs_, index);
      context_ = {.label = own.label};
      error("recursion", own.node, {{"cycle", join(mapped(cycle, name), " -> ")}});
      cyclic_.insert(cycle.begin(), cycle.end());
      return 0;
   }

   depths[index] = std::nullopt;
   std::vector<int> longer = path;
   longer.push_back(index);
   int deepest = 0;

   for (int target : calls_[index])
   {
      deepest = std::max(deepest, 1 + depth_of(target, longer, depths));
   }

   depths[index] = deepest;
   return deepest;
}

bool Compiler::pauses(int index, std::map<int, bool>& known)
{
   if (auto found = known.find(index); found != known.end())
   {
      return found->second;
   }

   known[index] = false;
   auto pauses_here = [](const json::Object* one) { return pauses_itself(*one); };
   bool found = std::ranges::any_of(all_statements(at(programs_, index).node->array("body")), pauses_here) ||
      std::ranges::any_of(calls_[index], [&](int target) { return pauses(target, known); });
   known[index] = found;
   return found;
}

} // namespace jasper::effects
