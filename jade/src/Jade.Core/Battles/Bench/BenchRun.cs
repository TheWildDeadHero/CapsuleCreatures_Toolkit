using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Bench;

/// <summary>Where in the battle's logic a step of the machine came from.</summary>
/// <param name="owner">The owner ("move:Name"), or empty.</param>
/// <param name="hook">The hook.</param>
/// <param name="step">The step's number in the program.</param>
/// <param name="file">The source file, or empty.</param>
/// <param name="line">The line.</param>
/// <param name="column">The column.</param>
/// <param name="template">The template it was made of, or empty.</param>
internal sealed record TracePosition(string owner, string hook, long step, string file, int line, int column,
                                     string template);

/// <summary>A shown record of a run.</summary>
/// <param name="index">Its number among the records.</param>
/// <param name="kind">What it records.</param>
/// <param name="turn">The turn.</param>
/// <param name="text">What it says.</param>
/// <param name="draws">For a line: how many random numbers were drawn since the line before.</param>
internal sealed record BenchEvent(int index, string kind, long turn, string text, int draws);

/// <summary>What the bench did with a scenario.</summary>
internal sealed class BenchRun
{
   public const string LINE = "line";
   public const string DRAW = "rng";
   public const string STEP = "vm";
   public const string EVENT = "event";
   public const string REQUEST = "request";
   public const string TRAPPED = "trapped";
   public const string NOTE = "note";
   public const string STOP = "stop";
   public const string ERROR = "error";
   private const string BENCH = "bench";
   private const string KIND = "t";

   private readonly string error_output;
   private readonly int status;

   /// <summary>Reads what the bench printed.</summary>
   /// <param name="status">What the program returned.</param>
   /// <param name="output">What it printed: a record per line.</param>
   /// <param name="error_output">What it printed as errors.</param>
   /// <param name="generator">The random generator it was built with.</param>
   /// <exception cref="DocumentError">A line is no record.</exception>
   public BenchRun(int status, string output, string error_output, string generator)
   {
      this.status = status;
      this.error_output = error_output.Trim();
      this.generator = generator;
      records = read(output);
   }

   /// <summary>The random generator it was built with.</summary>
   public string generator { get; }

   /// <summary>Everything the bench recorded.</summary>
   public IReadOnlyList<JsonObject> records { get; }

   /// <summary>Whether it ran without errors.</summary>
   public bool is_ok => status == 0 && !of(ERROR).Any();

   /// <summary>The battle's texts, a line each.</summary>
   public string transcript => string.Concat(of(LINE).Select(one => one.text("text") + "\n"));

   /// <summary>What went wrong.</summary>
   public List<string> errors
   {
      get
      {
         List<string> found = of(ERROR).Select(error_text).ToList();
         return status != 0 && found.Count == 0 && error_output.Length > 0 ? [error_output] : found;
      }
   }

   /// <summary>The records of a kind.</summary>
   public IEnumerable<JsonObject> of(string kind) => records.Where(one => one.text(KIND) == kind);

   /// <summary>The records of some kinds, as they are shown.</summary>
   public List<BenchEvent> events(IReadOnlyCollection<string> kinds)
   {
      List<BenchEvent> found = [];
      int draws = 0;
      long turn = 0;

      foreach ((int i, JsonObject record) in records.Index())
      {
         string kind = Checks.shown(record.get(KIND));
         turn = record.integer("turn", turn);
         draws += kind == DRAW ? 1 : 0;

         if (kinds.Contains(kind))
         {
            found.Add(new BenchEvent(i, kind, turn, text_of(record), kind == LINE ? draws : 0));
         }

         draws = kind == LINE ? 0 : draws;
      }

      return found;
   }

   /// <summary>Where a record came from, or null.</summary>
   public static TracePosition? position(JsonObject record)
   {
      if (!record.ContainsKey("owner") || !record.ContainsKey("pc"))
      {
         return null;
      }

      string owner = Checks.shown(record["owner"]);
      int space = owner.IndexOf(' ');
      return new TracePosition(space >= 0 && space < owner.Length - 1 ? $"{owner[..space]}:{owner[(space + 1)..]}" : "",
                               record.text("hook") ?? "", record.integer("pc", 0), record.text("file") ?? "",
                               (int)record.integer("line", 0), (int)record.integer("column", 0),
                               record.text("template") ?? "");
   }

   /// <summary>What a record says.</summary>
   public static string text_of(JsonObject record)
   {
      return record.text(KIND) switch
      {
         LINE => record.text("text") ?? "",
         DRAW => $"draw #{shown("n")}: {shown("value")} [{record.text("phase")}]" +
                 (position(record) is null ? "" : $" by {place(record)}"),
         STEP => (record.text("op") ?? "?") + (record.ContainsKey("value") ? $" = {shown("value")}" : "") +
                 (record.ContainsKey("sub") ? $" in {shown("sub")}" : "") + $": {place(record)}",
         EVENT => $"{shown("kind")} battler {shown("battler")} target {shown("target")} extra {shown("extra")} " +
                  $"a {shown("a")} b {shown("b")}",
         REQUEST => $"request {shown("kind")} of battler {shown("battler")}: answer {shown("answer")} " +
                    $"({(Checks.is_true(record.get("scripted")) ? "scripted" : "default")})",
         TRAPPED => $"trapped: battler {shown("battler")} on turn {shown("turn")} (try_switch hooks keep it from " +
                    "switching out or running)",
         NOTE => $"note: {shown("message")}",
         STOP => $"stop: {shown("reason")} after {shown("steps")} steps, turn {shown("turn")}, outcome " +
                 $"{shown("outcome")}, {shown("draws")} draws",
         ERROR => $"error: {error_text(record)}",
         BENCH => $"bench of {shown("manifest")}, generator {shown("rng")}: {shown("scenario")}",
         _ => JsonText.format_flat(record),
      };

      string shown(string key) => Checks.shown(record.get(key));
   }

   private static string place(JsonObject record)
   {
      if (position(record) is not TracePosition from)
      {
         return "";
      }

      string source = from.file.Length > 0 ? $" ({from.file}:{from.line}:{from.column})"
         : Checks.is_true(record.get("generated")) ? " (generated)" : "";
      return $"{Checks.shown(record["owner"])} {from.hook} pc {from.step}{source}";
   }

   private static string error_text(JsonObject record)
   {
      return (record.text("where") is { Length: > 0 } where ? where + ": " : "") + Checks.shown(record.get("message"));
   }

   private static List<JsonObject> read(string output)
   {
      List<JsonObject> found = [];

      foreach ((int i, string line) in output.ReplaceLineEndings("\n").Split('\n').Index())
      {
         if (!Given.is_filled(line))
         {
            continue;
         }

         try
         {
            found.Add(JsonText.parse(line) is JsonObject record && record.ContainsKey(KIND) ? record
                         : throw new DocumentError($"bench output line {i + 1}: not a record"));
         }
         catch (System.Text.Json.JsonException error)
         {
            throw new DocumentError($"bench output line {i + 1}: {error.Message}");
         }
      }

      return found;
   }
}
