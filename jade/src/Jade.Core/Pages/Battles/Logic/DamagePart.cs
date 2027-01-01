using Jade.Core.Battles;
using Jade.Core.Battles.Previews;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Documents;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Logic;

/// <summary>Works out a hit and shows every step of it.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class DamagePart(BattlePanel panel)
{
   private const string SPECIES_FIRST = "(species' first)";
   private const string SAME = "same";
   private const long USUAL_LEVEL = 50;
   private const int MAX_ROLL = 255;

   private BattlerChoice attacker = new() { species = "", level = USUAL_LEVEL };
   private BattlerChoice defender = new() { species = "", level = 0 };
   private HitChoice? hit;

   /// <summary>The choices, the damage and the steps.</summary>
   public Node node(BattleProject battle)
   {
      (BattleInfo? compiled, string? problem) = battle.compile();

      if (compiled is null)
      {
         return new Label($"No result: {problem}", TextStyle.Error) { selectable = true };
      }

      if (compiled.species.Count == 0 || DamageTrace.moves_of(compiled).Count == 0)
      {
         return new Label("A hit needs a species and a move that does damage.");
      }

      fit(battle, compiled);
      return Fields.column(choices(battle, compiled), result(battle));
   }

   private static string? known(IReadOnlyList<string> names, string? value) => value is not null
      && names.Contains(value)
      ? value : null;

   private void fit(BattleProject battle, BattleInfo compiled)
   {
      List<string> species = compiled.names["species"].ToList();
      List<string> moves = DamageTrace.moves_of(compiled);
      string move = known(moves, hit?.move) ?? moves[0];
      (Bounds offense, Bounds defense) = DamageTrace.stages_of(compiled, move);
      long most = LevelRules.most(battle);
      attacker = fitted(battle, compiled, attacker, offense) with
      {
         species = known(species, attacker.species) ?? species[0], level = Math.Clamp(attacker.level, 1, most),
      };
      defender = fitted(battle, compiled, defender, defense) with
      {
         species = known(species, defender.species) ?? species[Math.Min(1, species.Count - 1)],
         level = Math.Clamp(defender.level, 0, most),
      };
      hit = new HitChoice(attacker, defender, move)
      {
         roll = hit?.roll ?? 0, is_critical = hit?.is_critical ?? false, is_spread = hit?.is_spread ?? false,
         weather = known(compiled.names["weathers"], hit?.weather),
      };
   }

   private static BattlerChoice fitted(BattleProject battle, BattleInfo compiled, BattlerChoice one, Bounds stages)
   {
      OrderedDictionary<string, long> inputs = Record.stat_inputs(battle);
      return one with
      {
         trait = known(compiled.names["traits"], one.trait), passive = known(compiled.names["passives"], one.passive),
         status = known(compiled.names["statuses"], one.status), item = known(compiled.names["items"], one.item),
         volatiles = one.volatiles.Where(compiled.names["volatiles"].Contains).ToList(),
         side_conditions = one.side_conditions.Where(compiled.names["side_conditions"].Contains).ToList(),
         gene = Math.Min(one.gene, inputs.GetValueOrDefault("gene")),
         training = Math.Min(one.training, inputs.GetValueOrDefault("training")), stage = stages.clamp(one.stage),
      };
   }

   private Row choices(BattleProject battle, BattleInfo compiled)
   {
      string species = Terms.word(battle, "species");
      string level = Terms.word(battle, "level");
      (Bounds offense, Bounds defense) = DamageTrace.stages_of(compiled, hit!.move);
      OrderedDictionary<string, long> inputs = Record.stat_inputs(battle);
      return Fields.row(
      [
         Fields.choice($"Attacker {species}", compiled.names["species"], attacker.species,
                       name => set(attacker with { species = name })),
         Fields.choice($"Defender {species}", compiled.names["species"], defender.species,
                       name => set_defender(defender with { species = name })),
         Fields.choice(Terms.word(battle, "move"), DamageTrace.moves_of(compiled), hit.move,
                       name => take(hit with { move = name })),
         Fields.number(level, attacker.level, 1, LevelRules.most(battle),
                       value => set(attacker with { level = value })),
         new NumberField($"Defender {level}", defender.level == 0 ? null : defender.level, 1, LevelRules.most(battle),
                         value => set_defender(defender with { level = (long)value }))
         {
            clear = () => set_defender(defender with { level = 0 }), placeholder = SAME,
         },
         Fields.number("Roll", hit.roll, 0, MAX_ROLL, value => take(hit with { roll = value })),
         optional("weather", "weathers", hit.weather, name => take(hit with { weather = name })),
         optional("status", "statuses", attacker.status, name => set(attacker with { status = name })),
         optional("passive", "passives", attacker.passive, name => set(attacker with { passive = name }),
                  SPECIES_FIRST),
         optional("item", "items", attacker.item, name => set(attacker with { item = name })),
         optional("trait", "traits", attacker.trait, name => set(attacker with { trait = name })),
         optional("trait", "traits", defender.trait, name => set_defender(defender with { trait = name }), Fields.NONE,
                  "Defender "),
         .. inputs.TryGetValue("gene", out long genes)
            ? [Fields.number(Terms.word(battle, "genes"), attacker.gene, 0, genes, set_genes)] : (Node[])[],
         .. inputs.TryGetValue("training", out long training)
            ? [Fields.number(Terms.word(battle, "training"), attacker.training, 0, training, set_training)]
               : (Node[])[],
         Fields.number("HP %", attacker.hp_percent, 1, Checks.PERCENT,
                       value => set(attacker with { hp_percent = value })),
         Fields.number("Offense stage", attacker.stage, offense.low, offense.high,
                       value => set(attacker with { stage = value })),
         Fields.number("Defense stage", defender.stage, defense.low, defense.high,
                       value => set_defender(defender with { stage = value })),
         condition("Attacker volatile", "volatiles", attacker.volatiles,
                   names => set(attacker with { volatiles = names })),
         condition("Defender volatile", "volatiles", defender.volatiles,
                   names => set_defender(defender with { volatiles = names })),
         condition("Attacker side", "side_conditions", attacker.side_conditions,
                   names => set(attacker with { side_conditions = names })),
         condition("Defender side", "side_conditions", defender.side_conditions,
                   names => set_defender(defender with { side_conditions = names })),
         Fields.number("Defender side battlers", (long)defender.active, 1, TurnCompiler.MAX_POSITIONS,
                       value => set_defender(defender with { active = (int)value })),
         new Check("Critical hit", hit.is_critical, value => take(hit with { is_critical = value })),
         new Check("Spread", hit.is_spread, value => take(hit with { is_spread = value })),
      ]);

      Choice optional(string concept, string list, string? value, Action<string?> set, string none = Fields.NONE,
                      string before = "")
      {
         return Fields.optional_choice(before + Terms.word(battle, concept), compiled.names[list], value, set, none);
      }

      Choice condition(string label, string list, IReadOnlyList<string> value, Action<IReadOnlyList<string>> set)
      {
         return Fields.optional_choice(label, compiled.names[list], value.FirstOrDefault(),
                                       name => set(name is null ? [] : [name]));
      }
   }

   private void set_genes(long value)
   {
      attacker = attacker with { gene = value };
      set_defender(defender with { gene = value });
   }

   private void set_training(long value)
   {
      attacker = attacker with { training = value };
      set_defender(defender with { training = value });
   }

   private void set(BattlerChoice value)
   {
      attacker = value;
      panel.refresh();
   }

   private void set_defender(BattlerChoice value)
   {
      defender = value;
      panel.refresh();
   }

   private void take(HitChoice value)
   {
      hit = value;
      panel.refresh();
   }

   private Node result(BattleProject battle)
   {
      DamageTrace made;

      try
      {
         made = DamageTrace.of(battle, defender.level > 0 ? hit!
                                  : hit! with { defender = defender with { level = attacker.level } });
      }
      catch (DocumentError error)
      {
         return new Label($"No result: {error.Message}", TextStyle.Error) { key = "damage", selectable = true };
      }

      string decided = made.decisive is null ? "" : $" (decisive type tier {made.decisive}: no pipeline runs)";
      string typed = made.hit_type == made.own_type ? ""
         : $"; hits as {made.hit_type} (move_type point; its own type: {made.own_type})";
      return Fields.column(
         new Label($"Damage {made.damage}{decided}{typed}", TextStyle.Heading) { key = "damage", selectable = true },
         Fields.note("Inputs: " + string.Join(", ", made.inputs.Select(one => $"{one.Key} {one.Value}"))),
         Fields.table(["Step", "Variable", "Before", "Value", "What it does"],
                      made.steps.Select(IReadOnlyList<string> (one) =>
                         [$"{one.index}", one.variable, $"{one.before}", $"{one.value}", one.text])));
   }
}
