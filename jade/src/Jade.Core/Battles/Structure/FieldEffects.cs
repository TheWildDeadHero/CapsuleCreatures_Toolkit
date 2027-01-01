using Jade.Core.Battles.Logic;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Effects;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>A field effect as its page lists it.</summary>
internal sealed record FieldEffectRow(string name, string label, string unit, string stack, string expiry,
                                      bool persists, string variable, string end_script, List<string> users);

/// <summary>The field effects of the structure: what lasts some steps or minutes outside battles.</summary>
internal static class FieldEffects
{
   public const string UNIT = "unit";
   public const string STACK = "stack";
   public const string EXPIRY = "expiry";
   public const string PERSISTS = "persists";
   public const long DEFAULT_AMOUNT = 100;
   public const long MAX_AMOUNT = Checks.U16_MAX;
   public const string USE_HOOK = "use_field";
   private const string RENAME = "Rename field effect";
   private const string STATEMENT = "field_effect";
   private const string START = "start";
   private const string ITEM = "item";
   private const string HANDLERS = "handlers";
   private const string BODY = "body";

   private static readonly string[] logic_lists = [FieldCompiler.EFFECTS];
   private static readonly string[] script_kinds = [START, "active", "remaining"];

   /// <summary>The list.</summary>
   public static readonly NamedList LIST = new(
      FieldCompiler.EFFECTS, "field effect", FieldCompiler.MAX_EFFECTS,
      project => FieldCompiler.compile_effects(project.data_of(FieldCompiler.EFFECTS).get(FieldCompiler.EFFECTS),
                                               "structure"));

   /// <summary>The rows of the page.</summary>
   public static List<FieldEffectRow> rows(BattleProject project)
   {
      return LIST.all(project).Select(one =>
      {
         string name = one.text(Given.NAME)!;
         string? expiry = one.text(EXPIRY);
         return new FieldEffectRow(name, StructureWords.shown(one.get("label", name)),
                                   StructureWords.shown(one.get(UNIT, "")),
                                   StructureWords.shown(one.get(STACK, FieldCompiler.STACKS[0])), expiry ?? "",
                                   Checks.is_true(one.get(PERSISTS, true)), FieldCompiler.EFFECT_VARIABLE + name,
                                   expiry is null ? "" : FieldCompiler.END_SCRIPT + name, users(project, name));
      }).ToList();
   }

   /// <summary>The logic that names a field effect.</summary>
   public static List<string> users(BattleProject project, string name)
   {
      return LogicReferences.per_owner(LogicReferences.follow(project, logic_lists, name));
   }

   /// <summary>Adds a field effect.</summary>
   public static void add(BattleProject project, string name, string? unit = null, int? at = null)
   {
      name = LIST.check_name(project, name);
      unit = Asked.choice(unit ?? FieldCompiler.UNITS[0], FieldCompiler.UNITS, UNIT);
      LIST.check_room(project);
      LIST.insert(project, new JsonObject { [Given.NAME] = name, [UNIT] = unit }, at);
   }

   /// <summary>Takes a field effect away.</summary>
   public static void remove(BattleProject project, string name)
   {
      LIST.entry(project, name);
      List<string> found = users(project, name);

      if (found.Count > 0)
      {
         throw new DocumentError($"field effect {JsonText.repr(name)} is used by {string.Join(", ", found)}");
      }

      LIST.remove(project, name);
   }

   /// <summary>Renames a field effect; what names it follows.</summary>
   public static List<string> rename(BattleProject project, string old, string name)
   {
      name = LIST.check_name(project, name, old);
      JsonObject one = LIST.entry(project, old);
      List<string> places = [];
      LIST.change(project, () =>
      {
         one[Given.NAME] = name;
         places.AddRange(LogicReferences.follow(project, logic_lists, old, name, RENAME));
      });
      return
      [
         .. places,
         .. ScriptUses.follow(project, STATEMENT, script_kinds, old, name,
                              [(FieldCompiler.EFFECT_VARIABLE + old, FieldCompiler.EFFECT_VARIABLE + name),
                                 (FieldCompiler.END_SCRIPT + old, FieldCompiler.END_SCRIPT + name)]),
      ];
   }

   /// <summary>Changes what it counts.</summary>
   public static void set_unit(BattleProject project, string name, string unit)
   {
      LIST.set(project, name, UNIT, Asked.choice(unit, FieldCompiler.UNITS, UNIT));
   }

   /// <summary>Changes what starting it again does.</summary>
   public static void set_stack(BattleProject project, string name, string stack)
   {
      LIST.set(project, name, STACK, Asked.choice(stack, FieldCompiler.STACKS, STACK), FieldCompiler.STACKS[0]);
   }

   /// <summary>Changes the message of its end.</summary>
   public static void set_expiry(BattleProject project, string name, string message)
   {
      message = message.Trim();

      if (Checks.length(message) > FieldCompiler.MAX_EXPIRY)
      {
         throw new DocumentError($"an expiry message is at most {FieldCompiler.MAX_EXPIRY} letters");
      }

      LIST.set(project, name, EXPIRY, message.Length > 0 ? message : null);
   }

   /// <summary>Changes whether a saved game keeps it.</summary>
   public static void set_persists(BattleProject project, string name, bool persists)
   {
      LIST.set(project, name, PERSISTS, persists, true);
   }

   /// <summary>The field effect an item starts and for how long, or null.</summary>
   public static (string effect, string amount)? of_item(BattleProject project, string item)
   {
      if (!LogicOwners.has(project, ITEM, item))
      {
         return null;
      }

      return (from handler in LogicOwners.tree_of(project, id_of(item)).objects(HANDLERS)
              where handler.text("on") == USE_HOOK
              from statement in handler.objects(BODY)
              where is_start(statement)
              select ((string, string)?)(StructureWords.shown(statement.get("effect")),
                                         EffectFormatter.format_expression(statement.get("amount"))))
         .FirstOrDefault();
   }

   /// <summary>Lets an item start a field effect.</summary>
   public static void set_of_item(BattleProject project, string item, string effect, long amount,
                                  string label = "Item field effect")
   {
      LIST.entry(project, effect);

      if (amount is < 1 or > MAX_AMOUNT)
      {
         throw new DocumentError($"a field effect runs 1 to {MAX_AMOUNT} steps or minutes (got {amount})");
      }

      LIST.change(project, () =>
      {
         Content.Inventory.need_hook(project, item, USE_HOOK);

         if (!LogicOwners.has(project, ITEM, item))
         {
            LogicOwners.add(project, ITEM, item, null, label);
         }

         LogicOwners.change(project, id_of(item), label, tree =>
         {
            JsonObject statement = EffectParser.parse_statement(
               $"{STATEMENT} {START} {EffectFormatter.format_id(effect)} {amount};");
            JsonArray handlers = tree.array_or_new(HANDLERS);

            if (handlers.objects().FirstOrDefault(one => one.text("on") == USE_HOOK) is not JsonObject handler)
            {
               handlers.Add(new JsonObject { ["on"] = USE_HOOK, [BODY] = new JsonArray([statement]) });
               return;
            }

            JsonObject stub = EffectParser.parse_statement(Content.Inventory.NEW_USE_BODY);
            handler[BODY] = new JsonArray(handler.objects(BODY).Where(
               one => !JsonValues.same(one, stub) && !is_start(one)).Append(statement));
         });
      });
   }

   private static string id_of(string item) => $"{ITEM}:{item}";

   private static bool is_start(JsonObject statement)
   {
      return statement.text("stmt") == STATEMENT && statement.text("mode") == START;
   }
}
