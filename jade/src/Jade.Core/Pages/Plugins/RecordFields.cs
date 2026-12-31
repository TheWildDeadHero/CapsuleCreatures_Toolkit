using System.Globalization;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Plugins;

namespace Jade.Core.Pages.Plugins;

/// <summary>The form of a plugin's block: a control for each field its connector declares.</summary>
internal static class RecordFields
{
   private const string NO_REFERENCE = "(none)";
   private const int JSON_LINES = 4;
   private const int NUMBER_DECIMALS = 3;
   private const double NUMBER_STEP = 0.1;

   /// <summary>The form.</summary>
   /// <param name="schema">The block's fields.</param>
   /// <param name="block">Its values; a field that must be given may be missing.</param>
   /// <param name="can_edit">Whether the record has the block.</param>
   /// <param name="names">Gives the names of a kind of thing.</param>
   /// <param name="set">Changes a field; the value is worked out when it is called.</param>
   public static Column view(ConnectorField schema, JsonObject block, bool can_edit, Func<string, List<string>> names,
                      Action<string, Func<object?>> set)
   {
      return new Column(schema.fields.Select(entry =>
      {
         (string key, ConnectorField field) = entry;
         string usual = field.has_default ? $" (default: {JsonText.format_flat(field.missing)})" : "";
         Node made = control(field, field.title ?? key, block.get(key), names, value => set(key, value)) with
         {
            key = key, enabled = can_edit, tip = (field.help + usual).Trim() is { Length: > 0 } tip ? tip : null,
         };
         return (Node?)made;
      }).ToList());
   }

   private static Node control(ConnectorField field, string label, object? value, Func<string, List<string>> names,
                               Action<Func<object?>> set)
   {
      switch (field.type)
      {
         case "integer":
            return new NumberField(label, number(value), field.lowest, field.highest, given => set(() => (long)given));

         case "number":
            return new NumberField(label, number(value), field.lowest, field.highest,
               given => set(() => rounded(given)))
            {
               decimals = NUMBER_DECIMALS, step = NUMBER_STEP,
            };

         case "boolean":
            return new Check(label, value is true, on => set(() => on));

         case "choice":
            return Choice.of(label, field.choices, value as string, name => set(() => name));

         case "ref":
            // A name the game does not have yet is allowed; the check says so.
            return new TextField(label, value as string ?? NO_REFERENCE,
                                 text => set(() => text is NO_REFERENCE or "" ? null : text))
            {
               suggestions = [NO_REFERENCE, .. names(field.kind)],
            };

         case "text":
            return new TextField(label, value as string ?? "", text => set(() => text));

         default:
            // Lists, nested blocks and types that are not known yet.
            return new TextField(label, JsonText.format_flat(value),
                                 text => set(() => text.Trim().Length == 0 ? null : JsonText.parse(text)))
            {
               lines = JSON_LINES, mono = true, placeholder = "JSON",
            };
      }
   }

   private static double? number(object? value)
   {
      return value is long or double ? Convert.ToDouble(value, CultureInfo.InvariantCulture) : null;
   }

   private static object rounded(double given)
   {
      double value = Math.Round(given, NUMBER_DECIMALS);
      return value == Math.Floor(value) ? (long)value : value;
   }
}
