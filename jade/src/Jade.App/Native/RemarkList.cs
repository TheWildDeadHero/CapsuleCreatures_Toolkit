using Jade.App.Controls;
using Jade.App.Panels;
using Jade.Core.Panels;
using Microsoft.UI.Xaml.Controls;

namespace Jade.App.Native;

/// <summary>What a page tells below it: problems in the system's bars, the rest as texts.</summary>
internal sealed partial class RemarkList : UserControl
{
   private const double TALLEST = 160;

   private readonly StackPanel lines = Build.column();
   private readonly ShownChildren inside = new();
   private string? built_for;

   /// <summary>Creates it.</summary>
   public RemarkList()
   {
      Content = new ScrollViewer { Content = lines, MaxHeight = TALLEST };
   }

   /// <summary>Shows remarks.</summary>
   public void show(IReadOnlyList<Node> remarks)
   {
      List<Node> told = remarks.Where(remark => remark is not Label { text.Length: 0 }).ToList();
      IReadOnlyList<Shown> texts = inside.update(told.Where(remark => !is_problem(remark))).controls;
      string wanted = string.Join('\n', told.Select(remark => is_problem(remark) ? $"!{((Label)remark).text}"
                                                       : $"{remark.GetType().Name}{remark.key}"));

      if (wanted == built_for)
      {
         return;
      }

      built_for = wanted;
      lines.Children.Clear();
      int text = 0;

      foreach (Node remark in told)
      {
         lines.Children.Add(is_problem(remark) ? bar((Label)remark) : texts[text++].element);
      }
   }

   private static bool is_problem(Node remark) => remark is Label { style: TextStyle.Error or TextStyle.Warning };

   private static InfoBar bar(Label label)
   {
      return new InfoBar
      {
         IsOpen = true, IsClosable = false, Message = label.text,
         Severity = label.style == TextStyle.Error ? InfoBarSeverity.Error : InfoBarSeverity.Warning,
      };
   }
}
