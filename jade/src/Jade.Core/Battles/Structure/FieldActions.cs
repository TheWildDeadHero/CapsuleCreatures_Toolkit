using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>A field action as its page lists it.</summary>
internal sealed record FieldActionRow(string name, string label, string requires, string target, string target_name,
                                      bool asks, string prompt, string script, string ask_script);

/// <summary>The field actions of the structure: what a creature of the party can do outside battles.</summary>
internal static class FieldActions
{
   public const string REQUIRES = "requires";
   public const string TARGET = "target";
   public const string ASK = "ask";
   public const string PROMPT = "prompt";
   public const string SCRIPT = "script";
   public const string MENU = "none";
   private const string KEY = FieldCompiler.ACTIONS;
   private const string STATEMENT = "field_action";

   private static readonly string[] script_kinds = ["available"];
   private static readonly string[] game_kinds = ["flag", "var"];

   /// <summary>The list.</summary>
   public static readonly NamedList LIST = new(
      KEY, "field action", FieldCompiler.MAX_ACTIONS,
      project => FieldCompiler.read_actions(project.data_of(KEY).get(KEY), "structure"));

   /// <summary>The question of an action that states none.</summary>
   public static string default_prompt(string label) => $"Use {label}?";

   /// <summary>The rows of the page.</summary>
   public static List<FieldActionRow> rows(BattleProject project)
   {
      return LIST.all(project).Select(one =>
      {
         string name = one.text(Given.NAME)!;
         string label = StructureWords.shown(one.get("label", name));
         bool asks = Checks.is_true(one.get(ASK, true));
         (string kind, string target) = target_of(one);
         return new FieldActionRow(name, label, one.text(REQUIRES) ?? "", kind, target, asks,
                                   one.text(PROMPT) ?? default_prompt(label),
                                   StructureWords.shown(one.get(SCRIPT, "")),
                                   asks ? FieldCompiler.ASK_SCRIPT + name : "");
      }).ToList();
   }

   /// <summary>The names a kind of target can have.</summary>
   public static List<string> target_choices(BattleProject project, string kind)
   {
      return kind == MENU ? []
         : GameNames.of_world(project).GetValueOrDefault(kind, []).Concat(
            LIST.all(project).Select(target_of).Where(one => one.kind == kind).Select(one => one.name)).Distinct()
            .ToList();
   }

   /// <summary>The game's scripts.</summary>
   public static List<string> script_names(BattleProject project) => GameNames.of_scripts(project).scripts;

   /// <summary>The words a requirement can read.</summary>
   public static List<string> requirement_words(BattleProject project)
   {
      List<string> words = [];

      if (project.compile().battle is BattleInfo battle)
      {
         words = battle.growth_rules.scope.inputs.Keys.Where(name =>
                                                             !game_kinds.Any(kind => name.StartsWith(kind + ".")))
                       .Order(StringComparer.Ordinal).ToList();
         words.AddRange(battle.names[BattleKinds.MOVES].Select(FieldCompiler.move_word).Except(words)
                              .Order(StringComparer.Ordinal).ToList());
         words.AddRange(battle.names[BattleKinds.PASSIVES].Select(FieldCompiler.passive_word)
                              .Order(StringComparer.Ordinal));

         if (!words.Contains(FieldCompiler.PASSIVE))
         {
            words.Add(FieldCompiler.PASSIVE);
         }
      }

      DeclaredNames names = GameNames.of_scripts(project);
      return [.. words, .. names.flags.Select(name => $"flag.{name}"),
              .. names.variables.Select(name => $"var.{name}")];
   }

   /// <summary>What is wrong with a requirement, or null.</summary>
   public static string? problem_of(BattleProject project, string name, string text)
   {
      JsonObject structure = JsonValues.copy_object(project.structure.data);
      structure.named(KEY, name)?.put(REQUIRES, Given.is_filled(text) ? text : null);

      if (project.problem_of(project.options_for(null, null, structure)) is string problem)
      {
         return problem;
      }

      if (GameNames.of_expressions(project) is not DeclaredNames names)
      {
         return null;
      }

      List<GameReference> missing = FieldCompiler.references_of([text]).Where(
         one => !(one.kind == "flag" ? names.flags : names.variables).Contains(one.name)).ToList();
      return missing.Count == 0 ? null
         : $"a requirement reads {missing[0].kind}.{missing[0].name}, which the scripts do not declare";
   }

