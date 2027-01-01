using System.Runtime.CompilerServices;
using Jade.Core.Compilers.Effects;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Logic;

/// <summary>Where the block of an owner stands in its source.</summary>
internal sealed record OwnerSpan(string kind, string name, int start, int end, int line);

/// <summary>A message about effect logic.</summary>
internal sealed record LogicProblem(string file, int line, int column, bool is_error, string message)
{
   /// <summary>The message with its place.</summary>
   public override string ToString()
   {
      string where = file.Length > 0 ? file : "logic";
      return $"{(line > 0 ? $"{where}:{line}:{column}" : where)}: {(is_error ? "error" : "warning")}: {message}";
   }
}

/// <summary>A parsed effect source. What the cache holds is shared: copy it before changing it.</summary>
internal sealed record LogicSource(string file, Document document, string text, JsonObject tree,
                                   Dictionary<object, (int line, int column)> positions,
                                   IReadOnlyList<(JsonObject node, OwnerSpan span)> owners)
{
   private const string OWNERS = "owners";

   private static readonly ConditionalWeakTable<Document, Parsed> parsed = [];

   /// <summary>Parses a source; the result is kept until the source changes.</summary>
   /// <exception cref="DocumentError">It has a mistake.</exception>
   public static LogicSource of(string file, Document document)
   {
      string text = document.data.text("text") ?? "";

      if (!parsed.TryGetValue(document, out Parsed? kept) || kept.file != file || kept.text != text)
      {
         kept = parse(file, document, text);
         parsed.AddOrUpdate(document, kept);
      }

      return kept.source ?? throw new DocumentError(kept.error!.Message);
   }

   /// <summary>What keeps a source from being read, or null.</summary>
   public static LogicProblem? problem_of(string file, Document document)
   {
      try
      {
         of(file, document);
         return null;
      }
      catch (DocumentError)
      {
         EffectError error = parsed.TryGetValue(document, out Parsed? kept) ? kept.error! : new EffectError("");
         return new LogicProblem(file, error.line, error.column, true, error.text);
      }
   }

   /// <summary>The sources of a battle.</summary>
   public static List<LogicSource> all(BattleProject project)
   {
      return project.effects.Select(one => of(one.Key, one.Value)).ToList();
   }

   /// <summary>A copy to change.</summary>
   public LogicSource copy()
   {
      Dictionary<object, (int line, int column)> places = new(ReferenceEqualityComparer.Instance);
      JsonObject copied = (JsonObject)copy(tree, places)!;
      return this with { tree = copied, positions = places,
                         owners = nodes_of(copied).Zip(owners, (node, old) => (node, old.span)).ToList() };
   }

   /// <summary>The text with the blocks of some owners replaced; null takes one out.</summary>
   public string splice(IReadOnlyDictionary<int, string?> changes)
   {
      string result = text;

      foreach ((int i, string? block) in changes.OrderByDescending(one => one.Key))
      {
         OwnerSpan span = owners[i].span;
         result = block is null ? without(result, span) : result[..span.start] + block + result[span.end..];
      }

      return result;
   }

   /// <summary>An owner's block in its canonical form.</summary>
   public static string format(JsonObject owner)
   {
      return EffectFormatter.format(new JsonObject(owner.Where(one => one.Key != "schema"))).TrimEnd('\n');
   }

   private static string without(string text, OwnerSpan span)
   {
      int line = span.start == 0 ? 0 : text.LastIndexOf('\n', span.start - 1) + 1;
      string head = text[..(string.IsNullOrWhiteSpace(text[line..span.start]) ? line : span.start)];
      string tail = text[span.end..].TrimStart(' ', '\t').TrimStart('\n');
      bool is_first = string.IsNullOrWhiteSpace(head);
      return tail.Length > 0 ? (is_first ? head : head.TrimEnd('\n') + "\n\n") + tail
         : is_first ? "" : head.TrimEnd('\n') + "\n";
   }

   private object? copy(object? value, Dictionary<object, (int line, int column)> places)
   {
      object? made = value switch
      {
         JsonObject node => new JsonObject(node.Select(one => KeyValuePair.Create(one.Key, copy(one.Value, places)))),
         JsonArray list => new JsonArray(list.Select(one => copy(one, places))),
         _ => value,
      };

      if (value is JsonObject && positions.TryGetValue(value, out (int line, int column) place))
      {
         places[made!] = place;
      }

      return made;
   }

   private static IEnumerable<JsonObject> nodes_of(JsonObject tree)
   {
      return tree.array(OWNERS)!.objects().Where(node => node.ContainsKey("owner"));
   }

   private static Parsed parse(string file, Document document, string text)
   {
      try
      {
         (JsonObject tree, Dictionary<object, (int line, int column)> places) =
            EffectParser.parse_with_positions(text, file);
         LogicSource source = new(file, document, text, tree, places, nodes_of(tree).Zip(spans(text, file)).ToList());
         return new Parsed(file, text, source, null);
      }
      catch (EffectError error)
      {
         return new Parsed(file, text, null, error);
      }
   }

   private static IEnumerable<OwnerSpan> spans(string text, string file)
   {
      const int NAME = 1;
      const int BRACE = 2;
      List<EffectToken> tokens = EffectLexer.tokens_of(text, file);
      List<int> lines = [0, .. text.Index().Where(one => one.Item == '\n').Select(one => one.Index + 1)];
      int depth = 0;

      for (int i = 0; i + BRACE < tokens.Count; i++)
      {
         EffectToken token = tokens[i];

         if (depth == 0 && token.kind == EffectTokenKind.Name && EffectHooks.OWNER_KINDS.ContainsKey(token.text) &&
             tokens[i + NAME].kind == EffectTokenKind.Text && change_of(tokens[i + BRACE]) > 0)
         {
            int start = i;
            i += BRACE;

            for (depth = 1; depth > 0 && i + 1 < tokens.Count;)
            {
               depth += change_of(tokens[++i]);
            }

            yield return new OwnerSpan(token.text, tokens[start + NAME].text, offset(token), offset(tokens[i]) + 1,
                                       token.line);
         }
         else
         {
            depth += change_of(token);
         }
      }

      int offset(EffectToken token)
      {
         int at = lines[token.line - 1];

         for (int column = 1; column < token.column; column++)
         {
            at += char.IsHighSurrogate(text[at]) ? 2 : 1;
         }

         return at;
      }

      static int change_of(EffectToken token)
      {
         return token.kind != EffectTokenKind.Symbol ? 0 : token.text switch { "{" => 1, "}" => -1, _ => 0 };
      }
   }

   private sealed record Parsed(string file, string text, LogicSource? source, EffectError? error);
}
