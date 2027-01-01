using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Compilers.Effects.EffectLimits;

namespace Jade.Core.Compilers.Effects;

/// <summary>Gives the programs their locals, and checks what they need and how many events they make.</summary>
internal sealed partial class EffectCompiler
{
   private readonly Dictionary<(int program, int depth), EventCount> costs = [];
   private readonly Dictionary<(string hook, int depth), int> hook_costs = [];

   private void generate_point(int owner, JsonObject node, string label)
   {
      string point = node.text("point")!;
      program = new EffectProgram { index = -1, owner = owner, label = label, node = node, hook = point };
      scope = new EffectScope();
      context = new EffectContext { label = label, owner_kind = owners[owner].kind, hook = point, in_point = true };
      current = node;
      points.Add(new PointFunction(label, point, node, new PureBuilder(this).handler(node)));
      current = null;
   }

   private void link()
   {
      Dictionary<int, List<int>> callers = programs.ToDictionary(one => one.index, _ => new List<int>());

      foreach ((int caller, List<int> targets) in calls)
      {
         targets.ForEach(target => callers[target].Add(caller));
      }

      List<int> order = [];
      programs.ForEach(one => place(one.index, callers, order));
      order.ForEach(index => move_locals(programs[index], callers[index]));
      Enumerable.Reverse(order).ToList().ForEach(index => measure(programs[index]));
      programs.Where(one => !one.is_sub).ToList().ForEach(check_events);

      foreach (EffectProgram sub in programs.Where(one => one.is_sub))
      {
         sub.events = cost(sub.index, 1).worst;
      }
   }

   private static void place(int index, Dictionary<int, List<int>> callers, List<int> order)
   {
      if (!order.Contains(index))
      {
         callers[index].ForEach(caller => place(caller, callers, order));
         order.Add(index);
      }
   }

   private void move_locals(EffectProgram one, List<int> callers)
   {
      one.first_local = callers.Select(caller => programs[caller].first_local + programs[caller].own_locals)
         .DefaultIfEmpty(0).Max();
      one.assembler.local_places.ForEach(at => one.code[at] += (byte)one.first_local);
   }

   private void measure(EffectProgram one)
   {
      List<EffectProgram> targets = calls[one.index].Select(target => programs[target]).ToList();
      one.locals = targets.Select(target => target.locals).Append(one.first_local + one.own_locals).Max();
      one.stack = EffectAssembler.stack_of(one.code, targets.DistinctBy(target => target.index)
                                              .ToDictionary(target => target.index, target => target.stack));
      targets.ForEach(target => one.flags |= target.flags);
      context = new EffectContext();

      if (one.locals > LOCALS)
      {
         error("too-many-locals", one.node, ("label", one.label), ("count", one.locals), ("limit", LOCALS));
      }

      if (one.stack > STACK)
      {
         error("stack-depth", one.node, ("label", one.label), ("count", one.stack), ("limit", STACK));
      }
   }

   private void check_events(EffectProgram one)
   {
      one.events = cost(one.index, 1).worst;
      bool steps = one.may_yield || (owners[one.owner].kind == EffectHooks.MOVE && one.hook == "land");
      int limit = steps ? STEP_EVENTS : HOOK_EVENTS;

      if (one.events > limit)
      {
         error(steps ? "step-budget" : "hook-budget", one.node, ("label", one.label), ("count", one.events),
               ("limit", limit));
      }
   }

   private EventCount cost(int index, int depth)
   {
      if (!costs.TryGetValue((index, depth), out EventCount? found))
      {
         costs[(index, depth)] = new EventCount();
         found = cost(programs[index].node.array("body"), depth, programs[index], false);
         costs[(index, depth)] = found;
      }

      return found;
   }

   private EventCount cost(JsonArray? body, int depth, EffectProgram one, bool repeated)
   {
      return (body ?? []).objects().Aggregate(
         new EventCount(), (all, statement) => all.then(statement_cost(statement, depth, one, repeated)));
   }

