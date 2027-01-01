using System.Globalization;
using Jade.Core.Battles;
using Jade.Core.Battles.Previews;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>The fields for the creature that a record preview tries: its species and its roles' values.</summary>
internal sealed class RecordValues(BattlePanel panel, string key)
{
   private const string HEX = "0x";

   private readonly Dictionary<string, string> typed = [];
   private string? species;
   private string more = "";

   /// <summary>The species, or null for none.</summary>
   public string? picked_species => species == Fields.NONE ? null : species;

   /// <summary>Makes the fields.</summary>
   public Node node(BattleProject battle)
   {
      List<string> names = battle.names("species");
      species = species is not null && names.Prepend(Fields.NONE).Contains(species) ? species
         : names.FirstOrDefault() ?? Fields.NONE;
      List<string> roles = RecordPreview.input_roles(battle);
      return Fields.column(
         Fields.choice("Species", names.Prepend(Fields.NONE), species, name => set(() => species = name)),
         new Table([new TableColumn("Role"), new TableColumn("Value", CellKind.Text)],
                   roles.Select(IReadOnlyList<TableCell> (role) => [role, typed.GetValueOrDefault(role, "0")]).ToList())
         { key = key + " values", commit = (row, _, text) => set(() => typed[roles[row]] = text.Trim()) },
         new TextField("More roles", more, text => set(() => more = text.Trim()))
         { placeholder = "ROLE=V ... (roles no expression reads)" });
   }

   /// <summary>The values typed, by role.</summary>
   /// <exception cref="DocumentError">One of them is no number.</exception>
   public JsonObject values(BattleProject battle)
   {
      JsonObject found = [];

      foreach (string role in RecordPreview.input_roles(battle))
      {
         string text = typed.GetValueOrDefault(role, "0");
         found[role] = number_of(text.Length > 0 ? text : "0") ??
                       throw new DocumentError($"{role}: a whole number (decimal or 0x...), got {JsonText.repr(text)}");
      }

      foreach (string pair in more.Split(' ', StringSplitOptions.RemoveEmptyEntries))
      {
         string[] parts = pair.Split('=', 2);
         found[parts[0]] = (parts.Length > 1 ? number_of(parts[1]) : null) ??
                           throw new DocumentError($"more roles look like seed=12345, got {JsonText.repr(pair)}");
      }

      return found;
   }

   /// <summary>A number typed as decimal or hexadecimal digits, or null.</summary>
   public static long? number_of(string text)
   {
      text = text.Trim();
      bool is_hex = text.StartsWith(HEX, StringComparison.OrdinalIgnoreCase);
      return long.TryParse(is_hex ? text[HEX.Length..] : text,
                           is_hex ? NumberStyles.HexNumber : NumberStyles.AllowLeadingSign,
                           CultureInfo.InvariantCulture, out long number) ? number : null;
   }

   private void set(Action change)
   {
      change();
      panel.refresh();
   }
}
