using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;
using static Jade.Core.Battles.Bench.ScenarioWords;

namespace Jade.Core.Battles.Bench;

/// <summary>Makes and changes bench scenarios.</summary>
internal static class ScenarioEdits
{
   private const string EXPECTED_SUFFIX = ".expected.txt";
   private const string SPECIES = "species";
   private const string LEVEL = "level";
   private const int FOE_SIDE = 1;

   /// <summary>Makes a scenario's file from the battle's first parties.</summary>
   /// <param name="project">The battle.</param>
   /// <param name="name">The scenario's name.</param>
   /// <returns>The scenario, open for editing.</returns>
   /// <exception cref="DocumentError">The name is no file name, or exists.</exception>
   public static Document create(BattleProject project, string name)
   {
      string stem = name.Trim();

      if (stem.Length == 0 || Path.GetFileName(stem) != stem || stem.StartsWith('.'))
      {
         throw new DocumentError($"{Checks.quote(name)}: a scenario name is a plain file name (no folders)");
      }

      stem = stem.EndsWith(ScenarioFiles.SUFFIX, StringComparison.Ordinal) ? stem[..^ScenarioFiles.SUFFIX.Length]
         : stem;
      string path = Path.Combine(ScenarioFiles.folder(project), stem + ScenarioFiles.SUFFIX);

      if (File.Exists(path))
      {
         throw new DocumentError($"{ScenarioFiles.relative(project, path)} already exists");
      }

      JsonObject made = start(project, stem);
      Directory.CreateDirectory(ScenarioFiles.folder(project));
      new Document(made, path, ScenarioFiles.SCHEMA).save();
      return ScenarioFiles.open(project, path);
   }

   /// <summary>A new scenario: the battle's first two parties, or a creature where there is none.</summary>
   public static JsonObject start(BattleProject project, string name)
   {
      List<string> parties = project.names(PARTIES);
      return new JsonObject
      {
         ["schema"] = ScenarioFiles.SCHEMA, ["name"] = name, [SEED] = DEFAULT_SEED,
         [PARTIES] = new JsonArray(Enumerable.Range(0, FOE_SIDE + 1).Select(side =>
         {
            JsonObject party = new()
            {
               ["side"] = (long)side, ["controller"] = side == FOE_SIDE ? DEFAULT_CONTROLLER : PLAYER_CONTROLLER,
            };

            if (side < parties.Count)
            {
               party[PARTY_DATA] = parties[side];
            }
            else
            {
               party.put("flags", side == FOE_SIDE ? new JsonArray([UNOWNED]) : null);
               party[MEMBERS] = new JsonArray([member(project)]);
            }

            return party;
         })),
      };
   }

   /// <summary>Adds a foe's party with one member.</summary>
   public static void add_party(BattleProject project, JsonObject scenario)
   {
      scenario.array_or_new(PARTIES).Add(new JsonObject
      {
         ["side"] = (long)FOE_SIDE, ["controller"] = DEFAULT_CONTROLLER,
         [MEMBERS] = new JsonArray([member(project, scenario)]),
      });
   }

   /// <summary>Adds a member to a party of its own members.</summary>
   /// <exception cref="DocumentError">The party is one of the data.</exception>
   public static void add_member(BattleProject project, JsonObject scenario, int party)
   {
      if (party_at(scenario, party) is not JsonObject found || found.ContainsKey(PARTY_DATA))
      {
         throw new DocumentError("Pick a party with its own members (not a party of the data) first.");
      }

      JsonObject made = member(project, scenario, party);
      found.array_or_new(MEMBERS).Add(made);
   }

   /// <summary>Sets a party's row; one that no longer is a party of the data gets that party's members.</summary>
   public static void set_party(BattleProject project, JsonObject scenario, int index, JsonObject party)
   {
      JsonObject old = party_at(scenario, index) ?? [];

      if (party.ContainsKey(PARTY_DATA))
      {
         party.Remove(MEMBERS);
      }
      else if (!party.ContainsKey(MEMBERS))
      {
         party[MEMBERS] = data_members(project, old.text(PARTY_DATA));
      }

      scenario.array(PARTIES)![index] = party;
   }

