using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Fields;

/// <summary>What a line of the frame is.</summary>
public enum FrameLineKind
{
   /// <summary>A stage of the runner.</summary>
   Stage,

   /// <summary>A call of a function of the game's.</summary>
   Hook,

   /// <summary>A run of a part.</summary>
   Part,

   /// <summary>The frame ends.</summary>
   End,

   /// <summary>A choice between branches.</summary>
   Choice,

   /// <summary>A branch with a condition.</summary>
   Branch,

   /// <summary>The branch without one.</summary>
   Otherwise,
}

/// <summary>A line of the frame: an item or a branch.</summary>
/// <param name="path">Its place: an item's index, then a branch's, then an item's, ...</param>
/// <param name="kind">What it is.</param>
/// <param name="text">What it says.</param>
public sealed record FrameLine(IReadOnlyList<int> path, FrameLineKind kind, string text)
{
   /// <summary>How deep it stands.</summary>
   public int depth => path.Count - 1;
}

/// <summary>
/// The stages of a field profile's frame, or of one of its parts: a tree of items and of choices with branches of
/// items. A path of even length leads to a branch.
/// </summary>
public static class FieldFrame
{
   private const string FRAME_KEY = "frame";
   private const string PARTS_KEY = "parts";

   /// <summary>The lines, a branch before what is in it.</summary>
   /// <param name="profile">The profile.</param>
   /// <param name="part">A part, or null for the frame.</param>
   public static List<FrameLine> lines(JsonObject profile, string? part = null)
   {
      List<FrameLine> found = [];
      add_lines(part is null ? profile.array(FRAME_KEY) : profile.child(PARTS_KEY)?.array(part), [], found);
      return found;
   }

   private static void add_lines(JsonArray? items, int[] above, List<FrameLine> found)
   {
      for (int i = 0; i < (items?.Count ?? 0); i++)
      {
         int[] path = [.. above, i];
         (FrameLineKind kind, string text) = describe(items![i]);
         found.Add(new FrameLine(path, kind, text));
         List<JsonObject> branches = (items[i] as JsonObject)?.array(FieldProfile.FIRST)?.objects().ToList() ?? [];

         for (int b = 0; b < branches.Count; b++)
         {
            int[] inside = [.. path, b];
            found.Add(branches[b].ContainsKey(FieldProfile.ELSE)
                         ? new FrameLine(inside, FrameLineKind.Otherwise, "else")
                         : new FrameLine(inside, FrameLineKind.Branch,
                                         $"when {Rules.text_of(branches[b].get(FieldProfile.WHEN, "?"))}"));
            add_lines(items_of(branches[b]), inside, found);
         }
      }
   }

   private static (FrameLineKind kind, string text) describe(object? item)
   {
      return item switch
      {
         JsonObject => (FrameLineKind.Choice, "first of"),
         FieldProfile.END => (FrameLineKind.End, "end the frame"),
         string text when text.StartsWith(FieldProfile.HOOK, StringComparison.Ordinal) =>
            (FrameLineKind.Hook, $"hook {text[FieldProfile.HOOK.Length..]}"),
         string text when text.StartsWith(FieldProfile.PART, StringComparison.Ordinal) =>
            (FrameLineKind.Part, $"part {text[FieldProfile.PART.Length..]}"),
         _ => (FrameLineKind.Stage, Rules.text_of(item)),
      };
   }

   // -- edits -----------------------------------------------------------------------------------------------------

   /// <summary>Whether a path leads to a branch.</summary>
   public static bool is_branch(IReadOnlyList<int> path) => path.Count % 2 == 0;

   /// <summary>A choice with one branch.</summary>
   public static JsonObject new_choice(string condition) => new()
   {
      [FieldProfile.FIRST] = new JsonArray([new_branch(condition)]),
   };

   /// <summary>Adds an item after another, or at the end of a branch.</summary>
   /// <param name="profile">The profile.</param>
   /// <param name="at">The item or branch; empty: the end of the frame.</param>
   /// <param name="item">The item.</param>
   /// <param name="part">A part, or null for the frame.</param>
   /// <returns>Its path.</returns>
   public static IReadOnlyList<int> insert(JsonObject profile, IReadOnlyList<int> at, object item, string? part = null)
   {
      JsonArray root = root_of(profile, part);

      if (is_branch(at))
      {
         JsonArray items = at.Count > 0 ? items_at(root, at) : root;
         items.Add(JsonValues.copy(item));
         return [.. at, items.Count - 1];
      }

      int next = at[^1] + 1;
      JsonArray siblings = items_at(root, [.. at.SkipLast(1)]);
      siblings.Insert(Math.Min(next, siblings.Count), JsonValues.copy(item));
      return [.. at.SkipLast(1), next];
   }

   /// <summary>Adds a branch to a choice, before its "else".</summary>
   /// <param name="profile">The profile.</param>
   /// <param name="at">The choice, or one of its branches.</param>
   /// <param name="condition">Its condition; null: the "else".</param>
   /// <param name="part">A part, or null for the frame.</param>
   /// <returns>Its path.</returns>
   public static IReadOnlyList<int> add_branch(JsonObject profile, IReadOnlyList<int> at, string? condition,
                                               string? part = null)
   {
      IReadOnlyList<int> choice = at.Count > 0 && is_branch(at) ? [.. at.SkipLast(1)] : at;
      JsonArray branches = (choice.Count > 0 ? node(root_of(profile, part), choice) as JsonObject : null)
                           ?.array(FieldProfile.FIRST) ??
                           throw new DocumentError("select a choice or one of its branches");
      bool has_else = is_else(branches.LastOrDefault());

      if (condition is null)
      {
         if (has_else)
         {
            throw new DocumentError("the choice has an else branch already");
         }

         branches.Add(new JsonObject { [FieldProfile.ELSE] = new JsonArray() });
         return [.. choice, branches.Count - 1];
      }

      int index = branches.Count - (has_else ? 1 : 0);
      branches.Insert(index, new_branch(condition));
      return [.. choice, index];
   }

