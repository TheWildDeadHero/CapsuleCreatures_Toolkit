using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>Hits that land turns after their move.</summary>
internal sealed class DelayedHitsPanel : BattlePanel
{
   private const string NOTE =
      "A move's `delay_hit WHO TURNS NAME;` keeps a snapshot of its user at the target's position; when it lands " +
      "(the " +
      "end-of-turn phase delayed), the move's land phase `damage;` works the hit out through the damage pipeline. " +
      "The " +
      "record says what the landing takes from the time of use, whether the hit has a type and may be critical, and " +
      "its accuracy check when it lands.";

   private const string SET = "Set delayed hit";
   private const long MOST_ACCURACY = 100;

   private readonly EntryPart hits;

   /// <summary>Makes the panel.</summary>
   public DelayedHitsPanel(BattlePage page) : base(page)
   {
      hits = new EntryPart(this, "delayed hit", DelayedHitEdits.LIST.names)
      {
         add = (battle, name) => DelayedHitEdits.add(battle, name),
         rename = (battle, old, name) => DelayedHitEdits.rename(battle, old, name),
         remove = DelayedHitEdits.remove, move = (battle, name, by) => DelayedHitEdits.LIST.move(battle, name, by),
      };
   }

   /// <inheritdoc/>
   public override string id => "delayed_hits";

   /// <inheritdoc/>
   public override string title => "Delayed hits";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      return new Column(Fields.note(NOTE), hits.beside(battle, name => form(battle, name)));
   }

   private Column form(BattleProject battle, string name)
   {
      DelayedHitRow row = DelayedHitEdits.rows(battle).First(one => one.name == name);
      return Fields.column(
         new Label(name, TextStyle.Heading),
         Fields.row([new Label("Taken on use"), .. DelayedHits.AT_USE.Select(one => new Check(
            one, row.at_use.Contains(one), is_on => edit(SET, () => DelayedHitEdits.set_at_use(
               project, name, DelayedHits.AT_USE.Where(other => other == one ? is_on : row.at_use.Contains(other))
                                         .ToList()))))]),
         Fields.row([new Label("Flags"), .. DelayedHits.HIT_FLAGS.Select((flag, i) => new Check(
            flag, i == 0 ? row.is_typed : row.is_crit,
            is_on => edit(SET, () => DelayedHitEdits.set_flag(project, name, flag, is_on))))]),
         Fields.number("Accuracy when it lands", row.accuracy, 0, MOST_ACCURACY,
                       value => edit(SET, () => DelayedHitEdits.set_accuracy(project, name, value))) with
         { tip = "0: no check" },
         Fields.choice("A miss says", DelayedHitEdits.message_choices(battle), row.miss_message,
                       key => edit(SET, () => DelayedHitEdits.set_miss_message(project, name, key))),
         Fields.note($"{name} is used by: {Fields.listed(row.users, "nothing")}"));
   }
}
