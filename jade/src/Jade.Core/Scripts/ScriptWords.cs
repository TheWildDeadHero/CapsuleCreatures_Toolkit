using Jade.Core.Compilers.Scripts;
using Jade.Core.Text;

namespace Jade.Core.Scripts;

/// <summary>The words of the script language as the editor offers them: what may follow a text, and examples.</summary>
public static class ScriptWords
{
   /// <summary>The kind of names the world's sets of changed cells have (`override apply NAME`).</summary>
   internal const string OVERRIDES = "override";

   private const string OPERATOR_TO_SCRIPT = "->";
   private const int SECOND = 2;

   private static readonly HashSet<string> declaration_only =
   [
      "flag", "var", "const", "native", "script", "map_scripts", "of", "else", "case", "default", "not", "game",
      "cancel", "waits", "value", "yes", "no", "true", "false", "self", "player",
   ];

   private static readonly HashSet<string> object_statements =
   [
      "move", "face", "hide", "show", "route", "wait_moves", "place", "remove", "visible", "set_template",
   ];

   private static readonly string[] field_words = ["field_effect", "field_action", "flight", "darkness", "escape"];

   /// <summary>An example of each statement, for "Insert statement".</summary>
   public static IReadOnlyDictionary<string, string> templates { get; } = new OrderedDictionary<string, string>
   {
      ["lock"] = "lock all;", ["release"] = "release all;", ["wait_msg"] = "wait_msg;", ["wait_state"] = "wait_state;",
      ["remove"] = "remove 1;", ["visible"] = "visible 1 off;", ["set_template"] = "set_template 1 pos 3 4;",
      ["door"] = "door open 1 2;", ["weather"] = "weather set 3;", ["fade"] = "fade to_black speed 2;",
      ["set_metatile"] = "set_metatile 1 2 5 1;", ["respawn"] = "respawn 1;",
      ["set_warp"] = "set_warp dynamic town 1 2;", ["sound"] = "sound se 9;", ["wait_sound"] = "wait_sound se;",
      ["mart"] = "mart shop_list;", ["msg"] = "msg \"Hello\" nowait;", ["msgbox"] = "msgbox npc \"Hello\";",
      ["call"] = "call other loose;", ["warp"] = "warp town 1 2 nowait;", ["wait_moves"] = "wait_moves last;",
      ["route"] = "route 1 walk_up nowait;", ["override"] = "override apply SET_NAME;",
      ["face"] = "face selected opposite_player;",
   };

   /// <summary>The words that may follow a text.</summary>
   /// <param name="text">The source up to the cursor.</param>
   /// <param name="names">The declared names by kind, as <see cref="ScriptCheck.names"/> gives them.</param>
   public static IReadOnlyList<string> completions(
      string text, IReadOnlyDictionary<string, IReadOnlyList<string>> names)
   {
      ScriptContext context = ScriptContext.at_end(text);
      return candidates(context, names).Distinct()
                                       .Where(word => word.StartsWith(context.partial, StringComparison.Ordinal) &&
                                                      word != context.partial).ToList();
   }

   /// <summary>What the word at a place of a source does: the steps of move routes, else null.</summary>
   /// <param name="before">The source up to the word.</param>
   /// <param name="word">The word.</param>
   public static string? help(string before, string word)
   {
      return ScriptContext.at_end(before).kind == ScriptPlaceKind.Route ? RouteHelp.of(word) : null;
   }

   /// <summary>Every word the language gives a meaning, in the order the editor lists them.</summary>
   public static IReadOnlyList<string> keywords()
   {
      ScriptVmTable vm = ScriptVmTable.of_engine();
      return vm.keywords.Order(PythonText.order).Concat(statements()).Concat(declarations()).Concat(trigger_kinds())
               .Concat(kinds().Values.SelectMany(words => words))
               .Concat(RouteHelp.STEPS.SelectMany(step => step.Value.Prepend(step.Key)))
               .Concat(ScriptLanguage.OBJECT_WORDS.Keys).Concat(vm.lifetimes).Append("glitch").Distinct()
               .Where(ScriptContext.is_name).ToList();
   }

   /// <summary>The words that may follow each statement's first one.</summary>
   internal static OrderedDictionary<string, List<string>> kinds()
   {
      ScriptVmTable vm = ScriptVmTable.of_engine();
      return new OrderedDictionary<string, List<string>>
      {
         ["door"] = [.. vm.words("DoorOp")], ["weather"] = [.. vm.words("WeatherOp")],
         ["fade"] = [.. vm.words("FadeOp"), "speed", "swap"], ["set_warp"] = [.. vm.words("WarpSlot")],
         ["sound"] = [.. vm.words("SoundOp")], ["wait_sound"] = [.. vm.words("SoundWait")],
         ["set_template"] = [.. vm.words("TemplateOp")], ["msgbox"] = [.. ScriptLanguage.MSGBOX_KINDS],
         ["msg"] = [.. ScriptLanguage.MSG_FLAGS.Keys], ["warp"] = [.. vm.words("Transition"), "nowait"],
         ["override"] = [.. ScriptLanguage.OVERRIDE_KINDS.Order(StringComparer.Ordinal)],
         ["face"] = [.. ScriptLanguage.DIRECTIONS, .. ScriptLanguage.FACE_WORDS.Keys], ["call"] = ["loose"],
         ["lock"] = ["all"], ["release"] = ["all"], ["visible"] = ["on", "off"],
         ["route"] = ["repeat", "skip", "nowait"], ["field_effect"] = [.. vm.words("FieldEffectOp")],
         ["field_action"] = [.. vm.words("FieldActionOp")], ["flight"] = [.. vm.words("FlightOp")],
      };
   }

