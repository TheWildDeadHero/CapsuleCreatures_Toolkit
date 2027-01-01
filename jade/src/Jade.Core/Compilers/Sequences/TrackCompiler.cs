using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Sequences;

/// <summary>Compiles the tracks of a sequence: macros, labels and loops.</summary>
/// <param name="owner">The sequence's compiler.</param>
/// <param name="macros">The sequence's macros.</param>
/// <param name="page">The game's code page.</param>
internal sealed class TrackCompiler(SequenceCompiler owner, JsonObject macros, CodePage page)
{
   private const int MAX_MACRO_DEPTH = 8;
   private const int MAX_LOOP_DEPTH = 2;

   /// <summary>The value that stands for the current entry of a list.</summary>
   private const string ITEM = "$item";

   private readonly CommandEncoder encoder = new(owner, page);
   private int expansions;

   /// <summary>Compiles a track.</summary>
   public List<SequenceCommand> compile(object? track, string where)
   {
      Dictionary<string, int> labels = [];
      List<SequenceCommand> made = [];
      List<(int place, object? label, string where)> jumps = [];
      Stack<(int place, string op)> loops = [];
      int number = 0;

      foreach (object? given in expand(track, where, 0))
      {
         string at = $"{where} cmd {number++}";
         JsonObject command = given is JsonObject found && found.ContainsKey("op") ? found
            : throw new ManifestError($"{at}: command must be an object with 'op'");
         string op = CommandEncoder.check(command, at);

         switch (op)
         {
            case "label":
               string label = JsonText.repr(command.get("name"));

               if (!labels.TryAdd(label, made.Count))
               {
                  throw new ManifestError($"{at}: label {label} defined twice");
               }

               continue;

            case "next":
               end_loop(made, loops, at);
               continue;

            case "repeat" or "for_each":
               if (loops.Count >= MAX_LOOP_DEPTH)
               {
                  throw new ManifestError($"{at}: loops nested deeper than {MAX_LOOP_DEPTH}");
               }

               loops.Push((made.Count, op));
               break;

            case "jump" or "if":
               jumps.Add((made.Count, command.get("to"), at));
               break;
         }

         if (command.get("asset") is ITEM && loops.All(loop => loop.op != "for_each"))
         {
            throw new ManifestError($"{at}: $item used outside for_each");
         }

         made.AddRange(encoder.encode(op, command, at));
      }

      if (loops.Count > 0)
      {
         throw new ManifestError($"{where}: {loops.Peek().op} without next");
      }

      if (made.Count == 0 || made[^1].op is not (SequenceOp.end or SequenceOp.jump or SequenceOp.@goto))
      {
         made.Add(new SequenceCommand(SequenceOp.end));
      }

      set_jumps(made, labels, jumps);
      return made;
   }

   private static void end_loop(List<SequenceCommand> made, Stack<(int place, string op)> loops, string where)
   {
      if (!loops.TryPop(out (int place, string op) loop))
      {
         throw new ManifestError($"{where}: next without repeat/for_each");
      }

      if (!has_wait(made, loop.place + 1, made.Count))
      {
         throw new ManifestError($"{where}: {loop.op} body has no wait (would run in zero time)");
      }

      // The loop's command knows where it ends: after its "next".
      made[loop.place] = made[loop.place] with { c = (uint)made.Count + 1 };
      made.Add(new SequenceCommand(SequenceOp.next));
   }

   private static void set_jumps(List<SequenceCommand> made, Dictionary<string, int> labels,
                                 List<(int place, object? label, string where)> jumps)
   {
      foreach ((int place, object? label, string where) in jumps)
      {
         if (!labels.TryGetValue(JsonText.repr(label), out int target))
         {
            throw new ManifestError($"{where}: unknown label {JsonText.repr(label)}");
         }

         made[place] = made[place] with { b = (uint)target };

         if (target <= place && !has_wait(made, target, place))
         {
            throw new ManifestError($"{where}: loop back to {JsonText.repr(label)} has no wait (would spin forever)");
         }
      }
   }

