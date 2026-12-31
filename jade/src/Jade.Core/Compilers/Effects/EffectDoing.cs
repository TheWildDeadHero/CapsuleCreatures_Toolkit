using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Compilers.Effects.EffectActions;
using static Jade.Core.Compilers.Effects.EffectLimits;

namespace Jade.Core.Compilers.Effects;

/// <summary>Writes the code of actions.</summary>
internal sealed partial class EffectCompiler
{
   private const int HOST_PICKS = -1;
   private const int RESTORE_FULL = 2;
   private const int STAGE_QUIET = 0x80;
   private const int STAGE_SILENT = 0x40;
   private const int INHERIT_OPERANDS = 2;
   private const int ENCOUNTER_OPERANDS = 3;
   private static readonly Bounds rate_range = new(-MAX_ID8, MAX_ID8);
   private static readonly Bounds field_effect_range = new(1, U16_MAX);

   private static readonly Dictionary<string, int> flag_bits = new()
   {
      ["typed"] = 1, ["quiet"] = 2, ["no_faint_check"] = 4, ["add_layer"] = 1, ["free"] = 1, ["every_slot"] = 1,
   };

   private static readonly Dictionary<string, Bounds> encounter_ranges = new()
   {
      ["n"] = new(0, MAX_ID8), ["d"] = new(1, MAX_ID8), ["lo"] = new(-MAX_ID8, MAX_ID8),
         ["hi"] = new(-MAX_ID8, MAX_ID8),
      ["amount"] = new(0, MAX_ID8), ["level"] = new(0, MAX_ID8), ["value"] = new(0, U16_MAX),
   };

   /// <summary>Writes an action; says whether what follows it is never reached.</summary>
   private bool action(JsonObject node)
   {
      string name = node.text("stmt")!;

      if (!check_place(node, name))
      {
         return false;
      }

      if (ENCOUNTER_KINDS.Contains(name))
      {
         encounter_action(node, name);
         return false;
      }

      if (INHERIT_KINDS.Contains(name))
      {
         inherit_action(node, name);
         return false;
      }

      switch (name)
      {
         case "damage":
            damage(node);
            return false;

         case "modify":
            modify(node);
            return false;

         case "immune" or "block":
            verdict(node, name);
            return true;

         case "switch":
            switch_creature(node);
            return false;
      }

      if (name == "set_target" && !(context.owner_kind == EffectHooks.MOVE && context.hook == "target"))
      {
         error("target-context", node);
      }

      plain_action(node, name);
      return false;
   }

   /// <summary>Whether an action can be compiled where it stands; some are only refused.</summary>
   private bool check_place(JsonObject node, string name)
   {
      if (context.in_point && name != "modify")
      {
         error("pure", node, ("what", name));
         return false;
      }

      if (context.spec?.is_pure == true && name is not ("modify" or "block"))
      {
         error("pure-hook", node, ("hook", context.hook), ("what", name));
         return false;
      }

      bool in_use = context.owner_kind == "item" && context.hook == "use_battle";

      if (name == "absorb" && context.hook != "before_damage")
      {
         error("absorb-context", node);
      }
      else if (name == "recruit" && !in_use)
      {
         error("recruit-context", node);
      }
      else if (name == "keep_item" && !in_use)
      {
         error("keep-context", node);
      }

      return true;
   }

   private void damage(JsonObject node)
   {
      if (context.owner_kind != EffectHooks.MOVE || context.hook is not ("hit" or "land") || context.in_sub)
      {
         error("damage-context", node);
      }

      assembler.emit("Damage");
      assembler.emit("Drop");

      if (repeats > 0)
      {
         assembler.emit("Yield");
         program.flags |= EffectProgram.YIELDS;
      }
   }

   private void modify(JsonObject node)
   {
      if (!context.in_point && !context.in_sub && context.spec?.value is null)
      {
         error("no-value", node, ("hook", context.hook));
      }

      int mode = Battles.Checks.position(MODIFY_MODES, node["mode"]);

      if (mode < 0)
      {
         error("unknown-id", node, ("what", "modify mode"), ("name", node["mode"]));
         return;
      }

      if (mode == 0)
      {
         factor(node["value"]);
      }
      else
      {
         value(node["value"]);
      }

      assembler.emit("Modify", mode);
   }

   private void verdict(JsonObject node, string name)
   {
      if (!context.in_point && !context.in_sub && context.spec?.results.Contains(name) != true)
      {
         error("no-result", node, ("what", name), ("hook", context.hook));
      }

      if (name == "block")
      {
         assembler.emit("Block", node.text("text") is string text ? text_id(text, node) : NO_TEXT);
         return;
      }

      if (node.ContainsKey("heal"))
      {
         factor(node["heal"]);
      }
      else
      {
         assembler.push(0);
      }

      assembler.emit("Immune");
   }

