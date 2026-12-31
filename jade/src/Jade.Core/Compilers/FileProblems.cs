namespace Jade.Core.Compilers;

/// <summary>Why a file could not be read, in the words of the engine's tools where there are some.</summary>
public static class FileProblems
{
   /// <summary>The reason alone, for a message that names the file itself.</summary>
   public static string brief(Exception problem)
   {
      return problem switch
      {
         FileNotFoundException or DirectoryNotFoundException => "No such file or directory",
         UnauthorizedAccessException => "Permission denied",
         _ => problem.Message,
      };
   }

   /// <summary>The reason with the file's path.</summary>
   public static string reason(Exception problem, string path)
   {
      return problem switch
      {
         FileNotFoundException or DirectoryNotFoundException =>
            $"[Errno 2] No such file or directory: {Json.JsonText.repr(path)}",
         UnauthorizedAccessException when Directory.Exists(path) =>
            $"[Errno 21] Is a directory: {Json.JsonText.repr(path)}",
         UnauthorizedAccessException => $"[Errno 13] Permission denied: {Json.JsonText.repr(path)}",
         _ => problem.Message,
      };
   }
}
