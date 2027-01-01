namespace Jade.Core.Compilers.Effects;

/// <summary>A mistake in effect source, with its place.</summary>
/// <param name="text">What is wrong.</param>
/// <param name="file">The source file, or "".</param>
/// <param name="line">The line, counted from 1; 0 when unknown.</param>
/// <param name="column">The column, counted from 1.</param>
internal sealed class EffectError(string text, string file = "", int line = 0, int column = 0) :
   ManifestError(placed(text, file, line, column))
{
   /// <summary>What is wrong, without the place.</summary>
   public string text { get; } = text;

   /// <summary>The source file.</summary>
   public string file { get; } = file;

   /// <summary>The line.</summary>
   public int line { get; } = line;

   /// <summary>The column.</summary>
   public int column { get; } = column;

   private static string placed(string text, string file, int line, int column)
   {
      string place = file.Length > 0 ? file : "manifest";
      return line != 0 ? $"{place}:{line}:{column}: {text}" : $"{place}: {text}";
   }
}

/// <summary>An error or a warning about effect logic.</summary>
/// <param name="code">Its kind.</param>
/// <param name="severity">"error" or "warning".</param>
/// <param name="message">What is wrong.</param>
/// <param name="file">The source file.</param>
/// <param name="line">The line; 0 when unknown.</param>
/// <param name="column">The column.</param>
internal sealed record EffectDiagnostic(string code, string severity, string message, string file, int line, int column)
{
   /// <summary>The severity of a mistake.</summary>
   public const string ERROR = "error";

   /// <summary>The severity of a hint.</summary>
   public const string WARNING = "warning";

   /// <summary>Whether it is a mistake.</summary>
   public bool is_error => severity == ERROR;

   /// <summary>The place, the severity and the message.</summary>
   public override string ToString()
   {
      string place = file.Length > 0 ? file : "manifest";
      return $"{place}{(line != 0 ? $":{line}:{column}" : "")}: {severity}: {message}";
   }
}