   /// <summary>The words a statement may start with.</summary>
   internal static List<string> statements()
   {
      ScriptVmTable vm = ScriptVmTable.of_engine();
      return vm.keywords.Where(word => !declaration_only.Contains(word) && !vm.lifetimes.Contains(word) &&
                                       !ScriptLanguage.TYPES.ContainsKey(word)).Order(PythonText.order)
               .Concat(ScriptLanguage.PORT_WORDS).Concat(field_words).Distinct().ToList();
   }

   /// <summary>The words a declaration may start with.</summary>
   internal static List<string> declarations()
   {
      return ["flag", "var", "const", "native", "script", "map_scripts", "when", "movement", "mart", "step"];
   }

   private static IReadOnlyList<string> trigger_kinds() => ScriptVmTable.of_engine().words("TriggerKind");

   private static IEnumerable<string> candidates(ScriptContext context,
                                                 IReadOnlyDictionary<string, IReadOnlyList<string>> names)
   {
      return context.kind switch
      {
         ScriptPlaceKind.Top => for_declaration(context.words),
         ScriptPlaceKind.Mart => named("const"),
         ScriptPlaceKind.MapScripts => for_trigger(context.words),
         ScriptPlaceKind.Route => for_step(context.words),
         _ => for_statement(context.words),
      };

      IEnumerable<string> named(string kind) => names.GetValueOrDefault(kind) ?? [];

      IEnumerable<string> for_trigger(IReadOnlyList<string> words)
      {
         return words switch
         {
            [] => trigger_kinds(),
            [.., OPERATOR_TO_SCRIPT] => named("script"),
            [string first, ..] when ScriptLanguage.CONDITION_KINDS.Contains(first) =>
               ["flag", "var", OPERATOR_TO_SCRIPT, .. named("const")],
            _ => [OPERATOR_TO_SCRIPT],
         };
      }

      IEnumerable<string> for_step(IReadOnlyList<string> words)
      {
         return words switch
         {
            [] => RouteHelp.STEPS.Keys,
            ["set" or "clear", ..] => named("flag"),
            ["step", ..] => named("step"),
            [string only] => RouteHelp.STEPS.GetValueOrDefault(only) ?? [],
            _ => [],
         };
      }

      IEnumerable<string> for_statement(IReadOnlyList<string> words)
      {
         if (words.Count == 0)
         {
            return statements().Concat(templates.Keys);
         }

         string first = words[0];
         OrderedDictionary<string, List<string>> following = kinds();
         List<string> given = following.GetValueOrDefault(first) ?? [];

         if (first is "call" or "goto")
         {
            return words.Count == 1 ? named("script") : given;
         }

         if (words is [.., string before, "("])
         {
            return before is "flag" or "var" or "script" ? named(before) : [];
         }

         if (first == OVERRIDES)
         {
            return words.Count switch { 1 => given, SECOND => named(OVERRIDES), _ => [] };
         }

         if (words.Count == 1 && first == "mart")
         {
            return named("mart");
         }

         if (words.Count == 1 && object_statements.Contains(first))
         {
            return ["self", "player", .. ScriptLanguage.OBJECT_WORDS.Keys, .. named("const")];
         }

         if (words.Count == SECOND && first == "route")
         {
            return named("movement").Prepend("{");
         }

         if (first == "set_warp" && words.Count == SECOND || first == "warp" && words.Count == 1)
         {
            return named("map");
         }

         return first is "if" or "while" or "set" or "clear" ? ["flag", "var", .. named("const")]
            : given.Concat(named("const"));
      }
   }

   private static IEnumerable<string> for_declaration(IReadOnlyList<string> words)
   {
      return words switch
      {
         [] => declarations(),
         ["when", ..] => ["not", "game", "glitch"],
         ["flag" or "var", _] => [":"],
         ["flag", _, .., ":"] => ScriptVmTable.of_engine().lifetimes,
         ["var", _, .., ":"] => ScriptLanguage.TYPES.Keys,
         ["var", _, .., string type] when ScriptLanguage.TYPES.ContainsKey(type) => ScriptVmTable.of_engine().lifetimes,
         _ => [],
      };
   }
}
