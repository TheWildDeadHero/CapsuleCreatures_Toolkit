using Jade.Core.Bestiaries;
using Jade.Core.Compilers.Bestiaries;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages;

/// <summary>The parameters every entry has.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class BestiaryParametersTab(BestiaryPanel panel) : BestiaryTab(panel, "parameters", "Parameters")
{
   private const string STORAGE = "storage";
   private const string ITEM_KIND = "of";
   private const string DEFAULT = "default";
   private const string ADD = "Add parameter";

   /// <summary>The settings in the form's order.</summary>
   private static readonly (string key, string label)[] settings =
   [
      (STORAGE, "Storage"), ("bits", "Bits"), ("min", "Lowest"), ("max", "Highest / most characters"),
      ("choices", "Choices (a, b)"), ("flags", "Flags (a, b)"), (ITEM_KIND, "Item kind"), ("length", "Most items"),
      (DEFAULT, "Default"),
   ];

   private static readonly HashSet<string> numbers = ["bits", "min", "max", "length"];
   private static readonly HashSet<string> name_lists = ["choices", "flags"];

   /// <summary>What a list's items may be.</summary>
   private static readonly string[] item_kinds = [.. BestiaryFormat.kinds.Where(kind => kind != BestiaryFormat.TEXT)];

   private readonly Draft<Typed> draft = new();
   private string? chosen;

   /// <inheritdoc/>
   public override Node view(Bestiary bestiary)
   {
      List<JsonObject> parameters = bestiary.parameters;
      chosen = choice_of(chosen, Bestiary.names(parameters));
      return panes(
         new Column(
            new Label("Parameters (every entry has each)"),
            FormParts.list("parameters", parameters.Select(entry), chosen, name =>
            {
               chosen = name;
               panel.refresh();
            }),
            new Row(
            [
               new Button("Add", () => panel.start(add)) { key = "add parameter", tip = "A new parameter" },
               new Button("Rename", () => panel.start(rename))
               {
                  key = "rename parameter", tip = "Every entry's value follows",
               },
               new Button("Remove", () => change_chosen("Remove parameter", "parameter", chosen,
                                                        (b, name) => b.remove_parameter(name)))
               {
                  key = "remove parameter", tip = "With every entry's value of it",
               },
               .. movers("parameter", by => change_chosen("Move parameter", "parameter", chosen,
                                                          (b, name) => b.move_parameter(name, by))),
            ])
            {
               wraps = true,
            }),
         new Scroll(form(bestiary)));
   }

   private static ListEntry entry(JsonObject parameter)
   {
      string name = text_of(parameter, "name");
      string saved = parameter.text(STORAGE) == BestiaryFormat.SAVE ? " (save)" : "";
      return new ListEntry(name, $"{name}: {parameter.text("kind")}{saved}");
   }

   private Typed typed_of(Bestiary bestiary)
   {
      JsonObject? parameter = chosen is null ? null : bestiary.parameter(chosen);
      return draft.of(chosen, parameter, () => new Typed(parameter));
   }

   private Column form(Bestiary bestiary)
   {
      if (chosen is null)
      {
         return new Column();
      }

      Typed typed = typed_of(bestiary);
      List<string> taken = BestiaryEdits.parameter_kinds.Contains(typed.kind) ? BestiaryEdits.settings_of(typed.kind)
         : [];
      return new Column(
      [
         Choice.of("Kind", BestiaryEdits.parameter_kinds, typed.kind, kind =>
         {
            typed.kind = kind;
            panel.refresh();
         }),
         .. settings.Where(s => taken.Contains(s.key)).Select(s => field(typed, s.key, s.label)),
         new Check("Drop every entry's value of it", typed.drops_values, on => typed.drops_values = on)
         {
            tip = "Without it a change the existing values do not fit is refused",
         },
         new Row(new Button("Apply", () => apply(bestiary)) { tip = "Change the parameter (checked by the compiler)" }),
      ]);
   }

   private static Node field(Typed typed, string key, string label)
   {
      string text = typed.texts[key];

      if (key is STORAGE or ITEM_KIND)
      {
         IReadOnlyList<string> options = key == STORAGE ? BestiaryFormat.storages : item_kinds;
         return Choice.of(label, options, text.Length > 0 ? text : options[0], picked => typed.texts[key] = picked) with
         {
            key = key,
         };
      }

      return new TextField(label, text, given => typed.texts[key] = given) { key = key, placeholder = "(the default)" };
   }

   private static JsonObject settings_typed(Typed typed)
   {
      List<string> taken = BestiaryEdits.settings_of(typed.kind);
      JsonObject given = [];

      foreach ((string key, _) in settings.Where(s => taken.Contains(s.key)))
      {
         string text = typed.texts[key].Trim();
         given[key] = key switch
         {
            STORAGE => text == BestiaryFormat.SAVE ? text : null,
            ITEM_KIND => text.Length > 0 ? text : item_kinds[0],
            _ when text.Length == 0 => null,
            _ when numbers.Contains(key) => BestiaryTexts.whole(text) ?? throw new DocumentError(
               $"{key}: a whole number, got {JsonText.repr(text)}"),
            _ when name_lists.Contains(key) => new JsonArray(BestiaryTexts.split(text)),
            _ => BestiaryTexts.parse_value(new JsonObject { ["kind"] = typed.kind, ["of"] = given.get(ITEM_KIND) },
                                           text),
         };
      }

      return given;
   }

   private void apply(Bestiary bestiary)
   {
      if (chosen is not string name)
      {
         panel.explain_missing("Apply", "parameter");
         return;
      }

      Typed typed = typed_of(bestiary);
      JsonObject given;

      try
      {
         given = settings_typed(typed);
      }
      catch (DocumentError e)
      {
         panel.tell($"Apply: {e.Message}");
         return;
      }

      if (panel.change($"Parameter {name}", b => b.set_parameter(name, typed.kind, given, typed.drops_values)))
      {
         draft.drop();
         panel.refresh();
      }
   }

   private async Task add()
   {
      if (await ask(ADD, "Name of the new parameter:") is not string name ||
          await panel.host.ask_choice(ADD, "Kind:", BestiaryEdits.parameter_kinds) is not int index)
      {
         return;
      }

      string kind = BestiaryEdits.parameter_kinds[index];

      if (await needed_settings(kind) is JsonObject needed &&
          panel.change(ADD, b => b.add_parameter(name, kind, needed)))
      {
         chosen = name;
      }
   }

   /// <summary>Asks for what a parameter of a kind can't be without; null when cancelled.</summary>
   private async Task<JsonObject?> needed_settings(string kind)
   {
      if (kind == BestiaryFormat.LIST)
      {
         return await panel.host.ask_choice(ADD, "Item kind:", item_kinds) is int of
            ? new JsonObject { [ITEM_KIND] = item_kinds[of] }
            : null;
      }

      if (kind is not (BestiaryFormat.CHOICE or BestiaryFormat.FLAGS))
      {
         return [];
      }

      (string key, string label) = settings.Single(s => s.key == (kind == BestiaryFormat.CHOICE ? "choices" : "flags"));
      return await ask(ADD, $"{label}:") is string names
         ? new JsonObject { [key] = new JsonArray(BestiaryTexts.split(names)) }
         : null;
   }

   private async Task rename()
   {
      if (chosen is not string old)
      {
         panel.explain_missing("Rename parameter", "parameter");
      }
      else if (await ask("Rename parameter", "New name:", old) is string name &&
               panel.change("Rename parameter", b => b.rename_parameter(old, name)))
      {
         chosen = name;
      }
   }

   /// <summary>The form's fields as typed.</summary>
   private sealed class Typed
   {
      /// <summary>Starts with what a parameter says.</summary>
      public Typed(JsonObject? parameter)
      {
         kind = parameter?.text("kind") ?? "";
         texts = settings.ToDictionary(s => s.key, s => parameter?.get(s.key) switch
         {
            null => "",
            object value when s.key == DEFAULT => BestiaryTexts.format_value(parameter, value),
            JsonArray names when name_lists.Contains(s.key) => string.Join(", ", names.OfType<string>()),
            object value => Compilers.Overworld.Rules.text_of(value),
         });
      }

      /// <summary>The parameter's kind.</summary>
      public string kind { get; set; }

      /// <summary>Whether the entries' values go.</summary>
      public bool drops_values { get; set; }

      /// <summary>The other fields' texts.</summary>
      public Dictionary<string, string> texts { get; }
   }
}
