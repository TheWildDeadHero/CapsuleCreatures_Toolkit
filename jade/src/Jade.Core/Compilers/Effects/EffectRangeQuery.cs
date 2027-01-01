using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Compilers.Effects.EffectLimits;
using static Jade.Core.Compilers.Effects.EffectRefs;

namespace Jade.Core.Compilers.Effects;

/// <summary>Says which values an expression can have where it stands.</summary>
internal sealed partial class EffectCompiler
{
   /// <summary>The values an expression of a handler can have, or null when they aren't known.</summary>
   /// <param name="catalog">The names the logic can use.</param>
   /// <param name="handler">The handler.</param>
   /// <param name="expression">The expression.</param>
   /// <param name="holder">The node that holds it: what is declared before it counts.</param>
   public static Bounds? range_in(EffectCatalog catalog, JsonObject handler, object? expression, object holder)
   {
      EffectCompiler compiler = new(catalog, "", null, null);
      string? point = handler.text("point");
      string hook = point ?? handler.text("on") ?? handler.text("phase") ?? "";
      compiler.context = new EffectContext
      {
         in_point = point is not null, hook = hook, spec = point is null ? EffectHooks.find(hook) : null,
      };

      try
      {
         compiler.declare_before(handler.array("body") ?? [], holder);
         return compiler.range_of(expression);
      }
      catch (Exception error) when (error is EffectError or NullReferenceException or KeyNotFoundException or
                                       InvalidCastException or ArgumentException or InvalidOperationException)
      {
         return null;
      }
   }

   private bool declare_before(JsonArray body, object holder)
   {
      foreach (JsonObject one in body.objects())
      {
         if (ReferenceEquals(one, holder))
         {
            return true;
         }

         declare_from(one);

         if (body_keys.Any(key => one.array(key) is JsonArray inner && declare_before(inner, holder)))
         {
            return true;
         }
      }

      return false;
   }

   private void declare_from(JsonObject node)
   {
      switch (node.text("stmt"))
      {
         case "let":
            declare(node.text("name")!, node, static_kind(node["value"]) ?? INT, range_of(node["value"]));
            break;
         case "for":
            declare(node.text("var")!, node, BATTLER, new Bounds(0, MAX_BATTLERS - 1));
            break;
         case "ask":
            declare(node.text("into")!, node, INT, null);
            break;
         case "assign" when node.child("target")?.text("name") is string name && scope.find(name) is not null:
            scope.forget_range(name);
            break;
      }
   }
}
