using System.Text.RegularExpressions;

namespace Jade.Core.Games;

/// <summary>What the name of a new game becomes where only some characters may stand.</summary>
internal static partial class GameNames
{
   /// <summary>The game code of every new game, until its developer gives it one.</summary>
   public const string ROM_CODE = "CNEW";

   private const int ROM_TITLE_LENGTH = 12;
   private const int TITLE_CELLS = 28;

   /// <summary>The name of the build target and the save file: letters, digits and "_".</summary>
   public static string build(string name)
   {
      string kept = not_in_build().Replace(name, "_").Trim('_');
      return kept.Length == 0 ? "game" : char.IsAsciiDigit(kept[0]) ? $"game_{kept}" : kept;
   }

   /// <summary>The title in the header of a GBA ROM.</summary>
   public static string rom_title(string name)
   {
      return shortened(not_in_rom_title().Replace(name.ToUpperInvariant(), " "), ROM_TITLE_LENGTH, "NEW GAME");
   }

   /// <summary>The title the first scene shows.</summary>
   public static string shown_title(string name)
   {
      return shortened(not_in_title().Replace(name, " "), TITLE_CELLS, "New game");
   }

   private static string shortened(string text, int length, string missing)
   {
      string title = spaces().Replace(text, " ").Trim();
      title = title[..Math.Min(title.Length, length)].TrimEnd();
      return title.Length == 0 ? missing : title;
   }

   [GeneratedRegex("[^A-Za-z0-9_]+")]
   private static partial Regex not_in_build();

   [GeneratedRegex("[^A-Z0-9 ]")]
   private static partial Regex not_in_rom_title();

   [GeneratedRegex("""[^\x20-\x7e]|["\\@]""")]
   private static partial Regex not_in_title();

   [GeneratedRegex(@"\s+")]
   private static partial Regex spaces();
}
