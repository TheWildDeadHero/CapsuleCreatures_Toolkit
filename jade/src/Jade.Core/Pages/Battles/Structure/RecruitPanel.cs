using System.Globalization;
using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>How items recruit creatures.</summary>
internal sealed class RecruitPanel(BattlePage page) : BattlePanel(page)
{
   private const string NOTE =
      "An item recruits with `recruit holder BONUS;` in its use_battle logic (Content > Items: Recruit). The engine " +
      "then " +
      "makes the checks, each a draw against the ruleset's recruit_odds; every check passed and the creature joins " +
      "the party, else the storage boxes (Structure > Storage), and the battle ends.";

   private const string EGGS = "recruit";
   private const long PERCENT = 100;
   private const long HIGHEST_LEVEL = 255;
   private const long USUAL_HP = 50;
   private const long USUAL_LEVEL = 10;

   private long hp = USUAL_HP;
   private long level = USUAL_LEVEL;
   private long? rate_bonus;
   private string? species;
   private string? item;
   private string? condition;

   /// <inheritdoc/>
   public override string id => "recruit";

   /// <inheritdoc/>
   public override string title => "Recruit";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      bool is_stated = Recruit.is_stated(battle);
      bool has_pipeline = Recruit.has_pipeline(battle);
      const string PIPELINE = RecruitCompiler.PIPELINE;
      return new Scroll(Fields.column(
         Fields.note(NOTE),
         new Label((is_stated ? "Recruitment is on." : "No recruitment: no item can recruit.") +
                   (has_pipeline ? $" The ruleset lists {PIPELINE}."
                       : $" The ruleset lists no {PIPELINE} (Add pipeline).")),
         Fields.row(
            new Button("Enable", () => edit("Enable recruitment", () => Recruit.enable(project)))
            { enabled = !is_stated && has_pipeline, tip = "Give the structure a recruit section" },
            new Button("Disable", () => edit("Disable recruitment", () => Recruit.disable(project)))
            { enabled = is_stated, tip = "Take the recruit section out" },
            new Button("Add pipeline", () => edit_rules($"Add {PIPELINE}", () => Recruit.add_pipeline(project)))
            {
               enabled = !has_pipeline,
               tip = $"Write a neutral {PIPELINE} into the ruleset (rate + bonus + status, percent)",
            }),
         is_stated ? form(battle, Recruit.section(battle)) : null,
         new Label("Items that recruit: " + Fields.listed(Recruit.items(battle).Select(name => described(battle, name))
                                                                 .ToList(), "none (Content > Items: Recruit)"))));
   }

   private static string described(BattleProject battle, string name)
   {
      return Recruit.call_of(battle, name) is (string bonus, var rate)
         ? $"{name} (bonus {bonus}{(rate is null ? "" : $", rate {rate}")})" : name;
   }

   private Column form(BattleProject battle, RecruitSection given)
   {
      return Fields.column(rules(battle, given), bonuses(battle, given), messages(battle, given),
                           preview(battle, given));
   }

   private Group rules(BattleProject battle, RecruitSection given)
   {
      return Fields.group("Rules",
         Fields.row(
            Fields.number("Checks", given.checks, 1, RecruitCompiler.MAX_CHECKS,
                          value => edit("Recruit checks", () => Recruit.set_checks(project, value))),
            Fields.optional_choice("Recruit rate", SpeciesFields.names(battle), given.rate,
                                   name => edit("Recruit rate", () => Recruit.set_rate(project, name))),
            Fields.choice("Owned battlers", RecruitCompiler.OWNED, given.owned,
                          name => edit("Recruit owned", () => Recruit.set_owned(project, name))),
            Fields.optional_choice("Item role", Record.role_names(battle), given.item_role,
                                   name => edit("Recruit item role", () => Recruit.set_item_role(project, name)))),
         ticks("Keeps", RecruitCompiler.KEEPS, given.keep,
               kept => edit("Recruit keep", () => Recruit.set_keep(project, kept))),
         ticks("Refusals use the item up", RecruitCompiler.REFUSALS.Keys, given.refusal_consumes,
               refused => edit("Recruit refusal consumes", () => Recruit.set_refusals(project, refused))),
         new Check("Eggs may be recruited", Nurseries.refusals(battle).Any(one => one.system == EGGS && one.is_allowed),
                   is_on => edit("Recruit eggs", () => Nurseries.set_refusal(project, EGGS, "", is_on))));
   }

   private static Row ticks(string label, IEnumerable<string> names, List<string> ticked, Action<List<string>> set)
   {
      List<string> all = names.ToList();
      return new Row([new Label(label), .. all.Select(name => new Check(name, ticked.Contains(name), is_on =>
         set(all.Where(one => one == name ? is_on : ticked.Contains(one)).ToList())))]) { wraps = true, key = label };
   }

   private Group bonuses(BattleProject battle, RecruitSection given)
   {
      List<string> names = given.status_bonus.Keys.ToList();
      return Fields.group("Status bonuses", new Row([.. names.Select(name => Fields.optional(
         name, given.status_bonus[name], 0, Recruit.MAX_BONUS,
         value => edit("Recruit status bonus", () => Recruit.set_status_bonus(project, name, value))))]) { wraps =
                                                                                                          true });
   }

   private Group messages(BattleProject battle, RecruitSection given)
   {
      List<string> keys = Messages.given_keys(battle);
      TextField free = Fields.names("broke free", given.break_free,
                                    names => edit("Recruit break free", () => Recruit.set_break_free(project, names)));
      return Fields.group("Messages",
         new Row([.. given.messages.Select(one => Fields.optional_choice(
            one.Key, keys, one.Value,
            key => edit("Recruit message", () => Recruit.set_message(project, one.Key, key))))]) { wraps = true },
         free with { tip = "Message keys by the checks passed (the last one for more), comma separated" });
   }

   private Group preview(BattleProject battle, RecruitSection given)
   {
      List<string> all = battle.names("species");
      List<string> items = Recruit.items(battle);
      species = all.Contains(species!) ? species : all.FirstOrDefault();
      item = items.Contains(item!) ? item : items.FirstOrDefault();
      condition = given.status_bonus.ContainsKey(condition ?? "") ? condition
         : given.status_bonus.Keys.FirstOrDefault();
      return Fields.group($"Odds preview ({RecruitCompiler.PIPELINE})",
         Fields.row(
            Fields.choice("Species", all, species, name => pick(() => species = name)),
            Fields.number("HP %", hp, 1, PERCENT, value => pick(() => hp = value)),
            Fields.choice("Item", items, item, name => pick(() => (item, rate_bonus) = (name, null))),
            Fields.number("Rate bonus", rate_of(battle), -Recruit.MAX_RATE, Recruit.MAX_RATE,
                          value => pick(() => rate_bonus = value)) with
            { tip = "recruit_odds' rate_bonus: what `recruit holder BONUS rate N` adds to the rate" },
            Fields.choice("Status", given.status_bonus.Keys, condition, name => pick(() => condition = name)),
            Fields.number("Levels", level, 1, HIGHEST_LEVEL, value => pick(() => level = value))),
         new Label(odds(battle, given)) { selectable = true, key = "odds" });
   }

   private void pick(Action change)
   {
      change();
      refresh();
   }

   private long rate_of(BattleProject battle)
   {
      return rate_bonus ?? (item is not null && Recruit.call_of(battle, item) is (_, string rate)
                               ? Fields.typed(rate) ?? 0 : 0);
   }

   private string odds(BattleProject battle, RecruitSection given)
   {
      try
      {
         string? bonus = item is null ? null : Recruit.call_of(battle, item)?.bonus;
         RecruitOdds found = Recruit.odds(battle, new Dictionary<string, long>
         {
            ["target_hp"] = hp, ["target_max_hp"] = PERCENT,
            ["recruit_rate"] = species is null ? 0 : Recruit.species_rate(battle, species),
            ["bonus"] = Fields.typed(bonus ?? "") ?? 0,
            ["status_bonus"] = given.status_bonus.GetValueOrDefault(condition ?? "") as long? ?? 0,
            ["target_level"] = level, ["user_level"] = level, ["rate_bonus"] = rate_of(battle),
         });
         return found.is_sure ? $"sure ({found.checks} checks pass without a draw)"
            : string.Create(CultureInfo.InvariantCulture,
                            $"{found.chance}/{found.out_of} a check ({found.per_check:F1} %), {found.checks} " +
                            $"checks: ") +
              string.Create(CultureInfo.InvariantCulture, $"{found.all_checks:F1} %");
      }
      catch (DocumentError error)
      {
         return error.Message;
      }
   }
}
