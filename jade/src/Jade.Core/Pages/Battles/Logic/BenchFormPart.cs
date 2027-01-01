using Jade.Core.Battles;
using Jade.Core.Battles.Bench;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;
using static Jade.Core.Battles.Bench.ScenarioWords;

namespace Jade.Core.Pages.Battles.Logic;

/// <summary>The form of a bench scenario.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class BenchFormPart(BenchPanel panel)
{
   private const string DEFAULT = "(default)";
   private const int TEXT_LINES = 4;
   private const string STATED_NONE = "-";

   private readonly RowPart parties = new(panel, "parties");
   private readonly RowPart members = new(panel, "members");
   private readonly RowPart pokes = new(panel, "pokes");
   private readonly Dictionary<string, (string text, string problem)> drafts = [];

   /// <summary>Forgets what was picked and typed.</summary>
   public void forget()
   {
      parties.pick(0);
      drafts.Clear();
   }

   /// <summary>The form.</summary>
   public Node node(BattleProject battle, JsonObject scenario)
   {
      List<string> problems = ScenarioCheck.problems(scenario, battle);
      return Fields.column(
         problems.Count == 0 ? null : new Label(string.Join("\n", problems), TextStyle.Error)
         { selectable = true, key = "problems" },
         top_node(battle, scenario),
         parties_node(battle, scenario), members_node(battle, scenario), pokes_node(battle, scenario),
         text_node("Scripted choices (the last line repeats; none: the first usable move)", CHOICES,
                   ChoiceTexts.choices(scenario.array(CHOICES) ?? []), ChoiceTexts.read_choices,
                   "one turn per line: first | run | move 2 | move Strike @1 | switch 1\n(several on a line, joined " +
                   "by |, are one per field position)"),
         text_node("Answers to effect requests", ANSWERS, ChoiceTexts.answers(scenario.array(ANSWERS) ?? []),
                   ChoiceTexts.read_answers, "in order: learn_move 0 | switch_target 1 | choice 2"),
         bottom_node(scenario));
   }

   private Column top_node(BattleProject battle, JsonObject scenario)
   {
      JsonObject field = scenario.child(FIELD) ?? [];
      return Fields.column(
         Fields.text("Name", scenario.get("name"), text => put("Scenario name", "name", text?.Trim())),
         Fields.text("Description", scenario.get("description"),
                     text => put("Scenario description", "description", text?.Trim())),
         Fields.row(
            Fields.optional_choice("Format", battle.names("formats"), scenario.text(FORMAT),
                                   name => put("Scenario format", FORMAT, name), DEFAULT),
            Fields.number("Seed", scenario.get(SEED), 0, int.MaxValue, seed => put("Scenario seed", SEED, seed)),
            new Check("No escape", scenario.get(NO_ESCAPE) is true,
                      is_on => put("No escape", NO_ESCAPE, is_on ? true : null))),
         new Check("Owner texts (the effect logic's texts, volatile and side events)",
                   scenario.get(OWNER_TEXTS) is true, is_on => put("Owner texts", OWNER_TEXTS, is_on ? true : null))
         {
            tip = "The transcript shows the texts of the effect logic (text, volatile and side condition events); " +
                  "off: the engine's default transcript",
         },
         Fields.row(
            Fields.optional_choice("Weather", battle.names("weathers"), field.text(WEATHER),
                                   name => put_field("Field weather", WEATHER, name)),
            Fields.optional("turns", field.get(WEATHER_TURNS), 0, Checks.U8_MAX,
                            turns => put_field("Weather turns", WEATHER_TURNS, turns is 0 ? null : turns), DEFAULT)));
   }

   private Node parties_node(BattleProject battle, JsonObject scenario)
   {
      JsonArray all = scenario.array(PARTIES) ?? [];
      return Fields.group("Parties (a party of the data, or its own members)", table(
         parties, ScenarioCells.PARTIES, all, column => column.key switch
         {
            "controller" => CONTROLLERS,
            "flags" => [.. PARTY_FLAGS, string.Join(", ", PARTY_FLAGS)],
            PARTY_DATA => battle.names(PARTIES),
            _ => null,
         }, new RowActions
         {
            commit = (row, column, text) => set("Scenario parties", ScenarioCells.PARTIES, all, row, column, text,
               (data, made) => ScenarioEdits.set_party(battle, data, row, made)),
            add_text = "Add party", add = () => panel.change("Add party",
                                                             data => ScenarioEdits.add_party(battle, data)),
            remove = row => panel.change("Remove party", data => data.array(PARTIES)!.RemoveAt(row)),
         }));
   }

   private Node members_node(BattleProject battle, JsonObject scenario)
   {
      int? now = parties.picked(scenario.array(PARTIES)?.Count ?? 0);

      if (now is not int at || ScenarioEdits.party_at(scenario, at) is not JsonObject party)
      {
         return new Label("Members: pick a party");
      }

      bool is_own = !party.ContainsKey(PARTY_DATA);
      JsonArray all = is_own ? party.array(MEMBERS) ?? [] : new JsonArray(ScenarioEdits.members(battle, party));
      string heading = is_own ? $"Members of party {at} (their own records)"
         : $"Members of party {at}: the data's {Checks.quote(party[PARTY_DATA])} (read only; clear \"Party of the " +
           "data\" to give it its own)";
      return new Group(heading, table(members, ScenarioCells.MEMBERS, all,
                                      !is_own ? null : column => names(battle, column.key), !is_own ? new RowActions()
         : new RowActions
         {
            commit = (row, column, text) => set("Party members", ScenarioCells.MEMBERS, all, row, column, text,
               (data, made) => ScenarioEdits.party_at(data, at)!.array(MEMBERS)![row] = made),
            add_text = "Add member",
            add = () => panel.change("Add member", data => ScenarioEdits.add_member(battle, data, at)),
            remove = row => panel.change("Remove member",
                                         data => ScenarioEdits.party_at(data, at)!.array(MEMBERS)!.RemoveAt(row)),
         })) { key = "party members" };
   }

   private Node pokes_node(BattleProject battle, JsonObject scenario)
   {
      JsonArray all = scenario.array(POKES) ?? [];
      return Fields.group("State pokes (battler values right after the start; empty: as it is)", table(
         pokes, ScenarioCells.POKES, all, column => names(battle, column.key), new RowActions
         {
            commit = (row, column, text) => set("Battler pokes", ScenarioCells.POKES, all, row, column, text,
                                                (data, made) => data.array(POKES)![row] = made),
            add_text = "Add poke", add = () => panel.change("Add poke", data => data.array_or_new(POKES).Add(
               new JsonObject { ["party"] = 0L, ["member"] = 0L })),
            remove = row => panel.change("Remove poke", data =>
            {
               data.array(POKES)!.RemoveAt(row);
               data.put(POKES, data.array(POKES)!.Count > 0 ? data[POKES] : null);
            }),
         }));
   }

   private Column bottom_node(JsonObject scenario)
   {
      JsonObject? stop = scenario.child(STOP);
      string kind = stop is { Count: 1 } ? stop.GetAt(0).Key : STOP_END;
      return Fields.column(
         Fields.row(
            Fields.choice("Stop", STOP_KINDS, kind, name =>
                          put_stop(name, stop is { Count: 1 } ? stop.GetAt(0).Value : 1L)),
            kind == STOP_END ? null : Fields.number("after", stop!.GetAt(0).Value, 1, Checks.U16_MAX,
                                                    count => put_stop(kind, count))),
         Fields.row([new Label("Traces"), .. TRACES.Select(name =>
                                                           new Check(name, traces(scenario).Contains(name), is_on =>
            panel.change("Scenario traces", data =>
            {
               JsonObject made = new(TRACES.Where(one => one == name ? is_on : traces(data).Contains(one))
                                           .Select(one => KeyValuePair.Create(one, (object?)true)));
               data.put(TRACE, made.Count > 0 ? made : null);
            })))]));
   }

   private Node text_node(string heading, string key, string text, Func<string, JsonArray> read, string hint)
   {
      (string text, string problem)? draft = drafts.TryGetValue(key, out (string, string) found) ? found : null;
      return Fields.column(
         new Label(heading, TextStyle.Heading),
         new TextField(null, draft?.text ?? text, given => commit(key, given, read))
         {
            lines = TEXT_LINES, placeholder = hint, problem = draft?.problem, key = key, mono = true,
         });
   }

   private void commit(string key, string given, Func<string, JsonArray> read)
   {
      JsonArray made;

      try
      {
         made = read(given);
         drafts.Remove(key);
      }
      catch (DocumentError error)
      {
         drafts[key] = (given, error.Message);
         panel.refresh();
         return;
      }

      put("Choices and answers", key, made.Count > 0 ? made : null);
   }

   private static Node table(RowPart part, IReadOnlyList<ScenarioColumn> columns, JsonArray rows,
                             Func<ScenarioColumn, IReadOnlyList<string>?>? names, RowActions actions)
   {
      List<List<string>> texts = rows.Select(row => ScenarioCells.texts(row as JsonObject ?? [], columns)).ToList();
      return part.node(columns.Index().Select(column =>
      {
         IReadOnlyList<string>? offered = names?.Invoke(column.Item);
         return new TableColumn(column.Item.title, names is null ? CellKind.Fixed
                                   : offered is null ? CellKind.Text : CellKind.Choice)
         {
            options = offered is null ? [] : ["", .. offered.Union(texts.Select(row => row[column.Index]))
                                                            .Where(name => name.Length > 0)],
         };
      }).ToList(), texts.Select(IReadOnlyList<TableCell> (row) => row.Select(text => new TableCell(text)).ToList()),
         actions);
   }

   private static List<string>? names(BattleProject battle, string key)
   {
      return key switch
      {
         "species" => battle.names("species"),
         "trait" => battle.names("traits"),
         "item" => [STATED_NONE, .. battle.names("items")],
         "status" => [STATED_NONE, .. battle.names("statuses")],
         _ => null,
      };
   }

   private void set(string label, IReadOnlyList<ScenarioColumn> columns, JsonArray rows, int row, int column,
                    string text,
                    Action<JsonObject, JsonObject> put)
   {
      panel.change(label, data =>
      {
         JsonObject old = rows[row] as JsonObject ?? [];
         List<string> texts = ScenarioCells.texts(old, columns);
         texts[column] = text;
         put(data, ScenarioCells.row(texts, columns, old));
      });
   }

   private void put(string label, string key, object? value) => panel.change(label, data => data.put(key, value));

   private void put_field(string label, string key, object? value)
   {
      panel.change(label, data =>
      {
         JsonObject field = data.child_or_new(FIELD);
         field.put(key, value);
         data.put(FIELD, field.Count > 0 ? field : null);
      });
   }

   private void put_stop(string kind, object? count)
   {
      put("Stop condition", STOP, kind == STOP_END ? null : new JsonObject { [kind] = count });
   }
}
