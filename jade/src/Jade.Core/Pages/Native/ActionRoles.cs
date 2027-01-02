using Jade.Core.Panels;

namespace Jade.Core.Pages.Native;

/// <summary>Tells from a button's text what it is for, so an application can show the system's icon and keys.</summary>
public static class ActionRoles
{
   private const string MORE = "...";

   /// <summary>Whole texts.</summary>
   private static readonly Dictionary<string, ActionRole> texts = new()
   {
      ["New"] = ActionRole.Add, ["Add"] = ActionRole.Add, ["+"] = ActionRole.Add,
      ["Copy"] = ActionRole.Duplicate, ["Duplicate"] = ActionRole.Duplicate,
      ["Rename"] = ActionRole.Rename,
      ["Delete"] = ActionRole.Remove, ["Remove"] = ActionRole.Remove, ["-"] = ActionRole.Remove,
      ["Up"] = ActionRole.Up, ["Down"] = ActionRole.Down,
      ["Clear"] = ActionRole.Clear, ["Clear value"] = ActionRole.Clear,
      ["Choose"] = ActionRole.Browse, ["Browse"] = ActionRole.Browse, [MORE] = ActionRole.Browse,
      ["Play"] = ActionRole.Play, ["Stop"] = ActionRole.Stop,
      ["|<"] = ActionRole.First, ["<"] = ActionRole.Previous, [">"] = ActionRole.Next,
   };

   /// <summary>First words of texts that name what is added or taken away.</summary>
   private static readonly (string verb, ActionRole role)[] verbs =
   [
      ("Add ", ActionRole.Add), ("New ", ActionRole.Add),
      ("Remove ", ActionRole.Remove), ("Delete ", ActionRole.Remove),
   ];

   /// <summary>What a button is for.</summary>
   /// <param name="label">Its text. "..." at the end only tells that a question follows, unless it is all there is.
   /// </param>
   public static ActionRole of(string label)
   {
      string plain = label.EndsWith(MORE, StringComparison.Ordinal) && label != MORE ? label[..^MORE.Length] : label;
      return texts.GetValueOrDefault(plain);
   }

   /// <summary>What a button below a list does to the list; its text may also name what it adds or takes away.
   /// </summary>
   internal static ActionRole of_list(string label)
   {
      return of(label) switch
      {
         ActionRole.None => verbs.FirstOrDefault(v => label.StartsWith(v.verb, StringComparison.Ordinal)).role,
         ActionRole role when changes_entries(role) => role,
         _ => ActionRole.None,
      };
   }

   private static bool changes_entries(ActionRole role)
   {
      return role is ActionRole.Add or ActionRole.Duplicate or ActionRole.Rename or ActionRole.Remove or
                     ActionRole.Up or ActionRole.Down;
   }
}
