using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>What happens to the party every few steps.</summary>
internal sealed class StepEffectsPanel : BattlePanel
{
   private const string NOTE =
      "Every N steps of the walker a step effect runs the `on steps` handlers on each party member: the game's " +
      "global " +
      "rules, then the member's status, passive and held item (`field.step_effect == NAME` tells the effects apart). " +
      "The logic is the rule: hit points through the member's resource (holder.resource(hp) -= 1), a role growing, a " +
      "counter running down. The damage rule decides a member the run took to 0. The counter is a permanent script " +
      "variable, so the save image holds it (record the save shapes when the list changes: script save-shapes).";

   private const string SET = "Set step effect";

   private readonly EntryPart effects;
   private readonly RowPart handlers;

   /// <summary>Makes the panel.</summary>
   public StepEffectsPanel(BattlePage page) : base(page)
   {
      handlers = new RowPart(this, "step handlers");
      effects = new EntryPart(this, "step effect", StepEffects.LIST.names)
      {
         add = (battle, name) => StepEffects.add(battle, name), remove = StepEffects.remove,
         rename = (battle, old, name) => StepEffects.rename(battle, old, name),
         move = (battle, name, by) => StepEffects.LIST.move(battle, name, by),
      };
   }

   /// <inheritdoc/>
   public override string id => FieldCompiler.STEPS;

   /// <inheritdoc/>
   public override string title => "Step effects";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      return new Column(Fields.note(NOTE), effects.beside(battle, name => form(battle, name), logic(battle)));
   }

   private Column form(BattleProject battle, string name)
   {
      StepEffectRow row = StepEffects.rows(battle).First(one => one.name == name);
      List<string> messages = StepEffects.message_choices(battle);
      return Fields.column(
         new Label(name, TextStyle.Heading),
         new TextField("Label", row.label, text => edit(SET, () => StepEffects.LIST.set_label(
            project, name, text.Trim(), FieldCompiler.MAX_LABEL))),
         Fields.row(
            Fields.number("Runs every (steps)", row.every, 1, StepEffects.MAX_EVERY,
                          every => edit(SET, () => StepEffects.set_every(project, name, every))),
            Fields.choice("At 0 hit points", FieldCompiler.DAMAGE_RULES, row.damage,
                          rule => edit(SET, () => StepEffects.set_damage(project, name, rule)))),
         Fields.row(FieldCompiler.STEP_MOMENTS.Select(moment => Fields.optional_choice(
            $"Message: {moment}", messages, row.messages.GetValueOrDefault(moment),
            key => edit(SET, () => StepEffects.set_message(project, name, moment, key))))),
         Fields.optional_choice("Script after a run", FieldActions.script_names(battle),
                                row.script.Length > 0 ? row.script : null,
                                script => edit(SET, () => StepEffects.set_script(project, name, script))),
         new Label($"Counter: variable {row.variable} (0 to {Math.Max(row.every, 1) - 1}); the script reads " +
                   $"{FieldCompiler.STEP_MEMBER} and {FieldCompiler.STEP_OUTCOME}") { selectable = true },
         Fields.note($"{name} is used by: {Fields.listed(row.users, "nothing")}"), logic(battle));
   }

   private Column logic(BattleProject battle)
   {
      List<HandlerUse> uses = StepEffects.handlers(battle);
      return Fields.column(
         new Label("Logic running on steps, in the engine's order"),
         handlers.node([new TableColumn("Owner"), new TableColumn("Source")],
                       uses.Select(IReadOnlyList<TableCell> (one) => [$"{one.kind} {one.name}", one.file]),
                       new RowActions
                       {
                          more = row =>
                          [
                             new Button("Logic...",
                                        () => page.open_logic($"{uses[row!.Value].kind}:{uses[row.Value].name}"))
                             { enabled = row is not null, tip = "Show the selected owner on Logic > Effects" },
                          ],
                       }));
   }
}
