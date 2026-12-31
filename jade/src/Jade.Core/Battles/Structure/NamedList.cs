using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>A list of named entries of the structure whose changes keep the battle compiling.</summary>
/// <param name="key">Its key.</param>
/// <param name="noun">What one entry is called.</param>
/// <param name="most">Most entries.</param>
/// <param name="check">Compiles the section alone, or null.</param>
internal sealed record NamedList(string key, string noun, int most, Action<BattleProject>? check = null)
{
   /// <summary>The entries that have a name.</summary>
   public List<JsonObject> all(BattleProject project)
   {
      return project.data_of(key).objects(key).Where(one => one.text(Given.NAME) is not null).ToList();
   }

   /// <summary>The names.</summary>
   public List<string> names(BattleProject project) => project.data_of(key).names(key);

   /// <summary>The entry with a name.</summary>
   public JsonObject entry(BattleProject project, string name)
   {
      return project.data_of(key).named(key, name) ?? throw new DocumentError(
         $"no {noun} {JsonText.repr(name)} ({short_noun}s: {or_none(names(project))})");
   }

   /// <summary>A name a new or renamed entry may take.</summary>
   public string check_name(BattleProject project, string name, string? current = null)
   {
      name = name.Trim();
      return name.Length == 0 ? throw new DocumentError($"a {noun} needs a name")
         : name != current && names(project).Contains(name)
            ? throw new DocumentError($"there is already a {noun} {JsonText.repr(name)}") : name;
   }

   /// <summary>Refuses one more entry than the engine holds.</summary>
   public void check_room(BattleProject project)
   {
      if (all(project).Count >= most)
      {
         throw new DocumentError($"at most {most} {noun}s");
      }
   }

   /// <summary>Changes the section.</summary>
   public void change(BattleProject project, Action change)
   {
      project.guarded(change, check is null ? null : () => check(project));
   }

   /// <summary>Puts an entry in.</summary>
   public void insert(BattleProject project, JsonObject entry, int? at = null)
   {
      change(project, () => live(project).insert(entry, at));
   }

   /// <summary>Takes an entry out.</summary>
   public void remove(BattleProject project, string name)
   {
      JsonObject one = entry(project, name);
      change(project, () => live(project).take(one));
   }

   /// <summary>Exchanges an entry with a neighbour.</summary>
   public void move(BattleProject project, string name, int by)
   {
      List<string> all = names(project);
      int from = all.IndexOf(name);

      if (from < 0)
      {
         throw new DocumentError($"no {noun} {JsonText.repr(name)}");
      }

      if (from + by >= 0 && from + by < all.Count)
      {
         change(project, () => live(project).move(entry(project, name), by));
      }
   }

   /// <summary>Gives an entry's key a value; null or the usual value takes it away.</summary>
   public void set(BattleProject project, string name, string part, object? value, object? usual = null)
   {
      JsonObject one = entry(project, name);
      change(project, () => one.put(part, Equals(value, usual) ? null : value));
   }

   /// <summary>Gives an entry a label; none is its name.</summary>
   public void set_label(BattleProject project, string name, string label, int longest)
   {
      label = label.Trim();

      if (Compilers.Battles.Checks.length(label) > longest)
      {
         throw new DocumentError($"a label is at most {longest} letters");
      }

      set(project, name, "label", label.Length > 0 ? label : name, name);
   }

   /// <summary>Names in a refusal, or that there are none.</summary>
   public static string or_none(IEnumerable<string?> names) => Compilers.Battles.Checks.listed(names);

   private string short_noun => noun == "combination method" ? "method" : noun;

   private JsonArray live(BattleProject project) => project.data_of(key).array_or_new(key);
}

/// <summary>Checks that several sections share.</summary>
internal static class Asked
{
   /// <summary>One of some names.</summary>
   public static string choice(string? value, IEnumerable<string> choices, string what, string none = "")
   {
      List<string> names = choices.ToList();
      return value is not null && names.Contains(value) ? value : throw new DocumentError(
         $"{what}: one of {(names.Count > 0 ? string.Join(", ", names) : none)} (got {JsonText.repr(value)})");
   }

   /// <summary>A number typed as such, else the text; null for nothing.</summary>
   public static object? expression(string? text)
   {
      text = text?.Trim() ?? "";
      return text.Length == 0 ? null : number_or_name(text);
   }

   /// <summary>A number typed as such, else the text.</summary>
   public static object number_or_name(string text)
   {
      return text.Length > 0 && text.All(char.IsAsciiDigit) && long.TryParse(text, out long number) ? number : text;
   }

   /// <summary>The names in a text with commas.</summary>
   public static List<string> names(string text)
   {
      return text.Split(',', StringSplitOptions.TrimEntries | StringSplitOptions.RemoveEmptyEntries).ToList();
   }
}
