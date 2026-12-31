using Jade.Core.Battles;
using Jade.Core.Battles.Previews;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>Eggs and nurseries.</summary>
internal sealed class NurseryPanel : BattlePanel
{
   private const string NOTE =
      "An egg is an ordinary record with its egg role set and a hatch counter role holding the steps left; a method " +
      "delivering eggs seeds the counter with the species' hatch cycles times its steps a cycle. Each run of the egg " +
      "step effect takes its steps off every egg in the party (the `hatch` hook may change that) and an egg at 0 " +
      "hatches, running the hatch script. A nursery holds records its method (kind nursery) checks on each run of " +
      "the " +
      "check step effect; scripts name one with `in NAME`, and mean the first one without it. Every system that uses " +
      "records refuses eggs unless its flag below allows them.";

   private const int CHECK_COLUMN = 2;

   private static readonly long[] fee_levels = [1, 5, 10];

   private static readonly OrderedDictionary<string, string> egg_labels = new()
   {
      ["role"] = "Egg role", ["counter"] = "Hatch counter", ["cycles_field"] = "Hatch cycles field",
      ["step_effect"] = "Egg cycle (step effect)", ["hatch_script"] = "Hatch script",
      ["sprite_field"] = "Egg look field",
   };

   private static readonly string[] optional = ["hatch_script", "sprite_field"];

   private readonly EntryPart nurseries;

   /// <summary>Makes the panel.</summary>
   public NurseryPanel(BattlePage page) : base(page)
   {
      nurseries = new EntryPart(this, "nursery", Nurseries.names)
      {
         add = (battle, name) =>
         {
            (string method, string check) = Nurseries.nursery_defaults(battle);
            Nurseries.add(battle, name, method, check);
         },
         remove = Nurseries.remove, rename = (battle, old, name) => Nurseries.rename(battle, old, name),
         move = Nurseries.move, tip = (_, _) => "Scripts that name no nursery mean the first",
      };
   }

   /// <inheritdoc/>
   public override string id => "nursery";

