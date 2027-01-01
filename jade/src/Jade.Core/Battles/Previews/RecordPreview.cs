using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Previews;

/// <summary>A derived role of a record.</summary>
/// <param name="index">The generation entry that derives it.</param>
/// <param name="role">The role.</param>
/// <param name="state">Whether the record stores it, computes it on read, or doesn't hold it.</param>
/// <param name="value">What the engine reads.</param>
/// <param name="rederived">What the engine writes when it derives the role again, or null.</param>
internal sealed record DerivedRow(int index, string role, string state, object? value, object? rederived);

/// <summary>A creature sent to this game.</summary>
/// <param name="made">What arrived.</param>
/// <param name="record">Its values with the missing derived ones worked out.</param>
/// <param name="rederived">The roles worked out again.</param>
/// <param name="bytes">The size of the data sent.</param>
internal sealed record SentRecord(ImportedRecord made, JsonObject record, List<string> rederived, int bytes);

/// <summary>Tries a creature's record: its derived roles and its way into another game.</summary>
internal static class RecordPreview
{
   private const string SPECIES = "species_key";
   private const string STORED = "stored";
   private const string UNSTORED = "unstored";
   private const string NOT_HELD = "not held";
   private const string WHERE = "preview";

   /// <summary>The roles the generation's expressions read.</summary>
   public static List<string> input_roles(BattleProject project)
   {
      if (project.compile().battle is not BattleInfo battle)
      {
         return [];
      }

      HashSet<string> used = [.. derived_entries(battle).SelectMany(one => one.entry.formula!.tree.used_inputs())];
      return GenerationCompiler.inputs_of(battle.layout).Where(one => used.Contains(one.Key)).Select(one =>
                                                                                                     one.Value.role)
         .Where(role => role != SPECIES).Distinct().ToList();
   }

   /// <summary>Every derived role of a record as the engine reads and writes it.</summary>
   public static List<DerivedRow> derived(BattleProject project, string? species, JsonObject values)
   {
      BattleInfo battle = project.compiled_or_throw();
      JsonObject record = record_of(battle, species, values);

      try
      {
         JsonObject read = GrowthValues.derived(battle, record);
         JsonObject written = GrowthValues.derived_again(battle, record, []);
         return derived_entries(battle).Select(one =>
         {
            string state = battle.layout.find(one.entry.role) is not null ? STORED
               : battle.layout.find_unstored(one.entry.role) is not null ? UNSTORED : NOT_HELD;
            return new DerivedRow(one.index, one.entry.role, state, read.get(one.entry.role),
                                  state == STORED ? written.get(one.entry.role) : null);
         }).ToList();
      }
      catch (ManifestError error)
      {
         throw new DocumentError(error.Message);
      }
   }

   /// <summary>Sends a record to this game.</summary>
   /// <param name="project">The game it comes to.</param>
   /// <param name="species">Its species in the sending game, or null.</param>
   /// <param name="values">Its other values.</param>
   /// <param name="sender">The battle data of the sending game, or null for this one.</param>
   public static SentRecord transfer(BattleProject project, string? species, JsonObject values, string? sender)
   {
      BattleInfo receiver = project.compiled_or_throw();
      BattleInfo from = sender is null ? receiver : compiled(sender);

      try
      {
         TransferTable sending = table_of(from);
         JsonObject sent = new(record_of(from, species, values).Where(one => sending.layout.find(one.Key) is not null));
         byte[] data = RecordExchange.send(sending, sent);
         ImportedRecord made = RecordExchange.receive(table_of(receiver), data);

         if (made.is_egg && !hatches(receiver))
         {
            throw new DocumentError("EggRefused");
         }

         JsonObject record = GrowthValues.derived_again(receiver, made.record, [.. made.received]);
         List<string> rederived = derived_entries(receiver).Select(one => one.entry.role)
            .Where(role => !made.received.Contains(role) && record.ContainsKey(role)).ToList();
         return new SentRecord(made, record, rederived, data.Length);
      }
      catch (ManifestError error)
      {
         throw new DocumentError(error.Message);
      }
   }

   /// <summary>A role's value as text.</summary>
   public static string text_of(object? value) => value switch
   {
      null => "",
      JsonObject stats => string.Join(" ", stats.Select(one => $"{one.Key} {one.Value}")),
      JsonArray list => string.Join(" ", list),
      _ => value.ToString() ?? "",
   };

   private static bool hatches(BattleInfo battle)
   {
      int flags = battle.combine.eggs?.flags ?? battle.combine.transfer_flags;
      return (flags & NurseryCompiler.TRANSFER_HATCH) != 0;
   }

   private static List<(int index, GenerationEntry entry)> derived_entries(BattleInfo battle)
   {
      return battle.generation.Select((entry, i) => (i, entry))
         .Where(one => one.entry.kind == GenerationCompiler.DERIVED).ToList();
   }

   private static JsonObject record_of(BattleInfo battle, string? species, JsonObject values)
   {
      JsonObject record = new(values);

      if (species is not null)
      {
         SpeciesInfo one = battle.species.FirstOrDefault(entry => entry.name == species) ??
                           throw new DocumentError($"no species {Checks.quote(species)}");
         record[SPECIES] = (long)one.key;
      }

      return record;
   }

   private static TransferTable table_of(BattleInfo battle)
   {
      return TransferTable.compile(battle.layout, battle.stats.Select(stat => (stat.name, stat.transfer)).ToList(),
                                   WHERE);
   }

   private static BattleInfo compiled(string path)
   {
      try
      {
         return BattleCompiler.compile(path, new BattleOptions());
      }
      catch (Exception error) when (error is ManifestError or IOException or UnauthorizedAccessException)
      {
         throw new DocumentError($"the sending battle data {Path.GetFileName(path)}: {error.Message}");
      }
   }
}
