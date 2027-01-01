using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>Effects that last a while on the map.</summary>
internal sealed class FieldEffectsPanel : BattlePanel
{
   private const string NOTE =
      "A field effect runs for a number of steps or minutes after an item's use_field logic or a script says " +
      "`field_effect start NAME N;`. Effect logic reads it (field.effect_active(NAME), e.g. in an encounter hook); " +
      "its " +
      "message shows when it ends. The script compiler keeps what it has left in a permanent script variable, so the " +
      "save image holds it (record the save shapes when the list changes: script save-shapes).";

   private const string SET = "Set field effect";

   private readonly EntryPart effects;

   /// <summary>Makes the panel.</summary>
   public FieldEffectsPanel(BattlePage page) : base(page)
   {
      effects = new EntryPart(this, "field effect", FieldEffects.LIST.names)
      {
         add = (battle, name) => FieldEffects.add(battle, name),
         rename = (battle, old, name) => FieldEffects.rename(battle, old, name), remove = FieldEffects.remove,
         move = (battle, name, by) => FieldEffects.LIST.move(battle, name, by),
      };
   }

   /// <inheritdoc/>
   public override string id => "field_effects";

   /// <inheritdoc/>
   public override string title => "Field effects";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      return new Column(Fields.note(NOTE), effects.beside(battle, name => form(battle, name)));
   }

   private Column form(BattleProject battle, string name)
   {
      FieldEffectRow row = FieldEffects.rows(battle).First(one => one.name == name);
      return Fields.column(
         new Label(name, TextStyle.Heading),
         new TextField("Label", row.label,
                       text => edit(SET, () => FieldEffects.LIST.set_label(project, name, text.Trim(),
                                                                           FieldCompiler.MAX_LABEL))),
         Fields.row(
            Fields.choice("Counts", FieldCompiler.UNITS, row.unit,
                          unit => edit(SET, () => FieldEffects.set_unit(project, name, unit))),
            Fields.choice("Started again", FieldCompiler.STACKS, row.stack,
                          stack => edit(SET, () => FieldEffects.set_stack(project, name, stack)))),
         new TextField("When it ends", row.expiry, text => edit(SET,
                                                                () => FieldEffects.set_expiry(project, name, text)))
         { placeholder = "(no message)" },
         new Check("Survives a save (off: a loaded save starts without it)", row.persists,
                   is_on => edit(SET, () => FieldEffects.set_persists(project, name, is_on))),
         new Label($"Script names: variable {row.variable}" +
                   (row.end_script.Length > 0 ? $", expiry script {row.end_script}" : "")) { selectable = true },
         Fields.note($"{name} is used by: {Fields.listed(row.users, "nothing")}"));
   }
}