   /// <summary>Whether time passes in a range of commands.</summary>
   private static bool has_wait(List<SequenceCommand> made, int first, int end)
   {
      return made[first..end].Any(c => c.op == SequenceOp.wait_for || c is { op: SequenceOp.wait, b: > 0 });
   }

   /// <summary>The commands with every macro written out.</summary>
   private List<object?> expand(object? track, string where, int depth)
   {
      if (depth > MAX_MACRO_DEPTH)
      {
         throw new ManifestError($"{where}: macros nested more than {MAX_MACRO_DEPTH} deep (recursive?)");
      }

      List<object?> commands = [];
      int number = 0;

      foreach (object? command in SequenceValues.items(track, where))
      {
         if (command is JsonObject use && use.text("op") == "use")
         {
            object? name = use.get("macro");
            List<object?> body = body_of(use, name, $"{where} cmd {number}");
            commands.AddRange(expand(new JsonArray(body), $"{where} > macro {name}", depth + 1));
         }
         else
         {
            commands.Add(command);
         }

         number++;
      }

      return commands;
   }

   private List<object?> body_of(JsonObject use, object? name, string where)
   {
      if (name is not string known || macros.child(known) is not JsonObject macro)
      {
         throw new ManifestError($"{where}: unknown macro {JsonText.repr(name)}");
      }

      JsonObject arguments = with_values(use.Where(entry => entry.Key is not ("op" or "macro")), value => value);
      List<string> wanted = SequenceValues.names(macro.get("params", new JsonArray()), where).Distinct()
                                          .Order(PythonText.order).ToList();
      List<string> given = arguments.Keys.Order(PythonText.order).ToList();

      if (!wanted.SequenceEqual(given))
      {
         throw new ManifestError($"{where}: macro {JsonText.repr(name)} takes {JsonText.repr(new JsonArray(wanted))}, " +
                                 $"got {JsonText.repr(new JsonArray(given))}");
      }

      string tag = $"#{++expansions}";
      JsonArray source = macro.array("body")!;
      List<string> own_labels = source.OfType<JsonObject>().Where(c => c.text("op") == "label")
                                      .Select(c => JsonText.repr(c.get("name"))).ToList();
      List<object?> body = source.Select(command => fill(command, arguments)).ToList();

      // A label is local to each use of the macro; jumps to the macro's own labels follow its new name.
      foreach (JsonObject command in body.OfType<JsonObject>())
      {
         switch (command.text("op"))
         {
            case "label":
               command["name"] = PythonValues.text_of(command.ContainsKey("name") ? command["name"]
                  : throw new ManifestError($"{where}: a label has no name")) + tag;
               break;

            case "jump" or "if" when own_labels.Contains(JsonText.repr(command.get("to"))):
               command["to"] = PythonValues.text_of(command.get("to")) + tag;
               break;
         }
      }

      return body;
   }

   /// <summary>A copy of a macro's value with its parameters filled in.</summary>
   private static object? fill(object? value, JsonObject arguments)
   {
      switch (value)
      {
         case string text when text.StartsWith('$') && text != ITEM:
            return arguments.ContainsKey(text[1..]) ? JsonValues.copy(arguments[text[1..]])
               : throw new ManifestError($"macro parameter {text} not supplied");

         case JsonObject source:
            return with_values(source, entry => fill(entry, arguments));

         case JsonArray source:
            return new JsonArray(source.Select(entry => fill(entry, arguments)));

         default:
            return value;
      }
   }

   private static JsonObject with_values(IEnumerable<KeyValuePair<string, object?>> source,
                                         Func<object?, object?> change)
   {
      JsonObject made = [];

      foreach ((string key, object? value) in source)
      {
         made[key] = change(value);
      }

      return made;
   }
}