   private int text_id(string name, JsonObject node)
   {
      return catalog.own_text(context.owner_kind, context.owner_name, name) ??
         lookup("texts", name, node, "text", MAX_ID16);
   }

   private void switch_creature(JsonObject node)
   {
      int who = subject(node.text("who")!, node);
      string? mode = node.text("mode");
      int number = Battles.Checks.position(SWITCH_MODES, mode);

      if (number < 0)
      {
         error("unknown-id", node, ("what", "switch mode"), ("name", mode));
         return;
      }

      if (mode == "random")
      {
         assembler.push(HOST_PICKS);
      }
      else
      {
         must_yield(node, $"switch ... {mode} (it asks)");
         assembler.emit("Ask", 0, who);
         program.flags |= EffectProgram.ASKS | EffectProgram.YIELDS;
      }

      assembler.emit("Switch", who, number);
   }

   private void plain_action(JsonObject node, string name)
   {
      ActionSpec spec = ALL[name];
      int flags = flags_of(node, spec);

      if (name == "say" && (node.ContainsKey("at") || node.ContainsKey("about") || node.ContainsKey("value")))
      {
         say_at(node);
         return;
      }

      foreach (ActionPart part in spec.parts)
      {
         flags |= part_value(node, name, part);
      }

      int who = subject_of(node, spec);
      string op = name switch
      {
         "use_move" when node.ContainsKey("unless") => "CallMove",
         "recruit" when node.ContainsKey("rate") => "RecruitRate",
         _ => spec.op!,
      };
      EffectOp instruction = EffectOps.OPS[EffectOps.number(op)];
      assembler.emit(op, instruction.operands.Select(kind => kind switch
      {
         OperandKind.Subject => who,
         OperandKind.Flags => flags,
         OperandKind.Count => Math.Min(node.array("types")!.Count, MAX_ACTION_ARGUMENTS),
         OperandKind.Text => text_id(node.text("text")!, node),
         _ => id_of(node, spec, name == "stage" ? flags : 0),
      }).ToList());

      if (instruction.pushes > 0)
      {
         assembler.emit("Drop");
      }
   }

   private static int flags_of(JsonObject node, ActionSpec spec)
   {
      return spec.parts.Where(part => part.kind == PartKind.Flags).SelectMany(part => part.choices!)
         .Where(flag => Battles.Checks.is_true(node.get(flag)))
         .Aggregate(0, (all, flag) => all | (spec.name, flag) switch
         {
            ("stage", "quiet") => STAGE_QUIET,
            ("stage", _) => STAGE_SILENT,
            ("inflict" or "cure", _) => 1,
            _ => flag_bits[flag],
         });
   }

   /// <summary>Writes the value of a part, if it has one; gives the flags that follow from it.</summary>
   private int part_value(JsonObject node, string action, ActionPart part)
   {
      object? given = node.get(part.field);

      switch (part.kind)
      {
         case PartKind.Expression:
            if (action == "field_effect" && fixed_value(given) is long amount
                && !field_effect_range.holds(new(amount, amount)))
            {
               error("field-effect-amount", given as JsonObject ?? node, ("amount", amount), ("max", U16_MAX));
            }

            value(node[part.field], part.field is "move" or "item" or "passive" ? part.field
                     : action == "set_target" ? EffectRefs.BATTLER : null);
            break;

         case PartKind.OptionalExpression when node.ContainsKey(part.field):
            value(given);
            break;

         case PartKind.OptionalExpression when part.field == "turns":
            ActionPart condition = node_id(ALL[action])!;
            assembler.push(catalog.turns_of(condition.list, node.text(condition.field) ?? ""));
            break;

         case PartKind.OptionalExpression:
            assembler.push(0);
            return RESTORE_FULL;

         case PartKind.Expressions:
            types(node, (JsonArray)given!);
            break;

         case PartKind.ValueAfterWord when action == "recruit" && node.ContainsKey(part.field):
            if (fixed_value(given) is long rate && !rate_range.holds(new(rate, rate)))
            {
               error("rate-range", given as JsonObject ?? node, ("lo", rate_range.low), ("hi", rate_range.high),
                     ("value", rate));
            }

            value(given);
            break;
      }

      return 0;
   }

   private void types(JsonObject node, JsonArray given)
   {
      if (given.Count is < 1 or > MAX_ACTION_ARGUMENTS)
      {
         error("too-many-types", node, ("limit", MAX_ACTION_ARGUMENTS));
      }

      given.Take(MAX_ACTION_ARGUMENTS).ToList().ForEach(one => value(one, "type"));
   }