   /// <summary>The members a scenario's party has: its own, or those of the battle's party it names.</summary>
   public static List<JsonObject> members(BattleProject project, JsonObject? party)
   {
      return (party?.text(PARTY_DATA) is string name ? project.data_of(PARTIES).named(PARTIES, name) : party)?
         .objects(MEMBERS).ToList() ?? [];
   }

   /// <summary>A party of a scenario, or null.</summary>
   public static JsonObject? party_at(JsonObject scenario, int index)
   {
      return scenario.array(PARTIES) is JsonArray parties && index >= 0 && index < parties.Count
         ? parties[index] as JsonObject : null;
   }

   /// <summary>The level of a new member: that of the party's last one, or of the battle's first party.</summary>
   public static long new_level(BattleProject project, JsonObject? scenario = null, int? party = null)
   {
      IEnumerable<JsonObject> beside =
         scenario is not null && party is int index ? party_at(scenario, index)?.objects(MEMBERS).Reverse() ?? [] : [];
      IEnumerable<JsonObject> first = project.data_of(PARTIES).objects(PARTIES).FirstOrDefault()?
         .objects(MEMBERS) ?? [];
      long most = LevelRules.most(project);
      long given = beside.Concat(first).Select(one => one.get(LEVEL)).OfType<long>().FirstOrDefault(most);
      return Math.Clamp(given, 1, most);
   }

   /// <summary>The file of a scenario's expected transcript, or null.</summary>
   public static string? expected_path(Document scenario)
   {
      return scenario.data.text(EXPECT) is string relative ? Path.Combine(scenario.folder, relative) : null;
   }

   /// <summary>Keeps a run's transcript as the expected one and saves the scenario.</summary>
   /// <returns>The transcript's file.</returns>
   public static string save_expected(Document scenario, string transcript)
   {
      string relative = scenario.data.text(EXPECT) ?? Path.GetFileNameWithoutExtension(scenario.path) + EXPECTED_SUFFIX;
      string path = Path.Combine(scenario.folder, relative);
      Directory.CreateDirectory(Path.GetDirectoryName(path)!);
      File.WriteAllText(path, transcript);

      if (scenario.data.text(EXPECT) != relative)
      {
         scenario.edit("Save as expected", () => scenario.data[EXPECT] = relative);
      }

      if (scenario.dirty)
      {
         scenario.save();
      }

      return path;
   }

   /// <summary>Where a transcript differs from the expected one, or null when it is the same.</summary>
   public static string? difference(string expected, string transcript, string name)
   {
      const string END = "<end>";

      if (expected == transcript)
      {
         return null;
      }

      string[] wanted = lines(expected);
      string[] got = lines(transcript);
      int most = Math.Max(wanted.Length, got.Length);
      int at = Enumerable.Range(0, most).FirstOrDefault(i => line(wanted, i) != line(got, i), most);
      return at == most ? $"{name}: differs only in line endings"
         : $"{name}:{at + 1}\n  expected: {line(wanted, at)}\n  bench:    {line(got, at)}";

      static string line(string[] lines, int index) => index < lines.Length ? lines[index] : END;
   }

   private static string[] lines(string text)
   {
      string[] all = text.ReplaceLineEndings("\n").Split('\n');
      return all[^1].Length == 0 ? all[..^1] : all;
   }

   private static JsonObject member(BattleProject project, JsonObject? scenario = null, int? party = null)
   {
      string species = project.names(SPECIES).FirstOrDefault() ??
                       throw new DocumentError("the battle data has no species to put in a scenario");
      return new JsonObject { [SPECIES] = species, [LEVEL] = new_level(project, scenario, party) };
   }

   private static JsonArray data_members(BattleProject project, string? name)
   {
      IEnumerable<JsonObject> found = name is null ? []
         : project.data_of(PARTIES).named(PARTIES, name)?.objects(MEMBERS) ?? [];
      return new JsonArray(found.Select(one => new JsonObject(
         one.Where(entry => ScenarioCells.MEMBERS.Any(column => column.key == entry.Key))
            .Select(entry => KeyValuePair.Create(entry.Key, JsonValues.copy(entry.Value))))));
   }
}
