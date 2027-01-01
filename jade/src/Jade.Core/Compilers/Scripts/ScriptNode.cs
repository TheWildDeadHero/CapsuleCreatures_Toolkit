using System.Numerics;

namespace Jade.Core.Compilers.Scripts;

/// <summary>
/// A declaration, statement or value of a source. Its parts are texts, numbers, yes/no values, nodes and lists of
/// nodes, by the name the parser gives them; a part that is left out is null.
/// </summary>
internal sealed class ScriptNode(string kind, int line, int column)
{
   private readonly OrderedDictionary<string, object?> parts = [];

   public ScriptNode(string kind, ScriptToken token) : this(kind, token.line, token.column)
   {
   }

   /// <summary>What it is ("msg", "flag").</summary>
   public string kind { get; } = kind;

   /// <summary>Its line, from 1.</summary>
   public int line { get; } = line;

   /// <summary>Its column, from 1.</summary>
   public int column { get; } = column;

   /// <summary>The source it is in.</summary>
   public string file { get; private set; } = "";

   /// <summary>A part.</summary>
   public object? this[string name]
   {
      get => parts.GetValueOrDefault(name);
      set => parts[name] = value;
   }

   /// <summary>The nodes inside it.</summary>
   public IEnumerable<ScriptNode> children => parts.Values.SelectMany(nodes_of);

   /// <summary>A node at the place of another one.</summary>
   public static ScriptNode at(ScriptNode place, string kind)
   {
      return new ScriptNode(kind, place.line, place.column) { file = place.file };
   }

   /// <summary>A number at the place of another node.</summary>
   public static ScriptNode number_at(ScriptNode place, BigInteger value)
   {
      ScriptNode found = at(place, "num");
      found["value"] = value;
      return found;
   }

   /// <summary>Whether a part is there.</summary>
   public bool has(string name) => this[name] is not null;

   /// <summary>A text part, or null.</summary>
   public string? text(string name) => this[name] as string;

   /// <summary>The name of what the node declares or uses.</summary>
   public string name => text("name")!;

   /// <summary>Whether a yes/no part is yes.</summary>
   public bool on(string name) => this[name] is true;

   /// <summary>A number part.</summary>
   public BigInteger number(string name)
   {
      return this[name] switch { BigInteger big => big, int small => small, _ => throw new InvalidCastException(name) };
   }

   /// <summary>A number part the parser keeps small.</summary>
   public int integer(string name) => (int)number(name);

   /// <summary>A node part, or null.</summary>
   public ScriptNode? node(string name) => this[name] as ScriptNode;

   /// <summary>A list part; empty when it is left out.</summary>
   public IReadOnlyList<ScriptNode> nodes(string name) => this[name] as IReadOnlyList<ScriptNode> ?? [];

   /// <summary>Notes the source, in the nodes inside too.</summary>
   public void stamp(string source)
   {
      file = source;

      foreach (ScriptNode child in children)
      {
         child.stamp(source);
      }
   }

   /// <summary>Whether the node or one inside it is of a kind.</summary>
   public bool holds(string wanted) => kind == wanted || children.Any(child => child.holds(wanted));

   private static IEnumerable<ScriptNode> nodes_of(object? part)
   {
      return part switch
      {
         ScriptNode node => [node],
         IEnumerable<ScriptNode> nodes => nodes,
         IReadOnlyDictionary<string, ScriptNode> named => named.Values,
         _ => [],
      };
   }
}
