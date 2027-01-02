using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;

namespace Jade.App.Controls;

/// <summary>Controls beside each other that go on in the next line where they don't fit.</summary>
internal sealed partial class WrapRow : Panel
{
   /// <summary>Least width of a control that shares the free space.</summary>
   private const double LEAST_SHARE = 160;

   private IReadOnlyList<double> weights = [];

   /// <summary>Where the last measuring put each control, and the width it was for.</summary>
   private List<(UIElement child, Rect place)> places = [];
   private double measured_width = double.NaN;

   /// <summary>Shows controls.</summary>
   /// <param name="children">The controls.</param>
   /// <param name="shares">The share of a line's free space each gets; 0: only what it needs.</param>
   public void fill(IEnumerable<UIElement> children, IReadOnlyList<double> shares)
   {
      Children.Clear();

      foreach (UIElement child in children)
      {
         Children.Add(child);
      }

      weights = shares;
      InvalidateMeasure();
   }

   /// <inheritdoc/>
   protected override Size MeasureOverride(Size available)
   {
      return lay_out(available.Width);
   }

   /// <inheritdoc/>
   protected override Size ArrangeOverride(Size final)
   {
      if (final.Width != measured_width)
      {
         lay_out(final.Width);
      }

      foreach ((UIElement child, Rect place) in places)
      {
         child.Arrange(place);
      }

      return final;
   }

   private Size lay_out(double width)
   {
      places = [];
      measured_width = width;
      List<int> line = [];
      double used = 0;
      double widest = 0;
      double y = 0;

      for (int i = 0; i < Children.Count; i++)
      {
         Children[i].Measure(new Size(width, double.PositiveInfinity));
         double wanted = width_of(i);

         if (Children[i].Visibility == Visibility.Collapsed)
         {
            continue;
         }

         if (line.Count > 0 && used + Build.SPACING + wanted > width)
         {
            widest = Math.Max(widest, used);
            y += place(line, width - used, y) + Build.SPACING;
            line.Clear();
            used = 0;
         }

         used += wanted + (line.Count > 0 ? Build.SPACING : 0);
         line.Add(i);
      }

      widest = Math.Max(widest, used);
      y += place(line, width - used, y);
      return new Size(Math.Min(widest, width), y);
   }

   private double width_of(int index)
   {
      double wanted = Children[index].DesiredSize.Width;
      return weights[index] > 0 ? Math.Max(wanted, LEAST_SHARE) : wanted;
   }

   /// <summary>Places a line, whose controls stand on its lower edge: a field is higher than a button by its label.
   /// </summary>
   /// <returns>The line's height.</returns>
   private double place(List<int> line, double free, double y)
   {
      double total = line.Sum(i => weights[i]);
      double unit = total > 0 && double.IsFinite(free) ? Math.Max(free, 0) / total : 0;
      List<double> widths = line.Select(i => width_of(i) + weights[i] * unit).ToList();

      for (int i = 0; i < line.Count; i++)
      {
         if (weights[line[i]] > 0)
         {
            Children[line[i]].Measure(new Size(widths[i], double.PositiveInfinity));
         }
      }

      double height = line.Count == 0 ? 0 : line.Max(i => Children[i].DesiredSize.Height);
      double x = 0;

      for (int i = 0; i < line.Count; i++)
      {
         UIElement child = Children[line[i]];
         double own = weights[line[i]] > 0 ? height : child.DesiredSize.Height;
         places.Add((child, new Rect(x, y + height - own, widths[i], own)));
         x += widths[i] + Build.SPACING;
      }

      return height;
   }
}