   /// <inheritdoc/>
   public override string title => "Nursery";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      return new Column(
         Fields.note(NOTE),
         new Split(true,
                   new Column(new Scroll(eggs(battle)) { weight = 1 }, nursery_box(battle)) { weight = 1 },
                   new Scroll(refusals(battle)) { weight = 1 }) { weight = 1 });
   }

   private Group eggs(BattleProject battle)
   {
      OrderedDictionary<string, string>? row = Nurseries.egg_row(battle);
      return Fields.group(
         "Eggs",
         new Check("The game has eggs", row is not null, is_on => edit(is_on ? "Eggs" : "No eggs", () =>
         {
            if (is_on)
            {
               (string role, string counter, string cycles, string step) = Nurseries.egg_defaults(project);
               Nurseries.enable_eggs(project, role, counter, cycles, step);
            }
            else
            {
               Nurseries.disable_eggs(project);
            }
         })),
         row is null ? new Label("No eggs: no method may deliver eggs.") : egg_form(battle, row));
   }

   private Column egg_form(BattleProject battle, OrderedDictionary<string, string> row)
   {
      void set(string key, string? value) => edit($"Eggs {key}", () => Nurseries.set_egg(project, key, value));

      List<string> choices(string key) => key switch
      {
         "role" or "counter" => Nurseries.role_choices(battle),
         "cycles_field" or "sprite_field" => SpeciesFields.names(battle),
         "step_effect" => StepEffects.LIST.names(battle),
         _ => FieldActions.script_names(battle),
      };

      List<string> methods = Nurseries.egg_methods(battle).Select(one =>
                                                                  $"{one.name} ({one.steps} steps a cycle)").ToList();
      return Fields.column(
      [
         .. egg_labels.Select(one => optional.Contains(one.Key)
            ? Fields.optional_choice(one.Value, choices(one.Key), row[one.Key].Length > 0 ? row[one.Key] : null,
                                     value => set(one.Key, value))
            : Fields.choice(one.Value, choices(one.Key), row[one.Key], value => set(one.Key, value))),
         new TextField("Egg name", row["name"], text => set("name", text)),
         new TextField("Egg sprite", row["sprite"], text => set("sprite", text))
         { placeholder = "sprite:NAME (none: the game draws eggs)" },
         new Label($"Methods delivering eggs: {Fields.listed(methods)}. The counter holds up to " +
                   $"{Record.role_max(battle, row["counter"])} steps; the hatch script reads " +
                   $"{NurseryCompiler.EGG_MEMBER} (the egg's party slot).") { selectable = true },
      ]);
   }

   private Column nursery_box(BattleProject battle)
   {
      bool is_on = Nurseries.all(battle).Count > 0;
      return new Column(
         new Label("Nurseries", TextStyle.Heading),
         new Check("The game has a nursery", is_on, wanted => edit(wanted ? "Nursery" : "No nursery", () =>
         {
            if (wanted)
            {
               (string method, string check) = Nurseries.nursery_defaults(project);
               Nurseries.enable(project, method, check);
            }
            else
            {
               Nurseries.disable(project);
            }
         })),
         is_on ? nurseries.beside(battle, name => nursery_form(battle, name)) : null) { weight = 1 };
   }

   private Column nursery_form(BattleProject battle, string name)
   {
      NurseryRow row = Nurseries.row(battle, name)!;

      void set(string key, object? value) => edit($"Nursery {key}", () => Nurseries.set(project, key, value, name));

      TextField own(string label, string key, string value, bool is_on, string pipeline, string example)
      {
         return Fields.expression(label, value, text => set(key, text)) with
         {
            enabled = is_on, placeholder = $"(the ruleset's {pipeline}) or e.g. {example}",
            tip = $"{NurseryCompiler.STAY}.ROLE, {string.Join(", ", NurseryCompiler.STAY_PARTS)}, flag.NAME, var.NAME",
         };
      }

      return Fields.column(
         new Label(name, TextStyle.Heading),
         Fields.choice("Method (kind nursery)", Nurseries.method_choices(battle), row.method,
                       value => set(Nurseries.METHOD, value)),
         Fields.choice("Check (step effect)", StepEffects.LIST.names(battle), row.check,
                       value => set(Nurseries.CHECK, value)),
         Fields.row(
            Fields.number("Slots", row.slots, 1, RulesetLimits.MAX_NURSERY_SLOTS, value => set("slots", value)),
            Fields.number("Odds out of", row.odds_scale, 1, Checks.U16_MAX, value => set(Nurseries.SCALE, value))),
         new Check("Held records gain experience per step", row.gain, value => set(Nurseries.GAIN, value)),
         own("Experience", Nurseries.GAIN, row.gain_value, row.gain, "nursery_gain", "held.level / 10 + 1"),
         new Check("Taking a record back costs", row.fee, value => set(Nurseries.FEE, value)),
         own("Fee", Nurseries.FEE, row.fee_value, row.fee, "nursery_fee", "100 * levels_gained + 50"),
         new Label(fee_text(battle, row)));
   }

   private static string fee_text(BattleProject battle, NurseryRow row)
   {
      if (!row.fee)
      {
         return "Taking a record back is free.";
      }

      string? species = battle.battle.data.names(BattleKinds.SPECIES).FirstOrDefault();
      BattleInfo? compiled = battle.compile().battle;
      IEnumerable<string> fees = fee_levels.Select(gained => $"{gained} levels gained: " + (compiled is null ? "?"
         : $"{PartyPreviews.fee_of(compiled, row.name, gained, gained + 1, Math.Max(1, row.slots), species)}"));
      return $"Fee{(row.fee_value.Length > 0 && species is not null ? $" ({species})" : "")}: " +
             $"{string.Join(", ", fees)}";
   }

   private Column refusals(BattleProject battle)
   {
      List<EggRefusal> rows = Nurseries.refusals(battle);
      return Fields.column(
         new Label("Egg refusals: a system takes eggs only when its flag says so"),
         new Table([new TableColumn("System"), new TableColumn("Entry"), new TableColumn("Takes eggs", CellKind.Check)],
                   rows.Select(IReadOnlyList<TableCell> (one) => [one.what, one.name, Fields.ticked(one.is_allowed)])
                       .ToList())
         {
            key = "egg refusals", commit = (row, column, text) =>
            {
               if (column == CHECK_COLUMN)
               {
                  edit("Egg refusal", () => Nurseries.set_refusal(project, rows[row].system, rows[row].name,
                                                                  text == Fields.TICKED));
               }
            },
         },
         Fields.choice("Transferred eggs (no egg role)", NurseryCompiler.TRANSFER_RULES,
                       Nurseries.transfer_eggs(battle),
                       rule => edit("Egg transfer rule", () => Nurseries.set_transfer_eggs(project, rule))));
   }
}
