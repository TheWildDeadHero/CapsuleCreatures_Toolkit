using Jade.Core.Battles.Bench;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>A passive slot as lists show it.</summary>
/// <param name="index">Its place.</param>
/// <param name="name">Its name.</param>
/// <param name="is_rolled">Whether new creatures may get it by chance.</param>
/// <param name="species">How many species have a passive in it.</param>
/// <param name="members">How many party members use it.</param>
internal sealed record PassiveSlotRow(int index, string name, bool is_rolled, int species, int members);

/// <summary>The passive slots of a species, of which each creature has one.</summary>
internal static class PassiveSlots
{
   /// <summary>The structure's key.</summary>
   public const string KEY = "passive_slots";

   private const string ROLLED = "rolled";
   private const string PASSIVES = "passives";
   private const string MEMBER = "passive";
   private const string SELECTOR = "passive_selector";
   private const string USUAL = "passive";

   /// <summary>Whether the structure lists slots of its own.</summary>
   public static bool is_stated(BattleProject project) => project.structure.data.ContainsKey(KEY);

   /// <summary>The names of the slots.</summary>
   public static List<string> names(BattleProject project)
   {
      return project.structure.data.array(KEY) is null ? [USUAL] : project.structure.data.names(KEY);
   }

   /// <summary>The slots as lists show them.</summary>
   public static List<PassiveSlotRow> rows(BattleProject project)
   {
      List<string> all = names(project);
      List<JsonArray> species = species_passives(project);
      List<int?> used = members(project).Select(one => slot_of(one.member, all)).ToList();
      return all.Select((name, i) => new PassiveSlotRow(
         i, name, project.structure.data.named(KEY, name)?.get(ROLLED) is not false,
         species.Count(list => list.Count > i && list[i] is not null), used.Count(one => one == i))).ToList();
   }

   /// <summary>The highest slot a record can hold, or null without a role for it.</summary>
   public static long? selector_max(BattleProject project)
   {
      return !Record.role_names(project).Contains(SELECTOR) ? null : Record.role_max(project, SELECTOR);
   }

   /// <summary>What uses a slot.</summary>
   public static List<string> users(BattleProject project, string name)
   {
      int at = index_of(project, name);
      List<string> all = names(project);
      List<string> found = project.battle.data.objects(BattleKinds.SPECIES)
         .Where(one => one.array(PASSIVES) is JsonArray list && list.Count > at && list[at] is not null)
         .Select(one => $"species {one[Given.NAME]}").ToList();

      foreach (JsonObject party in project.battle.data.objects(BattleKinds.PARTIES))
      {
         found.AddRange(party.objects("members").Index()
            .Where(one => one.Item.ContainsKey(MEMBER) && slot_of(one.Item, all) == at)
            .Select(one => $"party {party[Given.NAME]} member {one.Index}"));
      }

      return found;
   }

   /// <summary>Adds a slot.</summary>
   public static void add(BattleProject project, string name, bool is_rolled = true, int? at = null)
   {
      name = check_name(project, name);
      int count = names(project).Count;
      int most = limit(project);

      if (count >= most)
      {
         throw new DocumentError($"at most {most} passive slots (the engine's limit on every target)");
      }

      int place = Math.Clamp(at ?? count, 0, count);
      change(project, () =>
      {
         JsonObject entry = new() { [Given.NAME] = name };
         entry.put(ROLLED, is_rolled ? null : false);

         foreach (JsonArray list in species_passives(project).Where(list => list.Count > place))
         {
            list.Insert(place, null);
            trim(list);
         }

         follow(project, slot => slot >= place ? slot + 1 : slot, "Add passive slot");
         live(project).Insert(place, entry);
      });
   }

   /// <summary>Removes a slot with the passives in it.</summary>
   /// <returns>What used it.</returns>
   public static List<string> remove(BattleProject project, string name)
   {
      int at = index_of(project, name);

      if (names(project).Count <= 1)
      {
         throw new DocumentError("a structure has at least one passive slot");
      }

      List<string> lost = users(project, name);
      change(project, () =>
      {
         foreach (JsonArray list in species_passives(project).Where(list => list.Count > at))
         {
            list.RemoveAt(at);
            trim(list);
         }

         live(project).take(project.structure.data.named(KEY, name));
         follow(project, slot => slot == at ? null : slot > at ? slot - 1 : slot, "Remove passive slot");
      });
      return lost;
   }

   /// <summary>Renames a slot; the party members that name it follow.</summary>
   public static void rename(BattleProject project, string old, string name)
   {
      index_of(project, old);
      name = check_name(project, name, old);

      if (name == old)
      {
         return;
      }

      change(project, () =>
      {
         foreach ((string _, JsonObject member) in members(project).Where(one => one.member.text(MEMBER) == old))
         {
            member[MEMBER] = name;
         }

         live(project).OfType<JsonObject>().First(one => one.text(Given.NAME) == old)[Given.NAME] = name;
      });
   }

   /// <summary>Moves a slot up or down; species and party members follow.</summary>
   public static void move(BattleProject project, string name, int by)
   {
      int from = index_of(project, name);
      int to = from + by;

      if (to < 0 || to >= names(project).Count)
      {
         return;
      }

      change(project, () =>
      {
         foreach (JsonArray list in species_passives(project))
         {
            list.AddRange(Enumerable.Repeat<object?>(null, Math.Max(0, Math.Max(from, to) + 1 - list.Count)));
            (list[from], list[to]) = (list[to], list[from]);
            trim(list);
         }

         JsonArray all = live(project);
         (all[from], all[to]) = (all[to], all[from]);
         follow(project, slot => slot == from ? to : slot == to ? from : slot, "Move passive slot");
      });
   }

