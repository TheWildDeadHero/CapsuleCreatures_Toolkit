using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Panels;
using FieldInfo = Jade.Core.Battles.Structure.FieldInfo;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>Data of the game's own that every species has.</summary>
internal sealed class SpeciesFieldsPanel : BattlePanel
{
   private const long NEW_WIDTH = 8;
   private const int NAME_COLUMN = 1;
   private const int WIDTH_COLUMN = 2;
   private const int DEFAULT_COLUMN = 3;
   private const int VALUES_COLUMN = 5;

   private const string NOTE =
      "Numeric data every species has (Content > Species gives each species' values; a species that gives none has " +
      "the default). The generation list's derived expressions read a field as species.NAME. Type a name, width or " +
      "default to change it. A field with named values takes one of these names.";

   private readonly RowPart table;

   /// <summary>Makes the panel.</summary>
   public SpeciesFieldsPanel(BattlePage page) : base(page) => table = new RowPart(this, "species fields");

   /// <inheritdoc/>
   public override string id => "species_fields";

   /// <inheritdoc/>
   public override string title => "Species fields";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      List<FieldInfo> rows = SpeciesFields.all(battle);
      return new Scroll(Fields.column(
         Fields.note(NOTE),
         Fields.note($"{rows.Count}/{SpeciesCompiler.MAX_FIELDS} species fields (the engine's limit); each up to " +
                     $"{SpeciesCompiler.MAX_FIELD_BITS} bits; read as species.NAME"),
         table.node(
            [
               new TableColumn("#"), new TableColumn("Name", CellKind.Text),
               new TableColumn("Width (bits)", CellKind.Text)
               {
                  tip = $"1-{SpeciesCompiler.MAX_FIELD_BITS} bits",
               },
               new TableColumn("Default", CellKind.Text), new TableColumn("Highest"),
               new TableColumn("Named values", CellKind.Text) { tip =
                                                               "names in order, with commas between; none: numbers" },
               new TableColumn($"{word("species", true)} with their own"), new TableColumn("Read by"),
            ],
            rows.Select(IReadOnlyList<TableCell> (one, i) =>
            [
               Fields.shown((long)i), one.name, Fields.shown(one.width),
               new TableCell(Fields.shown(one.usual))
               {
                  style = one.is_usual_stated ? TextStyle.Normal : TextStyle.Muted,
                  tip = one.is_usual_stated ? null : "Not stated: the engine's 0",
               },
               Fields.shown(one.max), string.Join(", ", one.values),
               string.Join(", ", SpeciesFields.users(battle, one.name)),
               string.Join(", ", SpeciesFields.readers(battle, one.name)),
            ]),
            new RowActions
            {
               commit = (row, column, text) => change(rows[row], column, text.Trim()), add_text = "Add...",
               add = () => ask_name("Add species field", "", name => edit(
                  "Add species field", () => SpeciesFields.add(project, name, NEW_WIDTH)),
                  "Name (lower-case, e.g. gender_ratio):"),
               remove = row => edit("Remove species field", () => SpeciesFields.remove(project, rows[row].name)),
               move = (row, by) => edit("Move species field", () => SpeciesFields.move(project, rows[row].name, by)),
            })));
   }

   private void change(FieldInfo field, int column, string text)
   {
      switch (column)
      {
         case NAME_COLUMN:
            edit("Rename species field", () => SpeciesFields.rename(project, field.name, text));
            break;
         case WIDTH_COLUMN when Fields.typed(text) is long width:
            edit("Species field", () => SpeciesFields.set_width(project, field.name, width));
            break;
         case WIDTH_COLUMN:
            report("width: a whole number");
            break;
         case DEFAULT_COLUMN when text.Length == 0 || field.values.Count > 0 || Fields.typed(text) is not null:
            object? value = text.Length == 0 ? null : Fields.typed(text) is long number ? number : text;
            edit("Species field", () => SpeciesFields.set_default(project, field.name, value));
            break;
         case DEFAULT_COLUMN:
            report("default: a whole number");
            break;
         case VALUES_COLUMN:
            change_values(field, Asked.names(text));
            break;
      }
   }

   // One changed name in its place renames the value; what names it follows.
   private void change_values(FieldInfo field, List<string> wanted)
   {
      List<int> changed = wanted.Count != field.values.Count ? []
         : Enumerable.Range(0, wanted.Count).Where(i => wanted[i] != field.values[i]).ToList();

      if (changed.Count == 1 && !field.values.Contains(wanted[changed[0]]))
      {
         edit("Rename value", () => SpeciesFields.rename_value(project, field.name, field.values[changed[0]],
                                                               wanted[changed[0]]));
      }
      else
      {
         edit("Species field values", () => SpeciesFields.set_values(project, field.name, wanted));
      }
   }
}
