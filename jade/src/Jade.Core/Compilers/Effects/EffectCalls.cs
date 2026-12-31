using Jade.Core.Json;
using static Jade.Core.Compilers.Effects.EffectLimits;

namespace Jade.Core.Compilers.Effects;

/// <summary>Checks how the subs of an owner call each other.</summary>
internal sealed partial class EffectCompiler
{
   private readonly HashSet<int> cyclic = [];

   private void check_calls()
   {
      calls = programs.ToDictionary(one => one.index, calls_of);
      Dictionary<int, int?> depths = [];

      foreach (EffectProgram one in programs)
      {
         int depth = depth_of(one.index, [], depths);

         if (!one.is_sub && depth > CALL_DEPTH)
         {
            context = new EffectContext { label = one.label };
            error("call-depth", one.node, ("depth", depth), ("limit", CALL_DEPTH));
         }
      }

      Dictionary<int, bool> known = [];

      foreach (EffectProgram sub in programs.Where(one => one.is_sub))
      {
         sub.may_yield = pauses(sub.index, known);
      }
   }

   private List<int> calls_of(EffectProgram one)
   {
      context = new EffectContext { label = one.label };
      List<int> targets = [];

      foreach (JsonObject call in flat(one.node.array("body")).Where(call => call.text("stmt") == "call"))
      {
         if (subs.TryGetValue((one.owner, call.text("sub")!), out int target))
         {
            targets.Add(target);
         }
         else
         {
            error("unknown-sub", call, ("name", call.text("sub")));
         }
      }

      return targets;
   }

   /// <summary>How deep a program's calls go; null in <paramref name="depths"/> marks one that is being looked
   /// at.</summary>
   private int depth_of(int index, List<int> path, Dictionary<int, int?> depths)
   {
      if (depths.TryGetValue(index, out int? known))
      {
         if (known is int depth)
         {
            return depth;
         }

         List<int> cycle = [.. path[path.IndexOf(index)..], index];
         context = new EffectContext { label = programs[index].label };
         error("recursion", programs[index].node,
               ("cycle", string.Join(" -> ", cycle.Select(i => programs[i].node.text("sub") ?? programs[i].hook))));
         cyclic.UnionWith(cycle);
         return 0;
      }

      depths[index] = null;
      int deepest = calls[index].Select(target => 1 + depth_of(target, [.. path, index],
                                                               depths)).DefaultIfEmpty(0).Max();
      depths[index] = deepest;
      return deepest;
   }

   private bool pauses(int index, Dictionary<int, bool> known)
   {
      if (!known.TryGetValue(index, out bool found))
      {
         known[index] = false;
         found = flat(programs[index].node.array("body")).Any(pauses_itself) ||
            calls[index].Any(target => pauses(target, known));
         known[index] = found;
      }

      return found;
   }

   private static bool pauses_itself(JsonObject statement)
   {
      return statement.text("stmt") switch
      {
         "yield" or "ask" => true,
         "switch" => statement.text("mode") is "ask" or "pass",
         "repeat" => flat(statement.array("body")).Any(one => one.text("stmt") == "damage"),
         _ => false,
      };
   }
}
