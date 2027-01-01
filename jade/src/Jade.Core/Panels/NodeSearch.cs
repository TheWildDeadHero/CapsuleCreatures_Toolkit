using System.Text;

namespace Jade.Core.Panels;

/// <summary>Finds controls in a panel's view, so tests and scripts can use a panel as a user does.</summary>
public static class NodeSearch
{
   /// <summary>Every node of a tree, the root included, in reading order.</summary>
   public static IEnumerable<Node> all(this Node root)
   {
      yield return root;

      foreach (Node node in root.children.SelectMany(all))
      {
         yield return node;
      }
   }

   /// <summary>The first control of a type with a label (or, for a list, table or picture, a key).</summary>
   /// <exception cref="KeyNotFoundException">There is none.</exception>
   public static T find<T>(this Node root, string name) where T : Node
   {
      return root.all().OfType<T>().FirstOrDefault(node => node.key == name || label_of(node) == name) ??
             throw new KeyNotFoundException($"no {typeof(T).Name} {name} in:\n{describe(root)}");
   }

   /// <summary>Whether a control of a type with a label or key is shown.</summary>
   public static bool shows<T>(this Node root, string name) where T : Node
   {
      return root.all().OfType<T>().Any(node => node.key == name || label_of(node) == name);
   }

   /// <summary>Clicks a button.</summary>
   /// <exception cref="InvalidOperationException">It is disabled.</exception>
   public static void press(this Node root, string label)
   {
      Button button = root.find<Button>(label);

      if (!button.enabled)
      {
         throw new InvalidOperationException($"{label} is disabled");
      }

      button.click();
   }

   /// <summary>A view as text, one control per line.</summary>
   public static string describe(this Node root)
   {
      StringBuilder text = new();
      describe(root, text, 0);
      return text.ToString();
   }

   /// <summary>The text that names a control, or null.</summary>
   public static string? label_of(Node node)
   {
      return node switch
      {
         Label label => label.text,
         Button button => button.label,
         Toggle toggle => toggle.label,
         MenuButton menu => menu.label,
         TextField field => field.label,
         NumberField field => field.label,
         Choice choice => choice.label,
         Check check => check.label,
         Slider slider => slider.label,
         ColorField field => field.label,
         Group group => group.title,
         _ => null,
      };
   }

   private static void describe(Node node, StringBuilder text, int level)
   {
      const int INDENT = 2;
      string value = node switch
      {
         TextField field => $" = {field.value}",
         NumberField field => $" = {field.value}",
         Choice choice => $" = {(choice.selected >= 0 ? choice.options[choice.selected] : "")}",
         Check check => $" = {check.value}",
         EntryList list => $" {list.entries.Count} entries, picked {list.selected}",
         Table table => $" {table.columns.Count}x{table.rows.Count}",
         Tabs tabs => $" {tabs.selected}",
         _ => "",
      };
      string name = node.key ?? label_of(node) ?? "";
      text.Append(' ', level * INDENT).Append(node.GetType().Name).Append(' ').Append(name).Append(value).Append('\n');

      foreach (Node child in node.children)
      {
         describe(child, text, level + 1);
      }
   }
}
