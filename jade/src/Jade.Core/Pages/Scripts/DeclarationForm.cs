using Jade.Core.Panels;
using Jade.Core.Scripts;

namespace Jade.Core.Pages.Scripts;

/// <summary>Asks for a new flag or variable.</summary>
/// <param name="project">The scripts.</param>
/// <param name="first_source">The source it is added to unless the user picks another.</param>
internal sealed class DeclarationForm(ScriptProject project, string first_source) : Panel
{
   private static readonly string[] kinds = ["flag", "var"];

   private bool is_variable;
   private string name = "";
   private string lifetime = ScriptProject.lifetimes[0];
   private string type = ScriptProject.types[0];
   private bool is_ranged;
   private long lowest;
   private long highest = byte.MaxValue;

   public override string id => "declaration";

   public override string title => "Declare a flag or variable";

   public string source { get; private set; } = first_source;

   public ScriptDeclaration declaration => new(is_variable, name.Trim())
   {
      lifetime = lifetime, type = type, range = is_variable && is_ranged ? (lowest, highest) : null,
   };

   public override Node view()
   {
      return new Column(
         Choice.of("Kind", kinds, is_variable ? kinds[1] : kinds[0], kind => set(() => is_variable = kind == kinds[1])),
         new TextField("Name", name, text => set(() => name = text)) { live = true },
         Choice.of("In file", project.sources, source, picked => set(() => source = picked)),
         Choice.of("Lifetime", ScriptProject.lifetimes, lifetime, picked => set(() => lifetime = picked)),
         Choice.of("Type", ScriptProject.types, type, picked => set(() => type = picked))
            with { enabled = is_variable },
         new Row(new Check("Range", is_ranged, on => set(() => is_ranged = on)) { enabled = is_variable },
                 new NumberField(null, lowest, 0, int.MaxValue, value => set(() => lowest = (long)value))
                 {
                    enabled = is_variable, key = "lowest",
                 },
                 new Label(".."),
                 new NumberField(null, highest, 0, int.MaxValue, value => set(() => highest = (long)value))
                 {
                    enabled = is_variable, key = "highest",
                 }),
         new Label("Permanent values are kept; daily ones clear at the day rollover; area ones when the player " +
                   "leaves an outdoor area; map ones on every map change; session ones live in RAM only (never " +
                   "saved, cleared at a new game)."),
         is_variable ? new Label(end_note()) : null);
   }

   private string end_note()
   {
      Json.JsonObject? vm = project.manifest.data.child("vm");
      long top = type == "u8" ? byte.MaxValue : type == "u16" ? ushort.MaxValue : -1;

      if (ScriptProject.wraps(type, is_ranged ? lowest : 0, is_ranged ? highest : top, vm))
      {
         return "It wraps: the manifest's vm vars switch is wrap and it has its type's whole range.";
      }

      return "It saturates at its range's ends" +
             (vm?.text("vars") == "wrap" ? " (vm vars wrap: only a whole-range u8 / u16 wraps)." : ".");
   }

   private void set(Action change)
   {
      change();
      refresh();
   }
}
