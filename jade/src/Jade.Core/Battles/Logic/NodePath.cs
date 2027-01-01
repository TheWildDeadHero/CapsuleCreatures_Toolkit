using System.Globalization;
using Jade.Core.Json;

namespace Jade.Core.Battles.Logic;

/// <summary>The way to a node of a syntax tree: keys and places in lists, as in handlers/0/body/2.</summary>
/// <param name="text">The steps, with a stroke between them.</param>
internal sealed record NodePath(string text)
{
   private const char STROKE = '/';

   /// <summary>A path from its steps.</summary>
   public NodePath(params IEnumerable<object> steps)
      : this(string.Join(STROKE, steps.Select(step => Convert.ToString(step, CultureInfo.InvariantCulture))))
   {
   }

   /// <summary>The steps: keys as texts, places as numbers.</summary>
   public IReadOnlyList<object> steps { get; } = text.Length == 0 ? [] : text.Split(STROKE).Select(
      object (step) => int.TryParse(step, NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out int place)
         ? place : step).ToList();

   /// <summary>How many steps there are.</summary>
   public int count => steps.Count;

   /// <summary>The last step, or null.</summary>
   public object? last => count == 0 ? null : steps[^1];

   /// <summary>The path without its last step.</summary>
   public NodePath parent => first(count - 1);

   /// <summary>The first steps.</summary>
   public NodePath first(int number) => new(steps.Take(number));

   /// <summary>The path with more steps.</summary>
   public NodePath then(params IEnumerable<object> more) => new(steps.Concat(more));

   /// <summary>Whether it goes through another path.</summary>
   public bool is_in(NodePath other)
   {
      return other.count == 0 || text == other.text || text.StartsWith(other.text + STROKE, StringComparison.Ordinal);
   }

   /// <inheritdoc/>
   public override string ToString()
   {
      return $"[{string.Join(", ", steps.Select(step => step is string key ? JsonText.repr(key) : step.ToString()))}]";
   }
}
