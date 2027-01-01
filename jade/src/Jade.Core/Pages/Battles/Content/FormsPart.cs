using Jade.Core.Battles;
using Jade.Core.Battles.Content;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Content;

/// <summary>The forms of a species.</summary>
/// <param name="panel">The species' panel.</param>
internal sealed class FormsPart(BattlePanel panel)
{
   private const string TYPES = "types";
   private const string BASE = "base";
   private const string LABEL = "Set form";
   private readonly RowPart rows = new(panel, "forms");

   /// <summary>The forms, and the picked one's fields.</summary>
   public Node node(BattleProject battle, string species)
   {
      List<FormRow> forms = GrowthEdits.forms(battle, species);
      FormRow? now = rows.picked(forms.Count) is int at ? forms[at] : null;
      return Fields.column(
         rows.node(
            [
               new TableColumn("Form"), new TableColumn("Name"), new TableColumn("Overrides"), new TableColumn("When"),
               new TableColumn("On"),
            ],
            forms.Select(IReadOnlyList<TableCell> (one) =>
            [
               Fields.shown((long)one.form), one.name,
               one.overrides.Count > 0 ? string.Join(", ", one.overrides) : "-", one.when ?? "(effect logic)",
               one.on is null ? "(auto)" : string.Join(", ", one.on),
            ]),
            new RowActions
            {
               add_text = "Add...",
               add = () => panel.ask_name("Add form", "", name => add(species, name),
                                          "Name (base: the rule back to the species' own form):"),
               remove = row => remove(species, forms[row].name),
               more = row => [new Button("Rename...", () =>
                                         panel.ask_name("Rename form", forms[row!.Value].name, name =>
                  panel.edit("Rename form", () => GrowthEdits.rename_form(panel.project, species, forms[row.Value].name,
                                                                        name)))) { enabled = row is not null }],
            }),
         now is null ? null : form(battle, species, now));
   }

   private void add(string species, string name)
   {
      bool is_base = name.Equals(GrowthCompiler.BASE_FORM, StringComparison.OrdinalIgnoreCase);
      panel.edit("Add form", () => GrowthEdits.add_form(panel.project, species, name, is_base ? "1" : null));
   }

   private void remove(string species, string name)
   {
      panel.start(async () =>
      {
         if (GrowthEdits.removal_warning(panel.project, species, name) is not string warning ||
             await panel.host.confirm("Remove form", $"{warning}\n\nRemove it anyway?", "Remove"))
         {
            panel.edit("Remove form", () => GrowthEdits.remove_form(panel.project, species, name));
         }
      });
   }

   private Group form(BattleProject battle, string species, FormRow row)
   {
      JsonObject one = GrowthEdits.form(battle, species, row.name);
      List<string> users = GrowthEdits.form_users(battle, row.name);
      return Fields.group(row.name,
         row.is_base ? null : Fields.row(
            Fields.names("Types (empty: the species')", one.texts(TYPES), names => put(
               TYPES, names.Count > 0 ? new JsonArray(names) : null)),
            Fields.names("Base stats, one per stat (empty: the species')",
                         (one.array(BASE) ?? []).Select(Fields.shown), set_base),
            Fields.text("Front sprite (empty: the species')", one.get("front"),
                        sprite => put("front", sprite?.Trim()))),
         Fields.expression("When (empty: only effect logic `form WHO NAME` chooses it)", row.when,
                           text => put(GrowthEdits.WHEN, text.Length > 0 ? text : null)),
         row.when is null ? null
            : TransformsPart.triggers(row.on, wanted => put(GrowthEdits.ON, wanted)),
         Fields.note($"Effect logic naming it: {NamedList.or_none(users)}"));

      void put(string field, object? value)
      {
         panel.edit(LABEL, () => GrowthEdits.set_form(panel.project, species, row.name, field, value));
      }

      void set_base(List<string> texts)
      {
         List<long?> values = texts.Select(Fields.typed).ToList();

         if (values.Contains(null))
         {
            panel.report("base: whole numbers, comma separated");
            return;
         }

         put(BASE, values.Count > 0 ? new JsonArray(values.Select(value => (object?)value)) : null);
      }
   }
}