   /// <summary>Changes a branch's condition.</summary>
   public static void set_condition(JsonObject profile, IReadOnlyList<int> at, string condition, string? part = null)
   {
      if (at.Count == 0 || !is_branch(at) || node(root_of(profile, part), at) is not JsonObject branch ||
          !branch.ContainsKey(FieldProfile.WHEN))
      {
         throw new DocumentError("select a when branch");
      }

      branch[FieldProfile.WHEN] = condition;
   }

   /// <summary>Removes an item or a branch.</summary>
   public static void remove(JsonObject profile, IReadOnlyList<int> at, string? part = null)
   {
      if (at.Count == 0)
      {
         throw new DocumentError("select an item or a branch");
      }

      JsonArray root = root_of(profile, part);
      node(root, at);
      siblings_of(root, at).RemoveAt(at[^1]);
   }

   /// <summary>Moves an item or a branch among its siblings; an "else" stays last.</summary>
   /// <returns>Its new path.</returns>
   public static IReadOnlyList<int> move(JsonObject profile, IReadOnlyList<int> at, int by, string? part = null)
   {
      if (at.Count == 0)
      {
         return at;
      }

      JsonArray root = root_of(profile, part);
      node(root, at);
      JsonArray siblings = siblings_of(root, at);
      int from = at[^1];
      int to = from + by;

      if (to < 0 || to >= siblings.Count || (is_branch(at) && (is_else(siblings[from]) || is_else(siblings[to]))))
      {
         return at;
      }

      (siblings[from], siblings[to]) = (siblings[to], siblings[from]);
      return [.. at.SkipLast(1), to];
   }

   // -- parts -----------------------------------------------------------------------------------------------------

   /// <summary>The names of the profile's parts.</summary>
   public static List<string> parts(JsonObject profile)
   {
      return profile.child(PARTS_KEY)?.Where(p => p.Value is JsonArray).Select(p => p.Key).ToList() ?? [];
   }

   /// <summary>Adds an empty part.</summary>
   public static void add_part(JsonObject profile, string name)
   {
      string bare = name.Trim();

      if (!FieldProfile.is_name(bare))
      {
         throw new DocumentError($"{JsonText.repr(name)}: a part is named by a lower-case identifier");
      }

      JsonObject parts = profile.child_or_new(PARTS_KEY);

      if (!parts.TryAdd(bare, new JsonArray()))
      {
         throw new DocumentError($"the profile has a part {JsonText.repr(bare)} already");
      }
   }

   /// <summary>Removes a part the frame doesn't run.</summary>
   public static void remove_part(JsonObject profile, string name)
   {
      root_of(profile, name);

      if (runs(profile.array(FRAME_KEY), FieldProfile.PART + name))
      {
         throw new DocumentError($"the frame runs the part {JsonText.repr(name)}: remove its \"part:{name}\" first");
      }

      JsonObject parts = profile.child(PARTS_KEY)!;
      parts.Remove(name);

      if (parts.Count == 0)
      {
         profile.Remove(PARTS_KEY);
      }
   }

   private static bool runs(JsonArray? items, string item)
   {
      return items?.Any(i => item.Equals(i) || (i as JsonObject)?.array(FieldProfile.FIRST)?.objects()
                                                                 .Any(b => runs(items_of(b), item)) == true) == true;
   }

   // -- the tree --------------------------------------------------------------------------------------------------

   private static JsonObject new_branch(string condition) => new()
   {
      [FieldProfile.WHEN] = condition, [FieldProfile.DO] = new JsonArray(),
   };

   private static bool is_else(object? branch) => (branch as JsonObject)?.ContainsKey(FieldProfile.ELSE) == true;

   private static JsonArray? items_of(JsonObject branch)
   {
      return branch.array(branch.ContainsKey(FieldProfile.ELSE) ? FieldProfile.ELSE : FieldProfile.DO);
   }

   private static JsonArray root_of(JsonObject profile, string? part)
   {
      return part is null
         ? profile.array_or_new(FRAME_KEY)
         : profile.child(PARTS_KEY)?.array(part) ??
           throw new DocumentError($"the profile has no part {JsonText.repr(part)}");
   }

   private static object? node(JsonArray root, IReadOnlyList<int> path)
   {
      object? found = root;

      for (int i = 0; i < path.Count; i++)
      {
         JsonArray? listed = i % 2 == 1 ? (found as JsonObject)?.array(FieldProfile.FIRST)
            : found as JsonArray ?? (found is JsonObject branch ? items_of(branch) : null);

         if (listed is null || path[i] < 0 || path[i] >= listed.Count)
         {
            throw new DocumentError($"no node at [{string.Join(", ", path)}]");
         }

         found = listed[path[i]];
      }

      return found;
   }

   private static JsonArray items_at(JsonArray root, IReadOnlyList<int> branch)
   {
      return node(root, branch) switch
      {
         JsonArray items => items,
         JsonObject given when items_of(given) is JsonArray items => items,
         _ => throw new DocumentError($"no node at [{string.Join(", ", branch)}]"),
      };
   }

   private static JsonArray siblings_of(JsonArray root, IReadOnlyList<int> at)
   {
      IReadOnlyList<int> above = [.. at.SkipLast(1)];
      return is_branch(at) ? ((JsonObject)node(root, above)!).array(FieldProfile.FIRST)! : items_at(root, above);
   }
}
