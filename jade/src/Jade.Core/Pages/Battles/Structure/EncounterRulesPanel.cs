using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>What bears on meeting a creature: the lead, the game's rules and the pipelines.</summary>
internal sealed class EncounterRulesPanel : BattlePanel
{
   private const string NOTE =
      "When the walker meets a creature, the global rules run their `on encounter` handlers, then the lead's passive " +
      "and " +
      "held item (before the pick: the rate, the level range, a bias, a skip); after the pick `on encounter_made` " +
      "may " +
      "re-roll or block it. The ruleset's encounter_rate and encounter_level pipelines turn the result into the odds " +
      "and the level.";

   private readonly RowPart handlers;
   private string? party;

   /// <summary>Makes the panel.</summary>
   public EncounterRulesPanel(BattlePage page) : base(page) => handlers = new RowPart(this, "encounter logic");

   /// <inheritdoc/>
   public override string id => "encounter_rules";

   /// <inheritdoc/>
   public override string title => "Encounter rules";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      List<string> parties = battle.names(BattleKinds.PARTIES);
      party = party is not null && parties.Contains(party) ? party : parties.FirstOrDefault();
      return new Scroll(Fields.column(
         Fields.note(NOTE),
         Fields.group("Lead",
            new Label($"Leads: {EncounterRules.describe(battle, EncounterRules.WHEN)} (its level and the global " +
                      $"rules); passive and held item: {EncounterRules.describe(battle, EncounterRules.HOOK_WHEN)}"),
            rule(battle, EncounterRules.WHEN, "Leads when", "Lead rule",
                 "(none: the first member that can battle leads), e.g. level >= 5",
                 "The first member that can battle leads"),
            rule(battle, EncounterRules.HOOK_WHEN, "Hooks' member when", "Hooks' member rule",
                 "(none: the lead's passive and held item run the hooks), e.g. 1 for the first slot even when fainted",
                 "The lead runs them"),
            Fields.row(Fields.choice("Preview with", parties, party, name =>
                       {
                          party = name;
                          refresh();
                       }), new Label(lead(battle)) { key = "lead" })),
         new Label("Pipelines: " + string.Join(", ", EncounterRules.pipelines_stated(battle).Select(
            one => $"{one.Key} ({(one.Value ? "the ruleset" : "engine default")})"))),
         new Label("Logic running the encounter hooks, in run order"), logic(battle)));
   }

   private Row rule(BattleProject battle, string key, string title, string label, string placeholder, string clear_tip)
   {
      string now = EncounterRules.rule(battle, key) ?? "";
      return new Row(
         Fields.expression(title, now, text => edit(label, () => EncounterRules.set_rule(project, key, text))) with
         { placeholder = placeholder, weight = 1 },
         new Button("Clear", () => edit($"Clear {label.ToLowerInvariant()}",
                                        () => EncounterRules.set_rule(project, key, "")))
         { tip = clear_tip, enabled = now.Length > 0 }) { key = key };
   }

   private string lead(BattleProject battle)
   {
      if (party is null)
      {
         return "(no parties)";
      }

      try
      {
         JsonArray members = BattleEntries.entry(battle, BattleKinds.PARTIES, party).array("members") ?? [];
         int? slot = EncounterRules.lead_preview(battle, party, false);
         int? hooks = EncounterRules.lead_preview(battle, party, true);
         string text = slot is int leads ? $"member {leads} ({species_of(leads)}) leads" : "nobody leads";
         return hooks == slot ? text
            : hooks is int runs ? $"{text}; member {runs} ({species_of(runs)}) runs the hooks"
            : text + "; nobody runs the hooks";

         string? species_of(int index) => (members[index] as JsonObject)?.text("species");
      }
      catch (Exception error) when (error is DocumentError or ManifestError)
      {
         return $"(no preview: {error.Message})";
      }
   }

   private Node logic(BattleProject battle)
   {
      List<HandlerUse> uses;

      try
      {
         uses = EncounterRules.handlers(battle);
      }
      catch (DocumentError error)
      {
         return new Label(error.Message, TextStyle.Error);
      }

      return handlers.node(
         [new TableColumn("Owner"), new TableColumn("Hook"), new TableColumn("Source")],
         uses.Select(IReadOnlyList<TableCell> (one) => [$"{one.kind} {one.name}", $"on {one.hook}", one.file]),
         new RowActions
         {
            add_text = "Add global rule...",
            add = () => ask_name("Add global rule", "",
                                 name => edit("Add global rule", () => EncounterRules.add_global_rule(project, name))),
            more = row => [new Button("Logic...",
                                      () => page.open_logic($"{uses[row!.Value].kind}:{uses[row.Value].name}"))
            { enabled = row is not null, tip = "Show the selected owner on Logic > Effects" }],
         });
   }
}
