using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.XamlTypeInfo;

namespace Jade.App;

/// <summary>
/// The application. Its windows are built in code, like the Python editor's, so the WinUI controls' own types are
/// looked up here instead of in a generated table.
/// </summary>
internal sealed partial class JadeApp : Application, IXamlMetadataProvider
{
   private readonly XamlControlsXamlMetaDataProvider types = new();
   private readonly string? file;
   private MainWindow? window;

   /// <summary>Creates the application.</summary>
   /// <param name="file">A game or world to open at once, or null.</param>
   public JadeApp(string? file)
   {
      this.file = file;
      UnhandledException += (_, e) => log(e.Exception);
   }

   /// <summary>Where the reason of a crash is written.</summary>
   private static string log_path => Path.Combine(
      Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "CapsuleCreatures", "jade-errors.log");

   /// <inheritdoc/>
   public IXamlType GetXamlType(Type type) => types.GetXamlType(type);

   /// <inheritdoc/>
   public IXamlType GetXamlType(string fullName) => types.GetXamlType(fullName);

   /// <inheritdoc/>
   public XmlnsDefinition[] GetXmlnsDefinitions() => types.GetXmlnsDefinitions();

   /// <inheritdoc/>
   protected override void OnLaunched(LaunchActivatedEventArgs arguments)
   {
      // The controls' Windows 11 styles.
      Resources.MergedDictionaries.Add(new XamlControlsResources());
      window = new MainWindow();
      window.Activate();
      TrialLog.watch(window);

      if (file is not null)
      {
         window.open(file);
      }
   }

   private static void log(Exception problem)
   {
      Directory.CreateDirectory(Path.GetDirectoryName(log_path)!);
      File.AppendAllText(log_path, $"{DateTime.Now:s} {problem}{Environment.NewLine}");
   }
}
