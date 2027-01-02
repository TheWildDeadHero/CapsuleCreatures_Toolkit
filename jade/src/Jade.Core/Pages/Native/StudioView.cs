namespace Jade.Core.Pages.Native;

/// <summary>How the window is laid out and worked with.</summary>
public enum StudioView
{
   /// <summary>As the system's other applications.</summary>
   Native,

   /// <summary>As the Python editor.</summary>
   Python,
}

/// <summary>Remembers the view the user chose.</summary>
public static class StudioViews
{
   private const string NATIVE = "native";
   private const string PYTHON = "python";

   /// <summary>The view chosen in an application, or null before the first choice: then the application asks.</summary>
   /// <param name="settings">What is remembered for the user.</param>
   /// <param name="application">The application. Each remembers its own choice, because its native view is another
   /// one.</param>
   public static StudioView? chosen(UserSettings settings, string application)
   {
      return settings.get(key_of(application)) switch
      {
         NATIVE => StudioView.Native,
         PYTHON => StudioView.Python,
         _ => null,
      };
   }

   /// <summary>Remembers the choice.</summary>
   public static void choose(UserSettings settings, string application, StudioView view)
   {
      settings.set(key_of(application), view == StudioView.Native ? NATIVE : PYTHON);
   }

   private static string key_of(string application) => $"{application}/view";
}
