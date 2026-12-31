using System.Numerics;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Compilers.Effects.EffectLimits;
using static Jade.Core.Compilers.Effects.EffectRefs;

namespace Jade.Core.Compilers.Effects;

/// <summary>Writes the code of programs and their statements.</summary>
internal sealed partial class EffectCompiler
{
   private const int LOOP_LOCALS = 2;

   private void generate(EffectProgram one)
   {
      EffectOwner owner = owners[one.owner];
      program = one;
      scope = new EffectScope();
      repeats = 0;
      context = new EffectContext
      {
         label = one.label, owner_kind = owner.kind, owner_name = owner.name, hook = one.hook,
         spec = EffectHooks.find(one.hook), may_yield = one.may_yield, in_sub = one.is_sub,
         file = files.GetValueOrDefault(one.node) ?? "",
      };
      int end = assembler.label();

      if (one.node.ContainsKey("when"))
      {
         current = one.node;
         jump_unless(one.node["when"], end);
      }

      body(one.node.array("body")!);
      assembler.place(end);
      assembler.emit(one.is_sub ? "Ret" : "End");
      one.own_locals = scope.most;
      one.code = assembler.finish();

      if (one.code.Length > MAX_PROGRAM_BYTES)
      {
         error("program-size", one.node, ("label", one.label), ("count", one.code.Length),
               ("limit", MAX_PROGRAM_BYTES));
      }

      current = null;
   }

   /// <summary>Writes a block; says whether what follows it is never reached.</summary>
   private bool body(JsonArray statements)
   {
      int mark = scope.open();
      bool ended = false;
      bool told = false;

      foreach (JsonObject one in statements.objects().Where(one => one.text("stmt") != "comment"))
      {
         if (ended && !told)
         {
            warn("unreachable", one);
            told = true;
         }

         current = one;
         ended |= statement(one);
      }

      scope.close(mark);
      return ended;
   }

   private int declare(string name, object node, string kind, Bounds? range, int slots = 1)
   {
      bool reserved = BATTLERS.Contains(name) || GLOBAL.ContainsKey(name) || name is "field" or "side" or NONE ||
         EffectActions.STATEMENT_WORDS.Contains(name) || EffectActions.ALL.ContainsKey(name) ||
         EffectActions.FUNCTIONS.ContainsKey(name);

      if (reserved)
      {
         error("reserved", node, ("name", name));
      }
      else if (scope.find(name) is not null)
      {
         error("redeclared", node, ("name", name));
      }

      int slot = scope.allocate(slots);
      scope.declare(name, new EffectLocal(slot, kind, range));
      return slot;
   }

   /// <summary>Writes a statement; says whether what follows it is never reached.</summary>
   private bool statement(JsonObject node)
   {
      string kind = node.text("stmt")!;

      if (context.spec?.is_pure == true && kind is ("assign" or "call"))
      {
         error("pure-hook", node, ("hook", context.hook),
               ("what", kind == "assign" ? "writing a ref" : "calling a sub"));
         return false;
      }

      switch (kind)
      {
         case "let":
            string value_kind = value(node["value"]);
            assembler.emit("Store", declare(node.text("name")!, node, value_kind, range_of(node["value"])));
            return false;

         case "assign":
            assign(node);
            return false;

         case "if":
            return if_statement(node);

         case "chance":
            return chance(node);

         case "repeat":
            repeat(node);
            return false;

         case "for":
            loop(node);
            return false;

         case "call":
            call_sub(node);
            return false;

         case "yield":
            must_yield(node, "yield");
            assembler.emit("Yield");
            program.flags |= EffectProgram.YIELDS;
            return false;

         case "stop" or "fail":
            assembler.emit(kind == "stop" ? "Stop" : "Fail");
            return true;

         case "return":
            assembler.emit(context.in_sub ? "Ret" : "End");
            return true;

         case "ask":
            ask(node);
            return false;
      }

      if (EffectActions.ALL.ContainsKey(kind))
      {
         return action(node);
      }

      error("syntax", node, ("text", $"unknown statement {JsonText.repr(kind)}"));
      return false;
   }

   private void must_yield(object node, string what)
   {
      if (!context.may_yield)
      {
         error("yield-context", node, ("what", what));
      }
   }

   private bool if_statement(JsonObject node)
   {
      int other = assembler.label();
      int end = assembler.label();
      jump_unless(node["cond"], other);
      bool then_ends = body(node.array("then")!);
      return other_branch(node, other, end) && then_ends;
   }

   private bool chance(JsonObject node)
   {
      if (context.in_point || context.spec?.is_pure == true)
      {
         refuse_draw(null, "chance (it draws)");
      }

      value(node["n"]);
      value(node["m"]);
      assembler.emit("Chance");
      program.flags |= EffectProgram.DRAWS;
      int other = assembler.label();
      int end = assembler.label();
      assembler.jump("Jz", other);
      bool body_ends = body(node.array("body")!);
      return other_branch(node, other, end) && body_ends;
   }

