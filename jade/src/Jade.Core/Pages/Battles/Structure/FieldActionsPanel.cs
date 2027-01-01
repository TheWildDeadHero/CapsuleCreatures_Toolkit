using Jade.Core.Battles;
using Jade.Core.Battles.Previews;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>What creatures of the party can do outside battles.</summary>
internal sealed class FieldActionsPanel : BattlePanel
{
   private const string NOTE =
      "A field action is a move used outside battle. When the walker faces its target (water, a bush) the first " +
      "party " +
      "member its requirement holds for uses it: it asks first if it asks, then runs its script (the member's party " +
      "slot in field_action_member). Menu actions (a map tag, or none) are used from the party menu. Requirements " +
      "read the member (level, knows.MOVE, passive == passive.NAME, species.FIELD) and the game state (flag.NAME, " +
      "var.NAME: a badge, a story step).";

   private const string SET = "Set field action";
   private const string LINE_BREAK = "\\n";

   private readonly EntryPart actions;
   private string? checked_for;
   private string? verdict;
   private string? target_kind;
   private string? party;

   /// <summary>Makes the panel.</summary>
   public FieldActionsPanel(BattlePage page) : base(page)
   {
      actions = new EntryPart(this, "field action", FieldActions.LIST.names)
      {
         ask_add = () => start(add), rename = (battle, old, name) => FieldActions.rename(battle, old, name),
         remove = FieldActions.LIST.remove,
         move = (battle, name, by) => FieldActions.LIST.move(battle, name, by),
      };
   }

   /// <inheritdoc/>
   public override string id => FieldCompiler.ACTIONS;

   /// <inheritdoc/>
   public override string title => "Field actions";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      return new Column(Fields.note(NOTE), actions.beside(battle, name => form(battle, name)));
   }

   private async Task add()
   {
      const string TITLE = "Add field action";

      if (await host.ask_text(TITLE, "Name (lower case):") is not string name || name.Trim().Length == 0)
      {
         return;
      }

      List<string> scripts = FieldActions.script_names(project);
      string? script = scripts.Count == 0 ? await host.ask_text(TITLE, "Script it runs:")
         : await host.ask_choice(TITLE, "Script it runs:", scripts) is int index ? scripts[index] : null;

      if (script is not null && edit(TITLE, () => FieldActions.add(project, name.Trim(), script)))
      {
         actions.pick(name.Trim());
         refresh();
      }
   }

   private Column form(BattleProject battle, string name)
   {
      FieldActionRow row = FieldActions.rows(battle).First(one => one.name == name);

      if (checked_for != name)
      {
         (checked_for, verdict, target_kind) = (name, null, null);
      }

      return Fields.column(
         new Label(name, TextStyle.Heading),
         new TextField("Label", row.label, text => edit(SET, () => FieldActions.LIST.set_label(
            project, name, text.Trim(), FieldCompiler.MAX_LABEL))),
         requirement(battle, row), target(battle, row),
         new Check("Asks first (yes / no), then runs the script", row.asks,
                   is_on => edit(SET, () => FieldActions.set_ask(project, name, is_on))),
         new Check("Eggs may use it",
                   Nurseries.refusals(battle).Any(one => one.system == FieldCompiler.ACTIONS && one.name == name &&
                                                         one.is_allowed),
                   is_on => edit(SET, () => Nurseries.set_refusal(project, FieldCompiler.ACTIONS, name, is_on))),
         new TextField("Question", row.prompt.Replace("\n", LINE_BREAK), text => edit(
            SET, () => FieldActions.set_prompt(project, name, text.Replace(LINE_BREAK, "\n")))) { enabled = row.asks },
         new TextField("Runs", row.script, text => edit(SET, () => FieldActions.set_script(project, name, text.Trim())))
         { suggestions = FieldActions.script_names(battle) },
         new Label($"Script names: member variable {FieldCompiler.MEMBER_VARIABLE}" +
                   (row.ask_script.Length > 0 ? $", question script {row.ask_script}" : "")) { selectable = true },
         users(battle));
   }

   private Column requirement(BattleProject battle, FieldActionRow row)
   {
      return new Column(
         Fields.expression("Requires", row.requires,
                           text => edit(SET, () => FieldActions.set_requires(project, row.name, text)),
                           FieldActions.requirement_words(battle)) with
         { placeholder = "(none: any member), e.g. knows.tide_slam && flag.badge_1" },
         new Row(new Button("Check", () =>
         {
            verdict = FieldActions.problem_of(project, row.name, row.requires) ?? "";
            refresh();
         }) { tip = "The engine's checks; nothing changes" },
                 verdict is null ? null
                    : Fields.verdict(verdict.Length > 0 ? verdict : null, "The engine takes it.")));
   }

   private Row target(BattleProject battle, FieldActionRow row)
   {
      string kind = target_kind ?? row.target;
      return Fields.row(
         Fields.choice("Used on", FieldCompiler.TARGETS, kind, chosen =>
         {
            target_kind = chosen;

            if (chosen == FieldActions.MENU)
            {
               edit(SET, () => FieldActions.set_target(project, row.name, chosen, null));
               target_kind = null;
            }

            refresh();
         }),
         new TextField("Name", kind == row.target ? row.target_name : "", text =>
         {
            if (edit(SET, () => FieldActions.set_target(project, row.name, kind, text.Trim())))
            {
               target_kind = null;
            }
         })
         { enabled = kind != FieldActions.MENU, suggestions = FieldActions.target_choices(battle, kind) });
   }

   private Group users(BattleProject battle)
   {
      List<string> parties = battle.battle.data.names(BattleKinds.PARTIES);
      string? shown = party is not null && parties.Contains(party) ? party : parties.FirstOrDefault();
      return Fields.group("Who uses each action (one of the battle's parties, no game state)",
                          Fields.choice("Party", parties, shown, name =>
                          {
                             party = name;
                             refresh();
                          }), new Label(users_text(battle, shown)) { selectable = true });
   }

   private static string users_text(BattleProject battle, string? party)
   {
      if (party is null)
      {
         return "(no parties)";
      }

      if (battle.compile() is not (BattleInfo compiled, _))
      {
         return $"(no preview: {battle.compile().problem})";
      }

      List<JsonObject> records = FieldActions.party_records(battle, party);
      List<string> lines = PartyPreviews.users_of_actions(compiled, records).Select(
         one => $"{one.Key}: " + (one.Value is int member ? $"member {member} ({records[member].get("species")})"
                                     : "nobody")).ToList();
      return lines.Count > 0 ? string.Join('\n', lines) : "(no field actions)";
   }
}
