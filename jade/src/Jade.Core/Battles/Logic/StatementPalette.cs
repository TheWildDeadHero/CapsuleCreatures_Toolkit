using Jade.Core.Compilers.Effects;
using Jade.Core.Json;

namespace Jade.Core.Battles.Logic;

/// <summary>A statement to start from.</summary>
/// <param name="group">Its group.</param>
/// <param name="label">What the palette calls it.</param>
/// <param name="text">Its text, or null when the battle has nothing it could name.</param>
internal sealed record StatementTemplate(string group, string label, string? text);

/// <summary>The statements the palette offers.</summary>
internal static class StatementPalette
{
   private const string MORE = "More actions";
   private const string MOVE_RESOURCES = "move_resources";

   private static readonly IReadOnlyList<(string group, IReadOnlyList<(string label, string text)> entries)> groups =
   [
      ("Control",
      [
         ("if", "if holder.alive {}"), ("if / else", "if holder.alive {} else {}"), ("chance", "chance 1/2 {}"),
         ("odds", "if odds(1, 2) {}"), ("repeat", "repeat 2 max 2 {}"), ("for each", "for each in foes(holder) {}"),
      ]),
      ("Values", [("let", "let n = 0;"), ("assign", "holder.counter({volatiles}) = 1;")]),
      ("Actions",
      [
         ("damage", "damage;"), ("damage_hp", "damage_hp target 1;"), ("heal", "heal holder 1;"),
         ("inflict", "inflict target {statuses};"), ("cure", "cure holder;"), ("stage", "stage target {stages} -1;"),
         ("volatile on", "vol_on target {volatiles};"), ("volatile off", "vol_off target {volatiles};"),
         ("weather", "weather {weathers} 5;"), ("switch", "switch holder;"), ("lock", "lock user;"),
         ("unlock", "unlock user;"), ("use move", "use_move user {moves};"), ("consume item", "consume_item holder;"),
         ("set types", "set_types holder {types};"), ("restore", "restore holder {resources};"),
         ("raise", "raise holder {move_resources} 1;"), ("stage (silent)", "stage target {stages} -1 silent;"),
         ("reset stages", "reset_stages target;"), ("delay", "delay target dealt 2;"), ("reward", "reward 1;"),
         ("end battle", "end_battle;"), ("delay hit", "delay_hit target 2 {delayed_hits};"),
         ("use move unless", "use_move user user.targeted_by unless {move_flags};"),
      ]),
      ("Results",
      [
         ("modify", "modify by 1.5;"), ("immune", "immune;"), ("block", "block;"), ("absorb", "absorb;"),
         ("stop", "stop;"), ("fail", "fail;"), ("return", "return;"), ("yield", "yield;"),
         ("ask", "ask switch_target holder into picked;"),
      ]),
      ("Presentation",
      [
         ("text", "text {texts};"), ("say", "say {messages} at holder;"), ("announce", "announce;"),
         ("cue", "cue {cues};"),
      ]),
      ("Growth",
      [
         ("form", "form holder {forms};"), ("transform", "transform holder;"), ("train", "train holder {stats} 1;"),
      ]),
      ("Field",
      [
         ("start field effect", "field_effect start {field_effects} 100;"), ("encounter rate", "encounter_rate 3 2;"),
         ("encounter levels", "encounter_levels 1 1;"), ("level bias", "encounter_level_bias 1;"),
         ("skip below", "encounter_skip_below holder.level;"), ("prefer type", "encounter_type {types} 1 2;"),
         ("reroll", "encounter_reroll;"), ("step effect runs", "if field.step_effect == {step_effects} {}"),
         ("lose resource", "holder.resource({resources}) -= 1;"),
      ]),
      ("Combination",
      [
         ("method runs", "if field.combine_method == {combine_methods} {}"),
         ("item given", "if field.combine_item({combine_items}) == {items} {}"),
         ("inherit", "inherit {roles} from input.1;"), ("inherit pick", "inherit_pick {roles} 3;"),
         ("inherit odds", "inherit_odds {roles} from input.1 1 2;"), ("inherit add", "inherit_add {roles} 1;"),
         ("refuse", "fail;"),
      ]),
   ];

   /// <summary>The statements to start from, with names of the battle in them.</summary>
   public static List<StatementTemplate> all(BattleProject project)
   {
      OrderedDictionary<string, List<string>> names = LogicNames.lists(project);
      names[MOVE_RESOURCES] = project.merged().objects("resources").Where(one => one.text("scope") == "move")
         .Select(one => one.text(Given.NAME)).OfType<string>().ToList();
      HashSet<string> covered = groups.SelectMany(group => group.entries)
         .Select(one => one.text.Split(' ')[0].TrimEnd(';')).ToHashSet();
      List<(string, string)> more = EffectActions.ALL.Values.Where(one => !covered.Contains(one.name))
         .Select(one => (one.name.Replace('_', ' '), start_of(one))).ToList();
      return groups.Append((MORE, more)).SelectMany(
         group => group.Item2.Select(one => new StatementTemplate(group.Item1, one.Item1, filled(one.Item2, names))))
         .ToList();
   }

   private static string? filled(string template, OrderedDictionary<string, List<string>> names)
   {
      string text = template;

      foreach ((string key, List<string> list) in names)
      {
         string slot = "{" + key + "}";

         if (!text.Contains(slot, StringComparison.Ordinal))
         {
            continue;
         }

         if (list.Count == 0)
         {
            return null;
         }

         text = text.Replace(slot, EffectFormatter.format_id(list[0]));
      }

      return text;
   }

   private static string start_of(ActionSpec action)
   {
      IEnumerable<string> parts = action.parts.Select(part => part.kind switch
      {
         PartKind.Subject => " holder", PartKind.Side => " side(holder)", PartKind.Id => " {" + part.list + "}",
         PartKind.Expression or PartKind.Expressions => " 1", _ => "",
      });
      return action.name + string.Concat(parts) + ";";
   }
}
