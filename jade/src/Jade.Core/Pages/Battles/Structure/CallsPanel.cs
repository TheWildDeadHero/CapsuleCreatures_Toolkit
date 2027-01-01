using Jade.Core.Battles;
using Jade.Core.Battles.Previews;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>Creatures kept as contacts, and the calls that reach them.</summary>
internal sealed class CallsPanel : BattlePanel
{
   private const string NOTE =
      "A contact list keeps creatures outside the party and the boxes; a call method is a rule for reaching one of " +
      "them. What they are (a phone, letters, a whistle) is the game's: scripts use them with `contact`. Values are " +
      "numbers or expressions over the contact (callee), the first party member (caller), the call, the context " +
      "values, flags and variables.";

   private const long PREVIEW_LEVEL = 10;
   private const int VALUE_COLUMN = 2;

   private static readonly OrderedDictionary<string, string> value_labels = new()
   {
      [Calls.REQUIRES] = "Condition", [Calls.ODDS] = "Odds", [Calls.OUT_OF] = "Odds out of", [Calls.FEE] = "Fee",
      [Calls.AFTER] = "Arrives after (steps)", [Calls.ARRIVE_ODDS] = "Arrival odds",
      [Calls.ARRIVE_OUT_OF] = "Arrival odds out of", [Calls.REST] = "Rest (steps)",
   };

   private static readonly Dictionary<string, string> hints = new()
   {
      [Calls.REQUIRES] = "(always) or e.g. callee.level >= 10", [Calls.ODDS] = "(always) or e.g. 50 + calls",
      [Calls.FEE] = "(free) or e.g. callee.level * 10", [Calls.AFTER] = "(at once) or e.g. 200",
      [Calls.ARRIVE_ODDS] = "(always) or e.g. 90", [Calls.REST] = "(none) or e.g. 100",
   };

   private static readonly Dictionary<string, string> events = new()
   {
      ["ring"] = "A call rings", ["arrive"] = "A contact arrived", ["lose"] = "A contact was lost",
   };

   private static readonly string[] arrival_rows = [Calls.AFTER, Calls.ARRIVE_ODDS, Calls.ARRIVE_OUT_OF];
   private static readonly string[] arrival_moments = ["arrived", "lost"];

   private static readonly string words_tip = string.Join(
      ", ", [.. CallCompiler.RECORDS.Select(one => $"{one}.ROLE"), .. CallCompiler.PARTS, "flag.NAME", "var.NAME"]);

   private readonly EntryPart lists;
   private readonly EntryPart methods;
   private readonly RowPart changes;
   private string? species;
   private long level = PREVIEW_LEVEL;

   /// <summary>Makes the panel.</summary>
   public CallsPanel(BattlePage page) : base(page)
   {
      lists = entries_of(Calls.LISTS, (battle, name) => Calls.add_list(battle, name));
      methods = entries_of(Calls.METHODS, (battle, name) => Calls.add_method(battle, name));
      changes = new RowPart(this, "call changes");
   }

   /// <inheritdoc/>
   public override string id => CallCompiler.KEY;

