namespace Jade.App;

/// <summary>Notes for the trial runs.</summary>
internal static class Trial
{
   private static readonly string path = Path.Combine(
      Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "CapsuleCreatures", "trial.log");

   /// <summary>Writes a line.</summary>
   public static void log(string text) => File.AppendAllText(path, $"{DateTime.Now:HH:mm:ss.fff} {text}\n");
}