   /// <summary>Writes the else of a statement; says whether what follows it is never reached.</summary>
   private bool other_branch(JsonObject node, int other, int end)
   {
      bool ends = false;

      if (node.array("else") is JsonArray branch)
      {
         assembler.jump("Jmp", end);
         assembler.place(other);
         ends = body(branch);
      }
      else
      {
         assembler.place(other);
      }

      assembler.place(end);
      return ends;
   }

   private void repeat(JsonObject node)
   {
      BigInteger? bound = EffectNumbers.of(node["max"]);

      if (bound is null || bound < 1 || bound > MAX_REPEAT)
      {
         error("repeat-bound", node, ("limit", MAX_REPEAT), ("value", node["max"]));
      }

      value(node["count"]);
      assembler.push(0);
      assembler.push(bound ?? 1);
      assembler.emit("Clamp");
      assembler.emit("Dup");
      int mark = scope.open();
      int counter = scope.allocate();
      assembler.emit("Store", counter);
      int end = assembler.label();
      assembler.jump("Jz", end);
      int top = assembler.here;
      repeats++;
      body(node.array("body")!);
      repeats--;
      assembler.emit("Loop", counter, top);
      assembler.place(end);
      scope.close(mark);
   }

   private void loop(JsonObject node)
   {
      int set = Battles.Checks.position(BATTLER_SETS, node["set"]);

      if (set < 0)
      {
         error("unknown-id", node, ("what", "battler set"), ("name", node["set"]));
      }

      int of = subject(node.text("of")!, node);
      int mark = scope.open();
      int variable = declare(node.text("var")!, node, BATTLER, new Bounds(0, MAX_BATTLERS - 1), LOOP_LOCALS);
      int end = assembler.label();
      assembler.jump("ForEach", end, Math.Max(set, 0), of, variable);
      int top = assembler.here;
      body(node.array("body")!);
      assembler.emit("Next", variable, top);
      assembler.place(end);
      scope.close(mark);
   }

   private void call_sub(JsonObject node)
   {
      if (!subs.TryGetValue((program.owner, node.text("sub")!), out int target))
      {
         return;
      }

      if (programs[target].may_yield)
      {
         must_yield(node, $"sub {node.text("sub")} suspends; it can be called");
      }

      assembler.emit("Call", target);
   }

   private void ask(JsonObject node)
   {
      must_yield(node, "ask");
      int kind = Battles.Checks.position(EffectActions.ASK_KINDS, node["kind"]);

      if (kind < 0)
      {
         error("unknown-id", node, ("what", "request kind"), ("name", node["kind"]));
      }

      int who = subject(node.text("who")!, node);
      assembler.emit("Ask", Math.Max(kind, 0), who);
      assembler.emit("Store", declare(node.text("into")!, node, INT, null));
      program.flags |= EffectProgram.ASKS | EffectProgram.YIELDS;
   }

   private void assign(JsonObject node)
   {
      JsonObject target = node.child("target")!;
      string op = node.text("op")!;
      string change = op == "+=" ? "Add" : "Sub";

      if (target.text("name") is string name)
      {
         assign_local(node, name, op, change);
         return;
      }

      if (resolve(target) is not ResolvedRef found || !check_writable(node, target, found))
      {
         return;
      }

      if (op != "=")
      {
         read(found);
      }

      value(node["value"]);

      if (op != "=")
      {
         assembler.emit(change);
      }

      if (found.form == RefForm.Role)
      {
         assembler.emit("RoleSet", found.subject, found.first, found.second);
      }
      else
      {
         assembler.emit("Set", Battles.Checks.position(REFS, found.spec.name), found.subject, found.first);
      }
   }

   private void assign_local(JsonObject node, string name, string op, string change)
   {
      if (scope.find(name) is not EffectLocal local)
      {
         error("undeclared", node, ("name", name));
         return;
      }

      if (op != "=")
      {
         assembler.emit("Load", local.slot);
      }

      value(node["value"], local.kind);

      if (op != "=")
      {
         assembler.emit(change);
      }

      assembler.emit("Store", local.slot);
      scope.forget_range(name);
   }

   private bool check_writable(JsonObject node, JsonObject target, ResolvedRef found)
   {
      if (!found.spec.writable && found.form != RefForm.Role)
      {
         error("not-writable", node, ("ref", target["ref"]));
         return false;
      }

      if (found.form == RefForm.Role && target.text("arg") is string role && catalog.unstored_roles.Contains(role))
      {
         // The engine would drop the value without a word.
         error("unstored-role", node, ("name", role));
         return false;
      }

      if (context.hook == EffectHooks.ENCOUNTER && found.subject == EffectSubjects.TARGET)
      {
         error("encounter-target", node, ("ref", target["ref"]));
         return false;
      }

      return true;
   }
}
