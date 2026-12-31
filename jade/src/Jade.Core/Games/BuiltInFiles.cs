using System.Reflection;
using System.Text;

namespace Jade.Core.Games;

/// <summary>The files a new game starts with that are part of this program (the folder Games/Templates).</summary>
internal static class BuiltInFiles
{
   private const string PREFIX = "templates/";

   private static readonly Assembly assembly = typeof(BuiltInFiles).Assembly;

   /// <summary>Whether there is a file.</summary>
   public static bool exists(string name) => assembly.GetManifestResourceInfo(PREFIX + name) is not null;

   /// <summary>A file's content.</summary>
   public static byte[] read(string name)
   {
      using Stream stream = assembly.GetManifestResourceStream(PREFIX + name) ??
                            throw new FileNotFoundException($"the program has no file {name}");
      byte[] data = new byte[stream.Length];
      stream.ReadExactly(data);
      return data;
   }

   /// <summary>A file's text.</summary>
   public static string text(string name) => Encoding.UTF8.GetString(read(name));
}