   private EventCount statement_cost(JsonObject node, int depth, EffectProgram one, bool repeated)
   {
      string name = node.text("stmt") ?? "";

      switch (name)
      {
         case "if" or "chance":
            return cost(node.array(name == "if" ? "then" : "body"), depth, one, repeated)
               .or(cost(node.array("else"), depth, one, repeated));

         case "repeat":
            int rounds = node["max"] is long and >= 1 and <= MAX_REPEAT and long most ? (int)most : 1;
            return cost(node.array("body"), depth, one, true).times(rounds);

         case "for":
            return cost(node.array("body"), depth, one, repeated).times(MAX_POSITIONS);

         case "call":
            return subs.TryGetValue((one.owner, node.text("sub")!), out int target) && !cyclic.Contains(target)
               ? cost(target, depth)
               : new EventCount();

         case "yield":
            return EventCount.PAUSE;

         case "ask":
            return new EventCount(EffectActions.ASK_EVENTS).then(EventCount.PAUSE);
      }

      if (!EffectActions.ALL.ContainsKey(name))
      {
         return new EventCount();
      }

      EventCount own = action_cost(node, name, depth, one);
      return name == "switch" && node.text("mode") is ("ask" or "pass")
         ? new EventCount(EffectActions.ASK_EVENTS).then(EventCount.PAUSE).then(own)
         : name == "damage" && repeated ? own.then(EventCount.PAUSE) : own;
   }

   private EventCount action_cost(JsonObject node, string name, int depth, EffectProgram one)
   {
      ActionSpec spec = EffectActions.ALL[name];
      int total = spec.events + (name == "reset_stages" ? catalog.names_of("stages").Count : 0);

      foreach (string trigger in spec.triggers)
      {
         if (trigger == "before_damage" && name == "damage_hp" && !Battles.Checks.is_true(node.get("typed")))
         {
            continue;
         }

         if (trigger == EffectHooks.RECRUITED)
         {
            total += own_cost("items", owners[one.owner].name, [trigger], depth + 1);
         }
         else if (trigger.Split(':') is [_, string list, string hook])
         {
            string? name_field = list == "weathers" && hook == "end" ? null : node_id(spec)?.field;
            total += own_cost(list, name_field is null ? null : node.text(name_field),
                              hook == "start" ? ["start", "already"] : [hook], depth + 1);
         }
         else
         {
            total += hook_cost(trigger, depth + 1);
         }
      }

      return new EventCount(total);
   }

   private int own_cost(string list, string? name, IReadOnlyList<string> hooks, int depth)
   {
      if (depth > HOOK_DEPTH)
      {
         return 0;
      }

      string kind = EffectHooks.OWNER_KINDS.First(one => one.Value == list).Key;
      return owners.Where(owner => owner.kind == kind && (name is null || owner.name == name))
         .SelectMany(owner => hooks.Select(hook => handlers_cost(owner, hook, depth))).DefaultIfEmpty(0).Max();
   }

   private int handlers_cost(EffectOwner owner, string hook, int depth)
   {
      int number = EffectHooks.number(hook);
      return owner.handlers.Where(one => !one.is_point && one.hook == number)
         .Sum(one => cost(one.program, depth).worst);
   }

   private int hook_cost(string hook, int depth)
   {
      if (depth > HOOK_DEPTH)
      {
         return 0;
      }

      if (!hook_costs.TryGetValue((hook, depth), out int found))
      {
         hook_costs[(hook, depth)] = 0;
         found = owners.Where(owner => owner.kind != EffectHooks.MOVE)
            .Select(owner => (owner.kind, count: handlers_cost(owner, hook, depth))).ToList().GroupBy(one => one.kind)
            .Sum(kind => EffectHooks.SINGLE_KINDS.Contains(kind.Key) ? kind.Max(one => one.count)
                    : kind.Sum(one => one.count));
         hook_costs[(hook, depth)] = found;
      }

      return found;
   }
}
