/// @file
/// See effect_compiler.h. Here: statements.
#include <algorithm>

#include "collections.h"
#include "compilers/effects/effect_compiler.h"
#include "compilers/effects/effect_limits.h"
#include "compilers/manifests.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::effects
{

namespace
{

/// A loop's variable and its count.
constexpr int kLoopLocals = 2;

} // namespace

Assembler& Compiler::code()
{
   return program_->assembler;
}

void Compiler::generate(Program& one)
{
   const Owner& owner = at(owners_, one.owner);
   program_ = &one;
   scope_ = Scope();
   repeats_ = 0;
   bool has_file = origin_.files != nullptr && origin_.files->contains(one.node);
   context_ = {.label = one.label,
               .owner_kind = owner.kind,
               .owner_name = owner.name,
               .hook = one.hook,
               .spec = hooks::find(one.hook),
               .may_yield = one.may_yield,
               .is_in_sub = one.is_sub(),
               .file = has_file ? origin_.files->at(one.node) : ""};

   int end = code().label();

   if (const json::Value* when = one.node->find("when"))
   {
      current_ = one.node;
      jump_unless(*when, end);
   }

   body(list_of(*one.node, "body"));
   code().place(end);
   code().emit(one.is_sub() ? "Ret" : "End");
   one.own_locals = scope_.most();
   one.code = code().finish();

   if (count_of(one.code) > kMaxProgramBytes)
   {
      error("program-size", one.node,
            {{"label", one.label}, {"count", count_of(one.code)}, {"limit", kMaxProgramBytes}});
   }

   current_ = nullptr;
}

bool Compiler::body(const json::Array& statements)
{
   int mark = scope_.open();
   bool ended = false;
   bool is_told = false;

   for (const json::Object* one : statements.objects())
   {
      if (is_statement(*one, kComment))
      {
         continue;
      }

      if (ended && !is_told)
      {
         warn("unreachable", one);
         is_told = true;
      }

      current_ = one;
      ended |= statement(*one);
   }

   scope_.close(mark);
   return ended;
}

int Compiler::declare(const std::string& name, const json::Object& node, const std::string& kind,
                      std::optional<Bounds> range, int slots)
{
   bool is_reserved = contains(battlers(), name) || is_global_ref(name) || name == "field" || name == "side" ||
      name == kNone || is_statement_word(name) || actions().contains(name) || functions().contains(name);

   if (is_reserved)
   {
      error("reserved", &node, {{"name", name}});
   }
   else if (scope_.find(name) != nullptr)
   {
      error("redeclared", &node, {{"name", name}});
   }

   int slot = scope_.allocate(slots);
   scope_.declare(name, {.slot = slot, .kind = kind, .range = range});
   return slot;
}

bool Compiler::statement(const json::Object& node)
{
   const std::string& kind = text_of(node, kStatement);

   if (context_.is_pure() && (kind == "assign" || kind == "call"))
   {
      error("pure-hook", &node,
            {{"hook", context_.hook}, {"what", kind == "assign" ? "writing a ref" : "calling a sub"}});
      return false;
   }

   if (kind == "let")
   {
      const json::Value& given = value_of(node, "value");
      std::string value_kind = value(given);
      std::optional<Bounds> range = range_of(given);
      code().emit("Store", {declare(text_of(node, "name"), node, value_kind, range)});
      return false;
   }

   if (kind == "if")
   {
      return if_statement(node);
   }

   if (kind == "chance")
   {
      return chance(node);
   }

   if (kind == "yield")
   {
      must_yield(node, "yield");
      code().emit("Yield");
      program_->flags |= Program::kYields;
      return false;
   }

   if (kind == "stop" || kind == "fail")
   {
      code().emit(kind == "stop" ? "Stop" : "Fail");
      return true;
   }

   if (kind == "return")
   {
      code().emit(context_.is_in_sub ? "Ret" : "End");
      return true;
   }

   if (const ActionSpec* spec = actions().find(kind))
   {
      return action(node, *spec);
   }

   using Compile = void (Compiler::*)(const json::Object&);
   static constexpr std::pair<std::string_view, Compile> kOthers[] =
   {
      {"assign", &Compiler::assign}, {"repeat", &Compiler::repeat}, {"for", &Compiler::loop},
      {"call", &Compiler::call_sub}, {"ask", &Compiler::ask},
   };

   for (const auto& [name, compile] : kOthers)
   {
      if (kind == name)
      {
         (this->*compile)(node);
         return false;
      }
   }

   error("syntax", &node, {{"text", "unknown statement " + json::repr(kind)}});
   return false;
}

void Compiler::must_yield(const json::Object& node, const std::string& what)
{
   if (!context_.may_yield)
   {
      error("yield-context", &node, {{"what", what}});
   }
}

bool Compiler::if_statement(const json::Object& node)
{
   int other = code().label();
   int end = code().label();
   jump_unless(value_of(node, "cond"), other);
   bool then_ends = body(list_of(node, "then"));
   return other_branch(node, other, end) && then_ends;
}

bool Compiler::chance(const json::Object& node)
{
   if (context_.is_in_point || context_.is_pure())
   {
      refuse_draw(nullptr, "chance (it draws)");
   }

   value(value_of(node, "n"));
   value(value_of(node, "m"));
   code().emit("Chance");
   program_->flags |= Program::kDraws;
   int other = code().label();
   int end = code().label();
   code().jump("Jz", other);
   bool body_ends = body(list_of(node, "body"));
   return other_branch(node, other, end) && body_ends;
}

bool Compiler::other_branch(const json::Object& node, int other, int end)
{
   bool ends = false;

   if (const json::Array* branch = node.array("else"))
   {
      code().jump("Jmp", end);
      code().place(other);
      ends = body(*branch);
   }
   else
   {
      code().place(other);
   }

   code().place(end);
   return ends;
}

void Compiler::repeat(const json::Object& node)
{
   const json::Value& most = value_of(node, "max");
   std::optional<Wide> bound = number_in(most);

   if (!bound || *bound < 1 || *bound > kMaxRepeat)
   {
      error("repeat-bound", &node, {{"limit", kMaxRepeat}, {"value", most}});
   }

   value(value_of(node, "count"));
   code().push(0);
   code().push(bound.value_or(1));
   code().emit("Clamp");
   code().emit("Dup");

   int mark = scope_.open();
   int counter = scope_.allocate();
   code().emit("Store", {counter});
   int end = code().label();
   code().jump("Jz", end);
   int top = code().here();

   repeats_++;
   body(list_of(node, "body"));
   repeats_--;

   code().emit("Loop", {counter, top});
   code().place(end);
   scope_.close(mark);
}

void Compiler::loop(const json::Object& node)
{
   int set = manifests::place_in(battler_sets(), value_of(node, "set"));

   if (set < 0)
   {
      error("unknown-id", &node, {{"what", "battler set"}, {"name", node.get("set")}});
   }

   int of = subject(text_of(node, "of"), node);
   int mark = scope_.open();
   int variable = declare(text_of(node, "var"), node, kBattler, Bounds{0, kMaxBattlers - 1}, kLoopLocals);
   int end = code().label();
   code().jump("ForEach", end, {std::max(set, 0), of, variable});
   int top = code().here();
   body(list_of(node, "body"));
   code().emit("Next", {variable, top});
   code().place(end);
   scope_.close(mark);
}

void Compiler::call_sub(const json::Object& node)
{
   const std::string& name = text_of(node, "sub");
   auto target = subs_.find({program_->owner, name});

   if (target == subs_.end())
   {
      return;
   }

   if (at(programs_, target->second).may_yield)
   {
      must_yield(node, message("sub ", name, " suspends; it can be called"));
   }

   code().emit("Call", {target->second});
}

void Compiler::ask(const json::Object& node)
{
   must_yield(node, "ask");
   int kind = manifests::place_in(ask_kinds(), value_of(node, "kind"));

   if (kind < 0)
   {
      error("unknown-id", &node, {{"what", "request kind"}, {"name", node.get("kind")}});
   }

   int who = subject(text_of(node, "who"), node);
   code().emit("Ask", {std::max(kind, 0), who});
   code().emit("Store", {declare(text_of(node, "into"), node, kInt, std::nullopt)});
   program_->flags |= Program::kAsks | Program::kYields;
}

void Compiler::assign(const json::Object& node)
{
   const json::Object& target = child_of(node, "target");
   const std::string& op = text_of(node, "op");

   if (const std::string* name = target.text("name"))
   {
      assign_local(node, *name, op);
      return;
   }

   std::optional<ResolvedRef> found = resolve(target);

   if (!found || !check_writable(node, target, *found))
   {
      return;
   }

   if (op != "=")
   {
      read(*found);
   }

   value(value_of(node, "value"));

   if (op != "=")
   {
      code().emit(op == "+=" ? "Add" : "Sub");
   }

   if (found->form == ResolvedRef::Form::Role)
   {
      code().emit("RoleSet", {found->subject, found->first, found->second});
   }
   else
   {
      code().emit("Set", {index_of(ref_names(), found->spec->name), found->subject, found->first});
   }
}

void Compiler::assign_local(const json::Object& node, const std::string& name, const std::string& op)
{
   const Local* local = scope_.find(name);

   if (local == nullptr)
   {
      error("undeclared", &node, {{"name", name}});
      return;
   }

   int slot = local->slot;

   if (op != "=")
   {
      code().emit("Load", {slot});
   }

   value(value_of(node, "value"), local->kind);

   if (op != "=")
   {
      code().emit(op == "+=" ? "Add" : "Sub");
   }

   code().emit("Store", {slot});
   scope_.forget_range(name);
}

bool Compiler::check_writable(const json::Object& node, const json::Object& target, const ResolvedRef& found)
{
   bool is_role = found.form == ResolvedRef::Form::Role;

   if (!found.spec->writable && !is_role)
   {
      error("not-writable", &node, {{"ref", target.get("ref")}});
      return false;
   }

   const std::string* role = target.text("arg");

   if (is_role && role != nullptr && catalog_.is_unstored(*role))
   {
      // The engine would drop the value without a word.
      error("unstored-role", &node, {{"name", *role}});
      return false;
   }

   if (context_.hook == hooks::kEncounter && found.subject == subjects::kTarget)
   {
      error("encounter-target", &node, {{"ref", target.get("ref")}});
      return false;
   }

   return true;
}

} // namespace jasper::effects