   /// <inheritdoc/>
   public override string title => "Contacts";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      return new Column(
         Fields.note(NOTE),
         new Split(false,
                   lists.beside(battle, name => list_form(battle, name)),
                   methods.beside(battle, name => method_form(battle, name))) { weight = 1 });
   }

   private EntryPart entries_of(string kind, Action<BattleProject, string> add)
   {
      return new EntryPart(this, Calls.noun(kind), battle => Calls.names(battle, kind))
      {
         add = add, remove = (battle, name) => Calls.remove(battle, kind, name),
         rename = (battle, old, name) => Calls.rename(battle, kind, old, name),
         move = (battle, name, by) => Calls.move(battle, kind, name, by),
      };
   }

   private Column list_form(BattleProject battle, string name)
   {
      ContactRow row = Calls.list_row(battle, name);

      void set(string key, object? value) => edit($"Contact list {key}",
                                                  () => Calls.set_list(project, name, key, value));

      return Fields.column(
         new Label(name, TextStyle.Heading),
         new TextField("Label", row.label, text => set(Calls.LABEL, text)),
         Fields.number("Holds", row.capacity, 1, CallCompiler.MAX_CAPACITY, value => set(Calls.CAPACITY, value)),
         Fields.expression("Accepts", row.accepts, text => set(Calls.ACCEPTS, text)) with
         { placeholder = "(every creature) or e.g. alike < 2", tip = words_tip },
         Fields.group("Events (scripts)", CallCompiler.EVENTS.Select(one => Fields.optional_choice(
            events[one], FieldActions.script_names(battle),
            Calls.script_of(battle, one) is { Length: > 0 } script ? script : null,
            chosen => edit($"Calls {one} script", () => Calls.set_script(project, one, chosen))))));
   }

   private Column method_form(BattleProject battle, string name)
   {
      OrderedDictionary<string, object> row = Calls.method_row(battle, name);
      bool is_incoming = Equals(row[Calls.DIRECTION], CallCompiler.INCOMING);
      bool arrives = row[Calls.ARRIVES] is true;

      void set(string key, object? value) => edit($"Call method {key}",
                                                  () => Calls.set_method(project, name, key, value));

      Node? value_of(string key)
      {
         if ((arrival_rows.Contains(key) && !arrives) || (key == Calls.FEE && is_incoming))
         {
            return null;
         }

         return key is Calls.OUT_OF or Calls.ARRIVE_OUT_OF
            ? Fields.number(value_labels[key], row[key], 1, Checks.U16_MAX, value => set(key, value)) with
            { enabled = row[key == Calls.OUT_OF ? Calls.ODDS : Calls.ARRIVE_ODDS] is not "" }
            : Fields.expression(value_labels[key], row[key], text => set(key, text)) with
            { placeholder = hints[key], tip = words_tip };
      }

      return Fields.column(
         new Label(name, TextStyle.Heading),
         new TextField("Label", Fields.shown(row[Calls.LABEL]), text => set(Calls.LABEL, text)),
         Fields.row(
            Fields.choice("Contact list", Calls.names(battle, Calls.LISTS), row[Calls.LIST] as string,
                          one => set(Calls.LIST, one)),
            Fields.choice("Direction", CallCompiler.DIRECTIONS, row[Calls.DIRECTION] as string,
                          one => set(Calls.DIRECTION, one)),
            is_incoming ? Fields.choice("Check (step effect)", StepEffects.LIST.names(battle),
                                        row[Calls.CHECK] as string, one => set(Calls.CHECK, one)) : null),
         value_of(Calls.REQUIRES), Fields.row(value_of(Calls.ODDS), value_of(Calls.OUT_OF)), value_of(Calls.FEE),
         new Check("An answered contact sets out and arrives", arrives, is_on => set(Calls.ARRIVES, is_on)),
         value_of(Calls.AFTER), Fields.row(value_of(Calls.ARRIVE_ODDS), value_of(Calls.ARRIVE_OUT_OF)),
         value_of(Calls.REST), changes_of(battle, name, arrives), preview(battle, name));
   }

   private Column changes_of(BattleProject battle, string name, bool arrives)
   {
      List<CallChangeRow> rows = Calls.changes(battle, name);
      List<string> moments = CallCompiler.MOMENTS.Where(one => arrives || !arrival_moments.Contains(one)).ToList();
      List<string> roles = Nurseries.role_choices(battle);
      return Fields.column(
         new Label("What a call writes into the contact's record"),
         changes.node([new TableColumn("When"), new TableColumn("Role"), new TableColumn("New value", CellKind.Text)],
                      rows.Select(IReadOnlyList<TableCell> (one) =>
                                     [one.moment, one.role, new TableCell(one.value) { tip = words_tip }]),
                      new RowActions
                      {
                         commit = (row, column, text) =>
                         {
                            if (column == VALUE_COLUMN)
                            {
                               edit("Call change value", () => Calls.set_change(project, name, row, text));
                            }
                         },
                         add_text = "Add...", add = () => start(() => add_change(name, moments, roles)),
                         full = roles.Count > 0 ? null : "the record has no custom role of one element",
                         remove = row => edit("Remove call change", () => Calls.remove_change(project, name, row)),
                      }));
   }

   private async Task add_change(string name, List<string> moments, List<string> roles)
   {
      const string TITLE = "Add call change";

      if (await host.ask_choice(TITLE, "When:", moments) is int moment &&
          await host.ask_choice(TITLE, "Role:", roles) is int role &&
          await host.ask_text(TITLE, "New value:", $"callee.{roles[role]} + 1") is string value)
      {
         edit(TITLE, () => Calls.add_change(project, name, moments[moment], roles[role], value));
      }
   }

   private Column preview(BattleProject battle, string name)
   {
      List<string> all = battle.battle.data.names(BattleKinds.SPECIES);
      string? shown = species is not null && all.Contains(species) ? species : all.FirstOrDefault();
      return Fields.column(
         Fields.row(
            Fields.choice("A call to", all, shown, chosen =>
            {
               species = chosen;
               refresh();
            }),
            Fields.number("Level", level, 1, RulesetLimits.BYTE_MAX, value =>
            {
               level = value;
               refresh();
            })),
         new Label(shown is null ? "" : preview_text(battle, name, shown)) { selectable = true });
   }

   private string preview_text(BattleProject battle, string name, string of)
   {
      if (battle.compile() is not (BattleInfo compiled, _))
      {
         return "";
      }

      JsonObject record = new() { ["species"] = of, ["level"] = level };

      foreach (JsonObject role in battle.merged().child("monster_layout")?.objects("roles") ?? [])
      {
         if (role.text("custom") is string custom && role.ContainsKey("default"))
         {
            record[custom] = role.get("default");
         }
      }

      return CallPreview.text_of(CallPreview.of(compiled, name, record, record,
                                                new Dictionary<string, long> { ["contacts"] = 1, ["alike"] = 1 }));
   }
}