   /// <summary>Lets new creatures get a slot by chance, or not.</summary>
   public static void set_rolled(BattleProject project, string name, bool is_rolled)
   {
      int at = index_of(project, name);
      change(project, () => ((JsonObject)live(project)[at]!).put(ROLLED, is_rolled ? null : false));
   }

   /// <summary>What a removal or a move does to creatures in saved games, or null for nothing.</summary>
   /// <param name="project">The battle.</param>
   /// <param name="name">The slot.</param>
   /// <param name="by">How far it moves; null for a removal.</param>
   public static string? saved_records_warning(BattleProject project, string name, int? by = null)
   {
      if (selector_max(project) is null)
      {
         return null;
      }

      List<string> all = names(project);
      int at = index_of(project, name);
      string keep = $"Saved creature records keep the slot number their {SELECTOR} role holds (the data's numbers " +
                    "follow, saved games do not)";

      if (by is not int step)
      {
         IEnumerable<string> shifted = Enumerable.Range(at, all.Count - 1 - at)
            .Select(i => $"those of {repr(all[i])} the passive of {repr(all[i + 1])}");
         string empty = $"those of {repr(all[^1])} (number {all.Count - 1}, then no slot) the first filled rolled " +
                        "slot's passive";
         return $"{keep}: after the removal saved creatures get another passive: " +
                $"{string.Join("; ", shifted.Append(empty))}.";
      }

      int to = at + step;
      return to < 0 || to >= all.Count ? null
         : $"{keep}: after the move saved creatures of slot {at} ({repr(name)}) get the passive of {repr(all[to])} " +
           $"and those of slot {to} ({repr(all[to])}) the passive of {repr(name)}.";
   }

   /// <summary>How many slots there are and what the record can hold.</summary>
   public static string budget(BattleProject project)
   {
      List<string> targets = project.targets();
      int count = names(project).Count;
      string text = $"{count}/{limit(project)} passive slots ({string.Join(", ", targets)})";

      if (selector_max(project) is not long top)
      {
         return $"{text}; the record has no {SELECTOR} role (every creature has the first slot)";
      }

      return $"{text}; {SELECTOR} holds 0-{top}{(count - 1 <= top ? "" : $": too narrow for slot {count - 1}")}";
   }

   private static string repr(string name) => JsonText.repr(name);

   private static int limit(BattleProject project)
   {
      return Targets.least(project.targets(), one => one.max_passive_slots);
   }

   private static int index_of(BattleProject project, string name)
   {
      List<string> all = names(project);
      int at = all.IndexOf(name);
      return at >= 0 ? at
         : throw new DocumentError($"no passive slot {repr(name)} (slots: {string.Join(", ", all)})");
   }

   private static string check_name(BattleProject project, string name, string? current = null)
   {
      if (!Checks.is_identifier(name.Trim()))
      {
         throw new DocumentError($"a passive slot's name is a lower-case identifier (got {repr(name)})");
      }

      name = name.Trim();
      return name == current || !names(project).Contains(name) ? name
         : throw new DocumentError($"there is already a passive slot {repr(name)}");
   }

   private static void change(BattleProject project, Action change)
   {
      project.guarded(change, () => SpeciesCompiler.compile_slots(project.structure.data.get(KEY), limit(project),
                                                                  "structure"));
   }

   private static JsonArray live(BattleProject project)
   {
      if (project.structure.data.array(KEY) is JsonArray given)
      {
         return given;
      }

      JsonArray made = new([new JsonObject { [Given.NAME] = USUAL, [ROLLED] = true }]);
      project.structure.data[KEY] = made;
      return made;
   }

   private static List<JsonArray> species_passives(BattleProject project)
   {
      return project.battle.data.objects(BattleKinds.SPECIES).Select(one => one.array(PASSIVES)).OfType<JsonArray>()
                    .ToList();
   }

   private static void trim(JsonArray passives)
   {
      while (passives.Count > 0 && passives[^1] is null)
      {
         passives.RemoveAt(passives.Count - 1);
      }
   }

   private static List<(string party, JsonObject member)> members(BattleProject project)
   {
      return (from party in project.battle.data.objects(BattleKinds.PARTIES)
              from member in party.objects("members")
              select (party.text(Given.NAME) ?? "", member)).ToList();
   }

   private static int? slot_of(JsonObject member, List<string> names) => member.get(MEMBER, 0L) switch
   {
      string name when names.Contains(name) => names.IndexOf(name),
      long number when number >= 0 && number < names.Count => (int)number,
      _ => null,
   };

   private static void follow(BattleProject project, Func<int, int?> moved, string label)
   {
      List<string> all = names(project);

      foreach ((string _, JsonObject member) in members(project))
      {
         if (member.get(MEMBER) is long number)
         {
            member.put(MEMBER, moved((int)number) is int slot ? (long)slot : null);
         }
         else if (member.text(MEMBER) is string name && !all.Contains(name))
         {
            member.Remove(MEMBER);
         }
      }

      ScenarioFiles.follow_slots(project, moved, label);
   }
}
