using Jade.Core.Panels;
using Jade.Core.Plugins;

namespace Jade.Core.Pages.Plugins;

/// <summary>Asks for the arguments of a plugin's command.</summary>
/// <param name="command">The command.</param>
internal sealed class CommandForm(PluginCommand command) : Panel
{
   private const string LEFT_OUT = "(left out)";
   private const int LIST_LINES = 3;

   private readonly Dictionary<CommandArgument, string> texts = [];
   private readonly HashSet<CommandArgument> switched_on = [];

   public override string id => "plugin_command";

   public override string title => $"{command.group} {command.name}";

   /// <summary>Whether everything that must be given is.</summary>
   public bool is_complete => command.arguments.All(argument => !argument.is_required ||
                                                                values_of(argument).Count > 0);

   /// <summary>The arguments as the command line has them.</summary>
   public List<string> arguments
   {
      get
      {
         List<string> flags = [.. command.arguments.Where(switched_on.Contains).Select(argument => argument.flag!)];
         List<string> placed = [];

         foreach (CommandArgument argument in command.arguments)
         {
            List<string> values = values_of(argument);

            if (argument.flag is null)
            {
               placed.AddRange(values);
            }
            else if (argument.kind == ArgumentKind.List && values.Count > 0)
            {
               // The values of a list end at the next flag.
               flags.InsertRange(0, [argument.flag, .. values]);
            }
            else
            {
               flags.AddRange(values.SelectMany(value => with_value(argument.flag, value)));
            }
         }

         bool looks_like_flag = placed.Any(value => value.StartsWith('-'));
         bool ends_with_list = flags.Count > 0 && placed.Count > 0 && command.arguments.Any(
            argument => argument is { flag: not null, kind: ArgumentKind.List } && values_of(argument).Count > 0);
         return [.. flags, .. looks_like_flag || ends_with_list ? ["--"] : Array.Empty<string>(), .. placed];
      }
   }

   public override Node view()
   {
      return new Column(
      [
         command.help.Length > 0 ? new Label(command.help) : null,
         .. command.arguments.Select((argument, i) => control(argument) with { key = $"{i}", tip = argument.help }),
      ]);
   }

   private Node control(CommandArgument argument)
   {
      string label = argument.name + (argument.is_required ? " *" : "");
      string? hint = argument.usual is null ? null : $"default: {argument.usual}";

      if (argument.kind == ArgumentKind.Switch)
      {
         return new Check(argument.flag ?? argument.name, switched_on.Contains(argument), on =>
         {
            _ = on ? switched_on.Add(argument) : switched_on.Remove(argument);
            refresh();
         });
      }

      if (argument.kind == ArgumentKind.Text && argument.choices.Count > 0)
      {
         List<string> options = [LEFT_OUT, .. argument.choices];
         return Choice.of(label, options, texts.GetValueOrDefault(argument, LEFT_OUT),
                          name => put(argument, name == LEFT_OUT ? "" : name));
      }

      return new TextField(label, texts.GetValueOrDefault(argument, ""), text => put(argument, text))
      {
         live = true, lines = argument.kind == ArgumentKind.Text ? 1 : LIST_LINES,
         placeholder = argument.kind == ArgumentKind.Text ? hint : "one value on each line",
         suggestions = argument.choices,
      };
   }

   private void put(CommandArgument argument, string text)
   {
      if (text.Length == 0)
      {
         texts.Remove(argument);
      }
      else
      {
         texts[argument] = text;
      }

      refresh();
   }

   private List<string> values_of(CommandArgument argument)
   {
      return texts.GetValueOrDefault(argument) is not string text ? []
         : argument.kind == ArgumentKind.Text ? [text]
         : text.ReplaceLineEndings("\n").Split('\n', StringSplitOptions.RemoveEmptyEntries).ToList();
   }

   /// <summary>A flag and its value; joined where that is possible, so the value may start with a dash.</summary>
   private static List<string> with_value(string flag, string value)
   {
      return flag.StartsWith("--", StringComparison.Ordinal) ? [$"{flag}={value}"] : [flag, value];
   }
}
