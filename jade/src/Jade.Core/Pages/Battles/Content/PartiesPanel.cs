using Jade.Core.Battles;
using Jade.Core.Battles.Content;
using Jade.Core.Battles.Previews;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Content;

/// <summary>The parties the player meets.</summary>
internal sealed class PartiesPanel : EntryPanel
{
   private const string SPECIES = "species";
   private const string LEVEL = "level";
   private const string ITEM = "item";
   private const string PASSIVE = "passive";
   private const string GENES = "genes";
   private const string TRAIT = "trait";
   private const string MOVES = "moves";

   private readonly NamesPart presenters;
   private readonly RowPart members;

   /// <summary>Makes the panel.</summary>
   public PartiesPanel(BattlePage page) : base(page, BattleKinds.PARTIES)
   {
      presenters = new NamesPart(this, "presenter") { most = PartyCompiler.MAX_PRESENTERS };
      members = new RowPart(this, "members");
   }

   /// <inheritdoc/>
   public override string id => "parties";

   /// <inheritdoc/>
   public override string title => "Parties";

   /// <inheritdoc/>
   protected override Node form(BattleProject battle, string name, JsonObject entry)
   {
      List<JsonObject> all = entry.objects(PartyEdits.MEMBERS).ToList();
      return Fields.column(
         Fields.row(
            Fields.number($"{word("reward")} (base)", entry.get("reward", 0L), 0, Checks.U16_MAX,
                          value => set("reward", value)),
            Fields.number("Rank", entry.get("rank", 1L), 0, LevelRules.most_rank(battle), value => set("rank", value)),
            Fields.optional_choice("AI", AiEdits.names(battle), entry.text(AiEdits.PARTY), value => set(
               AiEdits.PARTY, value, "Set AI profile"), $"(default) ({AiEdits.default_name(battle)})"),
            new Check("the player may escape", entry.get("escape") is not false,
                      is_on => set("escape", is_on ? null : false, "Set escape"))),
         presenters.node($"{word("presenter", true)} (the first enters first)", entry.texts(PartyEdits.PRESENTERS),
                         battle.names(BattleKinds.PRESENTERS), wanted => set(
                            PartyEdits.PRESENTERS, wanted.Count > 0 ? new JsonArray(wanted) : null,
                            $"Set {word("presenter", true)}")),
         new Label("Members"), table(battle, name, all),
         members.picked(all.Count) is int at ? member(battle, name, all[at], at) : null,
         Fields.group($"Intro (first {word("format")}, foe side)",
                      new Label(intro(battle, name)) { selectable = true, key = "intro" }));
   }

   private Node table(BattleProject battle, string name, List<JsonObject> all)
   {
      List<string> species = battle.names(BattleKinds.SPECIES);
      long most = Record.party_size(battle);
      return members.node(
         [
            new TableColumn(word("species"), CellKind.Choice) { options = species },
            new TableColumn(word(LEVEL), CellKind.Text), new TableColumn(word(ITEM)),
            new TableColumn(word("move", true)),
         ],
         all.Select(IReadOnlyList<TableCell> (one) =>
         [
            Fields.shown(one.get(SPECIES)), Fields.shown(one.get(LEVEL)), Fields.shown(one.get(ITEM)),
            one.texts(MOVES) is { Count: > 0 } moves ? string.Join(", ", moves) : "(learnset)",
         ]),
         new RowActions
         {
            commit = (row, column, text) =>
            {
               if (column == 0)
               {
                  put(name, row, SPECIES, text);
               }
               else if (Fields.typed(text) is long level)
               {
                  put(name, row, LEVEL, level);
               }
            },
            add_text = $"Add {word("creature")}",
            full = species.Count == 0 ? $"there are no {word("species", true)}"
               : all.Count >= most ? $"a party has at most {most}" : null,
            add = () => edit("Add member", () => PartyEdits.add(battle, name, species[0], next_level(battle, all))),
            remove = row => edit("Remove member", () => PartyEdits.remove(battle, name, row)),
            move = (row, by) => edit("Move member", () =>
            {
               JsonArray list = BattleEntries.entry(battle, BattleKinds.PARTIES, name).array(PartyEdits.MEMBERS)!;
               (list[row], list[row + by]) = (list[row + by], list[row]);
            }),
         });
   }

   private static long next_level(BattleProject battle, List<JsonObject> all)
   {
      return all.LastOrDefault()?.get(LEVEL) is long last && last >= 1 && last <= LevelRules.most(battle) ? last : 1;
   }

   private Group member(BattleProject battle, string party, JsonObject one, int at)
   {
      List<string> slots = PassiveSlots.names(battle);
      string? slot = one.get(PASSIVE, 0L) switch
      {
         string given => given,
         long number => number >= 0 && number < slots.Count ? slots[(int)number] : Fields.shown(number),
         _ => null,
      };
      List<string> own = one.texts(MOVES);
      int count = (int)Math.Max(Record.move_slots(battle), own.Count);
      return Fields.group($"{Fields.shown(one.get(SPECIES))}, {word(LEVEL)} {Fields.shown(one.get(LEVEL))}",
         Fields.row(
            Fields.optional_choice(word(ITEM), battle.names(BattleKinds.ITEMS), one.text(ITEM),
                                   value => put(party, at, ITEM, value)),
            Fields.choice($"{word(PASSIVE)} slot", slots, slot, value => put(party, at, PASSIVE, value)),
            Fields.number(word(GENES), one.get(GENES, 0L), 0, gene_max(battle), value => put(party, at, GENES, value)),
            Fields.optional_choice(word(TRAIT), battle.names(BattleKinds.TRAITS), one.text(TRAIT),
                                   value => put(party, at, TRAIT, value))),
         new Label($"{word("move", true)} (none: learnset)"),
         Fields.row(Enumerable.Range(0, count).Select(i => Fields.optional_choice(
            null, battle.names(BattleKinds.MOVES), own.ElementAtOrDefault(i), move =>
            {
               List<string?> moves = [.. own];
               moves.AddRange(Enumerable.Repeat<string?>(null, count - own.Count));
               moves[i] = move;
               List<string> left = moves.OfType<string>().ToList();
               put(party, at, MOVES, left.Count > 0 ? new JsonArray(left) : null);
            }) with { key = $"move {i}" })));
   }

   private static long gene_max(BattleProject battle)
   {
      return Record.stat_inputs(battle).TryGetValue("gene", out long most) ? most : Record.role_max(battle, GENES);
   }

   private void put(string party, int member, string key, object? value)
   {
      edit("Edit members", () => BattleEntries.entry(project, BattleKinds.PARTIES, party).objects(PartyEdits.MEMBERS)
                                              .ElementAt(member).put(key, value));
   }

   private static string intro(BattleProject battle, string name)
   {
      try
      {
         return string.Join('\n', PresenterPreview.intro(battle, name));
      }
      catch (DocumentError error)
      {
         return $"(no intro: {error.Message})";
      }
   }
}
