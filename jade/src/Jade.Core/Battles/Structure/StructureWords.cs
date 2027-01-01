using System.Text.RegularExpressions;
using Jade.Core.Compilers.Battles;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>An expression of the structure.</summary>
/// <param name="holder">The object that holds it.</param>
/// <param name="key">Its key.</param>
/// <param name="label">What refusals call it.</param>
/// <param name="records">The names of the creatures it can read as NAME.word.</param>
internal sealed record WordHolder(JsonObject holder, string key, string label, IReadOnlySet<string> records);

/// <summary>
/// Finds the words the structure's rules read (moves, items, roles, flags) and lets them follow a new name: the lead
/// rules, the field actions' requirements, the combination methods, the nurseries and the calls.
/// </summary>
internal static partial class StructureWords
{
   private const string SCRIPT = "script";
   private const string FIELD_ACTIONS = FieldCompiler.ACTIONS;
   private const string STEP_EFFECTS = FieldCompiler.STEPS;

   private static readonly string[] half_suffixes = ["_hi", "_lo"];
   private static readonly string[] script_lists = [FIELD_ACTIONS, STEP_EFFECTS];
   private static readonly IReadOnlySet<string> no_records = new HashSet<string>();

   /// <summary>Every expression of the rules.</summary>
   public static List<WordHolder> holders(JsonObject data)
   {
      List<WordHolder> found = [];

      foreach (string key in new[] { "when", FieldCompiler.HOOK_WHEN })
      {
         if (data.child(FieldCompiler.LEAD) is JsonObject lead && lead.text(key) is not null)
         {
            found.Add(new WordHolder(lead, key, $"{FieldCompiler.LEAD}.{key}", no_records));
         }
      }

      foreach ((int i, JsonObject action) in data.objects(FIELD_ACTIONS).Index())
      {
         if (action.text("requires") is not null)
         {
            found.Add(new WordHolder(action, "requires",
                                     $"{FIELD_ACTIONS}[{i}] {shown(action.get(Given.NAME))}: requires", no_records));
         }
      }

      foreach (JsonObject method in data.objects(CombineCompiler.KEY))
      {
         found.AddRange(CombineWords.conditions(method));
         found.AddRange(CombineWords.expressions(method));
      }

      found.AddRange(Nurseries.expressions(data));
      found.AddRange(Calls.expressions(data));
      return found;
   }

   /// <summary>Finds words, and gives them new ones.</summary>
   /// <param name="data">The structure.</param>
   /// <param name="renamed">The new word for a word it follows, or null.</param>
   /// <param name="writes">Whether to write the new words.</param>
   /// <returns>The labels of the expressions that hold one.</returns>
   public static List<string> follow(JsonObject data, Func<string, string?> renamed, bool writes)
   {
      List<string> found = [];

      foreach (WordHolder one in holders(data))
      {
         bool is_found = false;
         string text = one.holder.text(one.key)!;
         string changed = word().Replace(text, match =>
         {
            string? now = renamed_in(match.Value);
            is_found |= now is not null;
            return now ?? match.Value;
         });

         if (is_found)
         {
            found.Add(one.label);

            if (writes && changed != text)
            {
               one.holder[one.key] = changed;
            }
         }

         string? renamed_in(string whole)
         {
            int dot = whole.IndexOf('.');

            if (dot < 0 || !one.records.Contains(whole[..dot]))
            {
               return renamed(whole);
            }

            string rest = whole[(dot + 1)..];
            return rest.Contains('.') && renamed(rest) is string now ? $"{whole[..dot]}.{now}" : null;
         }
      }

      return found;
   }

   /// <summary>Follows a move's new name.</summary>
   public static List<string> follow_move(JsonObject data, string old, string? name)
   {
      return follow(data, [FieldCompiler.move_word(old)], name is null ? null : [FieldCompiler.move_word(name)]);
   }

   /// <summary>Follows a passive's new name.</summary>
   public static List<string> follow_passive(JsonObject data, string old, string? name)
   {
      return follow(data, [FieldCompiler.passive_word(old)], name is null ? null : [FieldCompiler.passive_word(name)]);
   }

   /// <summary>The words that name an item.</summary>
   public static List<string> item_words(string name)
   {
      string word = Checks.ident(name).ToLowerInvariant();
      return [word, $"{WhenScope.ITEM}.{word}"];
   }

   /// <summary>Follows an item's new name.</summary>
   public static List<string> follow_item(JsonObject data, string old, string? name)
   {
      return follow(data, item_words(old), name is null ? null : item_words(name));
   }

   /// <summary>The words that read a role: whole, and its halves.</summary>
   public static List<string> role_words(string name) => [name, .. half_suffixes.Select(suffix => name + suffix)];

   /// <summary>Follows a role's new name.</summary>
   public static List<string> follow_role(JsonObject data, string old, string? name)
   {
      Dictionary<string, string> words = role_words(old).Zip(role_words(name ?? old)).ToDictionary();
      return follow(data, whole =>
      {
         int dot = whole.IndexOf('.');
         return dot > 0 && whole[..dot] == old && whole[(dot + 1)..].All(char.IsAsciiDigit) && dot + 1 < whole.Length
            ? $"{name ?? old}{whole[dot..]}" : words.GetValueOrDefault(whole);
      }, name is not null);
   }

   /// <summary>Follows a species field's new name.</summary>
   public static List<string> follow_species_field(JsonObject data, string old, string? name)
   {
      return follow(data, [GenerationCompiler.SPECIES_PREFIX + old],
                    name is null ? null : [GenerationCompiler.SPECIES_PREFIX + name]);
   }

   /// <summary>Follows a stat's new name.</summary>
   public static List<string> follow_stat(JsonObject data, string old, string? name)
   {
      return follow(data, words(old), name is null ? null : words(name));

      static List<string> words(string stat)
      {
         return [WhenScope.STAT_PREFIX + stat, .. RecordLayout.PER_STAT_ROLES.Select(role => $"{role}.{stat}")];
      }
   }

   /// <summary>Follows a flag's or variable's new name.</summary>
   public static List<string> follow_game_name(JsonObject data, string kind, string old, string? name)
   {
      return follow(data, [$"{kind}.{old}"], name is null ? null : [$"{kind}.{name}"]);
   }

   /// <summary>Follows a script's new name.</summary>
   public static List<string> follow_script(JsonObject data, string old, string? name)
   {
      List<string> found = [];

      foreach (string key in script_lists)
      {
         foreach ((int i, JsonObject entry) in data.objects(key).Index())
         {
            entry.follow(SCRIPT, old, name, $"{key}[{i}] {shown(entry.get(Given.NAME))}: {SCRIPT}", found);
         }
      }

      return [.. found, .. Nurseries.follow_script(data, old, name), .. Calls.follow_script(data, old, name)];
   }

   /// <summary>A value as refusals print it.</summary>
   public static string shown(object? value) => value as string ?? JsonText.repr(value);

   private static List<string> follow(JsonObject data, List<string> old, List<string>? now)
   {
      Dictionary<string, string> words = [];

      foreach ((string from, string to) in old.Zip(now ?? old))
      {
         words[from] = to;
      }

      return follow(data, words.GetValueOrDefault, now is not null);
   }

   [GeneratedRegex(@"(?<![A-Za-z0-9_.])[A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z0-9_]+)*(?![A-Za-z0-9_.])")]
   private static partial Regex word();
}