   /// <summary>The value of a node that always has the same, or null.</summary>
   private long? fixed_value(object? node) => range_of(node) is Bounds range
      && range.low == range.high ? range.low : null;

   private int subject_of(JsonObject node, ActionSpec spec)
   {
      ActionPart? who = spec.parts.FirstOrDefault(part => part.kind is PartKind.Subject or PartKind.Side);

      if (who is null || !node.ContainsKey(who.field))
      {
         return EffectSubjects.HOLDER;
      }

      return subject(node.text(who.field)!, node) | (who.kind == PartKind.Side ? EffectSubjects.SIDE : 0);
   }

   private static ActionPart? node_id(ActionSpec spec)
   {
      return spec.parts.FirstOrDefault(part => part.kind is PartKind.Id or PartKind.IdAfterWord);
   }

   private int id_of(JsonObject node, ActionSpec spec, int flags)
   {
      ActionPart part = node_id(spec)!;
      int limit = spec.name == "stage" ? MAX_STAGE_ID : MAX_ID8;
      return lookup(part.list, node.text(part.field)!, node, singular(part.list), limit) | flags;
   }

   /// <summary>What messages call an entry of a list.</summary>
   private static string singular(string list) => list == "statuses" ? "status" : list[..^1].Replace('_', ' ');

   private void say_at(JsonObject node)
   {
      if (node.ContainsKey("value"))
      {
         value(node["value"]);
      }
      else
      {
         assembler.push(0);
      }

      int about = node.text("about") is string other ? subject(other, node) : EffectSubjects.NONE;
      int message = lookup("messages", node.text("msg")!, node, "message");
      assembler.emit("SayAt", message, node.text("at") is string who ? subject(who, node) : EffectSubjects.HOLDER,
                     about);
   }

   private void inherit_action(JsonObject node, string name)
   {
      check_combines(name, node);
      string role = node.text("role")!;
      int id = 0;

      if (!catalog.roles.TryGetValue(role, out int found))
      {
         error("unknown-id", node, ("what", "role"), ("name", role));
      }
      else if (catalog.unstored_roles.Contains(role))
      {
         error("inherit-role", node, ("what", name), ("name", role), ("why", "it is not stored: computed on read"));
      }
      else
      {
         id = found & BYTE_MASK;
      }

      int from = EffectSubjects.NONE;

      if (name is "inherit" or "inherit_odds")
      {
         if (node.text("from") is string source)
         {
            from = subject(source, node);
         }
         else
         {
            error("ref-arg", node, ("ref", name), ("need", "needs `from input.N` (or input.ROLE)"));
         }
      }

      List<string> fields = value_fields(name);

      if (name == "inherit_pick")
      {
         check_operand(node, name, "count", new Bounds(0, MAX_INHERIT_PICK));
      }

      fields.ForEach(field => value(node[field]));
      pad(INHERIT_OPERANDS - fields.Count);
      assembler.emit("Inherit", from, id, Battles.Checks.position(INHERIT_KINDS, name));
      assembler.emit("Drop");
   }

   private static List<string> value_fields(string action)
   {
      return ALL[action].parts.Where(part => part.kind == PartKind.Expression).Select(part => part.field).ToList();
   }

   private void pad(int count)
   {
      for (int i = 0; i < count; i++)
      {
         assembler.push(0);
      }
   }

   private void check_operand(JsonObject node, string action, string field, Bounds allowed)
   {
      if (range_of(node[field]) is Bounds range && !allowed.holds(range))
      {
         error("encounter-arg", node[field] as JsonObject ?? node, ("what", action), ("which", field),
               ("lo", range.low), ("hi", range.high), ("min", allowed.low), ("max", allowed.high));
      }
   }

   private void encounter_action(JsonObject node, string name)
   {
      if (context.hook is not (EffectHooks.ENCOUNTER or EffectHooks.ENCOUNTER_MADE))
      {
         error("encounter-context", node, ("what", name));
      }
      else if (name == "encounter_reroll" && context.hook != EffectHooks.ENCOUNTER_MADE)
      {
         error("reroll-context", node);
      }

      List<string> fields = value_fields(name);

      foreach (string field in fields)
      {
         check_operand(node, name, field, encounter_ranges[field]);
         value(node[field]);
      }

      pad(ENCOUNTER_OPERANDS - fields.Count);
      assembler.emit("Encounter", Battles.Checks.position(ENCOUNTER_KINDS, name),
                     node_id(ALL[name]) is null ? 0 : id_of(node, ALL[name], 0));
   }
}
