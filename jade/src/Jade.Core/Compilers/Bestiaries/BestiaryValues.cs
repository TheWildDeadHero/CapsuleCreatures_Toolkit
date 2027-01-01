using Jade.Core.Compilers.Overworld;
using Jade.Core.Json;
using Jade.Core.Text;
using static Jade.Core.Compilers.Bestiaries.BestiaryFormat;

namespace Jade.Core.Compilers.Bestiaries;

/// <summary>What an entry changes of the habitat its species' encounters give.</summary>
/// <param name="added">Areas added, by number.</param>
/// <param name="removed">Areas taken out.</param>
/// <param name="is_hidden">Whether the game shows the habitat as unknown.</param>
public sealed record HabitatOverride(IReadOnlyList<int> added, IReadOnlyList<int> removed, bool is_hidden);

/// <summary>Turns the values of a bestiary into numbers.</summary>
/// <param name="battle">The battle data's names, or null when the game has none.</param>
/// <param name="areas">The areas.</param>
/// <param name="codepage">The game's code page.</param>
internal sealed class BestiaryValues(BattleNames? battle, IReadOnlyList<BestiaryArea> areas, CodePage codepage)
{
   private static readonly TextRules plain = new() { markup = false };
   private readonly List<string> area_names = areas.Select(area => area.name).ToList();

   /// <summary>A species' number.</summary>
   public int species_index(object? name, string where)
   {
      return battle?.species_index(name, where) ?? throw new ManifestError(
         $"{where}: names a species, but the project names no battle manifest (\"battle\")");
   }

   /// <summary>A parameter's value: a number, the numbers of a list, or the codes of a text.</summary>
   public object read(BestiaryParameter parameter, object? value, string where)
   {
      if (!parameter.is_list)
      {
         return parameter.kind == TEXT ? text(parameter, value, where) : scalar(parameter, value, where);
      }

      return value is JsonArray listed && listed.Count <= parameter.most_items
         ? listed.Index().Select(item => scalar(parameter, item.Item, $"{where}[{item.Index}]")).ToList()
         : throw new ManifestError($"{where}: a list of up to {parameter.most_items} values");
   }

   /// <summary>The value of an entry that gives none.</summary>
   public object default_of(BestiaryParameter parameter, string where)
   {
      return parameter switch
      {
         { given_default: object given } => read(parameter, given, $"{where} default"),
         { is_list: true } => new List<long>(),
         { kind: TEXT } => text(parameter, "", $"{where} default"),
         { kind: SPECIES or AREA } => (long)NO_VALUE,
         { kind: NUMBER } => Math.Clamp(0, parameter.lowest, parameter.highest),
         _ => 0L,
      };
   }

   /// <summary>An entry's change of its habitat.</summary>
   public HabitatOverride read_override(object? value, string where)
   {
      JsonObject given = check_keys(value, "override", where);
      List<int> added = named_areas(given, "add", where);
      List<int> removed = named_areas(given, "remove", where);

      if (added.Intersect(removed).Any())
      {
         throw new ManifestError($"{where}: an area is both added and removed");
      }

      return given.get("hidden", false) is bool is_hidden
         ? new HabitatOverride(added, removed, is_hidden)
         : throw new ManifestError($"{where} hidden: true or false");
   }

   private List<int> named_areas(JsonObject given, string key, string where)
   {
      return given.get(key, new JsonArray()) is JsonArray names
         ? names.Select(name => area_index(name, $"{where} {key}")).ToList()
         : throw new ManifestError($"{where} {key}: a list of area names");
   }

   private int area_index(object? name, string where)
   {
      int index = area_names.position(name);
      return index >= 0 ? index : throw new ManifestError(
         $"{where}: unknown area {JsonText.repr(name)} ({area_names.listed("the manifest declares none")})");
   }

   private long scalar(BestiaryParameter parameter, object? value, string where)
   {
      switch (parameter.kind)
      {
         case NUMBER:
            return integer(value, parameter.lowest, parameter.highest, where);

         case CHOICE:
            int choice = parameter.choices.position(value);
            return choice >= 0 ? choice : throw new ManifestError(
               $"{where}: unknown choice {JsonText.repr(value)} ({string.Join(", ", parameter.choices)})");

         case FLAGS:
            return mask(parameter, value, where);

         case SPECIES:
            return species_index(value, where);

         default:
            return area_index(value, where);
      }
   }

   private static long mask(BestiaryParameter parameter, object? value, string where)
   {
      if (value is not JsonArray names || names.Select(Rules.text_of).Distinct().Count() != names.Count)
      {
         throw new ManifestError($"{where}: a list of flag names, each once");
      }

      return names.Aggregate(0L, (mask, name) =>
      {
         int flag = parameter.flags.position(name);
         return flag >= 0 ? mask | 1L << flag : throw new ManifestError(
            $"{where}: unknown flag {JsonText.repr(name)} ({string.Join(", ", parameter.flags)})");
      });
   }

   private List<int> text(BestiaryParameter parameter, object? value, string where)
   {
      List<int> codes = codepage.encode(value as string ?? throw new ManifestError($"{where}: expected a text"),
                                        where, plain);
      return codes.Count - 1 <= parameter.most_characters
         ? codes
         : throw new ManifestError(
            $"{where}: {codes.Count - 1} characters; at most {parameter.most_characters}");
   }
}