   /// <summary>Adds a field action.</summary>
   public static void add(BattleProject project, string name, string script, string target = MENU,
                          string? target_name = null, int? at = null)
   {
      name = LIST.check_name(project, name);
      LIST.check_room(project);
      JsonObject one = new() { [Given.NAME] = name };
      one.put(TARGET, target_value(target, target_name));
      one[SCRIPT] = check_script(script);
      LIST.insert(project, one, at);
   }

   /// <summary>Renames a field action; the scripts follow.</summary>
   public static List<string> rename(BattleProject project, string old, string name)
   {
      name = LIST.check_name(project, name, old);
      JsonObject one = LIST.entry(project, old);
      LIST.change(project, () => one[Given.NAME] = name);
      return ScriptUses.follow(project, STATEMENT, script_kinds, old, name);
   }

   /// <summary>Changes what a creature must have.</summary>
   public static void set_requires(BattleProject project, string name, string text)
   {
      text = text.Trim();

      if (problem_of(project, name, text) is string problem)
      {
         throw new DocumentError(problem);
      }

      LIST.set(project, name, REQUIRES, text.Length > 0 ? text : null);
   }

   /// <summary>Changes where it works.</summary>
   public static void set_target(BattleProject project, string name, string kind, string? target)
   {
      JsonObject one = LIST.entry(project, name);
      JsonObject? value = target_value(kind, target);
      LIST.change(project, () =>
      {
         one.Remove(TARGET);
         one.put(TARGET, value);
      });
   }

   /// <summary>Changes whether it asks first.</summary>
   public static void set_ask(BattleProject project, string name, bool asks)
   {
      LIST.set(project, name, ASK, asks, true);
   }

   /// <summary>Changes the question.</summary>
   public static void set_prompt(BattleProject project, string name, string prompt)
   {
      prompt = prompt.Trim();

      if (Checks.length(prompt) > FieldCompiler.MAX_PROMPT)
      {
         throw new DocumentError($"a prompt is at most {FieldCompiler.MAX_PROMPT} letters");
      }

      LIST.set(project, name, PROMPT, prompt.Length > 0 ? prompt : null);
   }

   /// <summary>Changes the script it starts.</summary>
   public static void set_script(BattleProject project, string name, string script)
   {
      LIST.set(project, name, SCRIPT, check_script(script));
   }

   /// <summary>The creatures of a party with the moves they know, for previews.</summary>
   public static List<JsonObject> party_records(BattleProject project, string party)
   {
      JsonObject given = project.battle.data.named(BattleKinds.PARTIES, party) ??
         throw new DocumentError($"no party {JsonText.repr(party)}");
      return given.objects("members").Select(member =>
      {
         long level = member.integer("level", 1);
         JsonObject? species = project.battle.data.objects(BattleKinds.SPECIES)
                                      .FirstOrDefault(one => Equals(one.get(Given.NAME), member.get("species")));
         IEnumerable<object?> moves = member.array("moves")?.Where(move => move is string) ??
            (species?.array("learnset") ?? []).OfType<JsonArray>()
            .Where(one => one is [long at, _] && at <= level).Select(one => one[1]);
         return new JsonObject
         {
            ["species"] = member.get("species"), ["level"] = level, ["moves"] = new JsonArray(moves),
         };
      }).ToList();
   }

   private static (string kind, string name) target_of(JsonObject one)
   {
      return one.child(TARGET) is { Count: 1 } target
         ? (target.GetAt(0).Key, StructureWords.shown(target.GetAt(0).Value)) : (MENU, "");
   }

   private static JsonObject? target_value(string kind, string? name)
   {
      Asked.choice(kind, FieldCompiler.TARGETS, TARGET);
      return kind == MENU ? null
         : Given.is_filled(name) ? new JsonObject { [kind] = name.Trim() }
            : throw new DocumentError($"a {kind} target needs a name");
   }

   private static string check_script(string script)
   {
      return Given.is_filled(script) ? script.Trim()
         : throw new DocumentError("a field action needs the script it runs");
   }
}
