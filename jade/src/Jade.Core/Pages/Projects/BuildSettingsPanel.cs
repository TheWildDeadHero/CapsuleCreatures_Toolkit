using Jade.Core.Documents;
using Jade.Core.Panels;
using Jade.Core.Projects;

namespace Jade.Core.Pages.Projects;

/// <summary>The engine's build settings of the game.</summary>
/// <param name="page">The Project page.</param>
internal sealed class BuildSettingsPanel(ProjectPage page) : PagePanel
{
   private const double KEY_WIDTH = 230;
   private const double VALUE_WIDTH = 160;

   /// <summary>The values settings had before they were unticked; ticking one again brings its value back.</summary>
   private readonly Dictionary<string, object> remembered = [];

   public override string id => "build";

   public override string title => "Build settings";

   public override Node view()
   {
      if (page.project is not Document project)
      {
         return new Label("No project open.");
      }

      List<SettingRow> rows;

      try
      {
         rows = BuildSettings.rows(project);
      }
      catch (DocumentError e)
      {
         return new Label($"error: {e.Message}", TextStyle.Error);
      }

      return new Scroll(new Column(
      [
         new Label("Runtime build settings", TextStyle.Heading),
         new Label("Unchecked settings use the engine's default. A CMake cache variable of the same name (for " +
                   "example CAPSULE_VRAM_BUDGET_CYCLES) overrides every game's value."),
         .. rows.Select(row => setting_row(project, row)),
         new Group("WAITCNT fields (GBA)", wait_fields(project, rows)),
         .. BuildSettings.problems(project).Select(problem => new Label(
            $"{(problem.is_error ? "error" : "warning")}: {problem.text}",
            problem.is_error ? TextStyle.Error : TextStyle.Warning)),
      ]));
   }

   private Row setting_row(Document project, SettingRow row)
   {
      BuildSetting setting = row.setting;
      return new Row(
         new Check(setting.key, row.is_given, on => attempt(() => use(project, row, on)))
         {
            width = KEY_WIDTH,
            tip = row.problem ??
                  $"Set {setting.key} for this game (unchecked: engine default {setting.show(setting.missing)})",
         },
         value_field(project, row) with { enabled = row.is_given, width = VALUE_WIDTH },
         new Label($"{setting.text}. Default {setting.show(setting.missing)}.") { weight = 1 })
      {
         key = setting.key,
      };
   }

   private Node value_field(Document project, SettingRow row)
   {
      BuildSetting setting = row.setting;

      if (setting.is_hex)
      {
         return new TextField(null, row.shown, text => change(project, row, text.Trim())) { problem = row.problem };
      }

      if (setting.is_power_of_two)
      {
         List<int> powers = [];

         for (int power = setting.lowest; power <= setting.highest; power += power)
         {
            powers.Add(power);
         }

         return new Choice(null, powers.Select(power => power.ToString()).ToList(), powers.IndexOf(row.value),
                           picked => change(project, row, (long)powers[picked]));
      }

      return new NumberField(null, row.value, setting.lowest, setting.highest,
                             value => change(project, row, (long)value))
      {
         step = setting.multiple,
      };
   }

   private Column wait_fields(Document project, List<SettingRow> rows)
   {
      SettingRow row = rows.First(found => found.setting.key == BuildSetting.WAIT_STATES);
      return new Column(WaitStates.fields.Select(Node (field) => new Choice(
         field.label, field.choices.Select(text_of).ToList(), WaitStates.choice(field, row.value),
         picked => attempt(() => BuildSettings.set_wait_field(project, field, field.choices[picked])))
      {
         enabled = row.is_given, key = field.name,
      }).ToList());
   }

   private static string text_of(object choice)
   {
      return choice switch
      {
         1L => "1 cycle",
         long cycles => $"{cycles} cycles",
         _ => (string)choice,
      };
   }

   private void use(Document project, SettingRow row, bool on)
   {
      string key = row.setting.key;

      if (on)
      {
         BuildSettings.set(project, key, remembered.GetValueOrDefault(key, (long)row.value));
      }
      else
      {
         remembered[key] = (long)row.value;
         BuildSettings.clear(project, key);
      }
   }

   private void change(Document project, SettingRow row, object value)
   {
      // Typing the value that is there, in either way of writing it, changes nothing.
      if (value.ToString() != row.shown && value.ToString() != row.value.ToString())
      {
         attempt(() => BuildSettings.set(project, row.setting.key, value));
      }
      else
      {
         refresh();
      }
   }
}
