using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Effects;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Logic;

/// <summary>An owner of effect logic as lists show it.</summary>
internal sealed record OwnerRow(string kind, string name, string file, int line, int handlers)
{
   /// <summary>How requests name it.</summary>
   public string id => $"{kind}:{name}";
}

/// <summary>A handler of an owner as lists show it.</summary>
/// <param name="index">Its place among the owner's members.</param>
/// <param name="member">What it is: on, phase, point or sub.</param>
/// <param name="name">The hook, the phase, the point or the subroutine.</param>
/// <param name="per_foe">Whether it runs once for each foe.</param>
/// <param name="when">Its condition.</param>
/// <param name="statements">How many statements it has.</param>
internal sealed record HandlerRow(int index, string member, string name, bool per_foe, string when, int statements);

/// <summary>The owners of effect logic in a battle's sources: finding, adding, renaming and changing them.</summary>
internal static class LogicOwners
{
   private const string OWNER = "owner";
   private const string HANDLERS = "handlers";
   private const string KIND = "kind";
   private const string FOLDER = "effects";

   /// <summary>What names a handler.</summary>
   public static readonly IReadOnlyList<string> MEMBERS = ["on", "phase", "point", "sub"];

   /// <summary>The kinds of owners.</summary>
   public static readonly IReadOnlyList<string> KINDS = [.. LogicSources.KINDS.Keys, EffectHooks.GLOBAL];

   /// <summary>The owners, of one kind or all.</summary>
   public static List<OwnerRow> all(BattleProject project, string? kind = null)
   {
      if (kind is not null)
      {
         check_kind(kind);
      }

      return (from source in LogicSource.all(project)
              from one in source.owners
              where kind is null || one.span.kind == kind
              select new OwnerRow(one.span.kind, one.span.name, source.file, one.span.line,
                                  one.node.objects(HANDLERS).Count(is_member))).ToList();
   }

   /// <summary>Whether something has logic.</summary>
   public static bool has(BattleProject project, string kind, string name)
   {
      return all(project).Any(one => one.kind == kind && one.name == name);
   }

   /// <summary>Finds an owner by its name or as kind:name.</summary>
   public static (LogicSource source, int index) find(BattleProject project, string id)
   {
      (string? kind, string name) = split(id);
      List<(LogicSource source, int index)> found =
         (from source in LogicSource.all(project)
          from one in source.owners.Index()
          where one.Item.span.name == name && (kind is null || one.Item.span.kind == kind)
          select (source, one.Index)).ToList();

      if (found.Count == 0)
      {
         throw new DocumentError($"no logic for {JsonText.repr(id)} (add it with: effect add KIND NAME)");
      }

      return found.Count == 1 ? found[0] : throw new DocumentError(
         $"{JsonText.repr(id)} is not unique " +
         $"({string.Join(", ", found.Select(one => $"{span(one).kind}:{name} in {one.source.file}"))}); " +
         $"name it as kind:name");

      static OwnerSpan span((LogicSource source, int index) one) => one.source.owners[one.index].span;
   }

   /// <summary>An owner's syntax tree, to change.</summary>
   public static JsonObject tree_of(BattleProject project, string id)
   {
      (LogicSource source, int index) = find(project, id);
      JsonObject tree = JsonValues.copy_object(source.owners[index].node);
      tree.put_first("schema", EffectParser.SCHEMA);
      return tree;
   }

   /// <summary>An owner's text as its source has it.</summary>
   public static string text_of(BattleProject project, string id)
   {
      (LogicSource source, int index) = find(project, id);
      OwnerSpan span = source.owners[index].span;
      return source.text[span.start..span.end];
   }

   /// <summary>Writes a changed syntax tree back; the rest of the source stays as it is.</summary>
   public static void set_tree(BattleProject project, string id, JsonObject tree, string label = "Edit logic")
   {
      (LogicSource source, int index) = find(project, id);
      JsonObject node = checked_tree(tree);
      OwnerSpan span = source.owners[index].span;

      if (node.child(OWNER)?.text(KIND) != span.kind)
      {
         throw new DocumentError($"an owner keeps its kind ({span.kind})");
      }

      write(source.document, source.splice(new Dictionary<int, string?> { [index] = LogicSource.format(node) }), label);
   }

   /// <summary>Changes an owner's syntax tree.</summary>
   public static void change(BattleProject project, string id, string label, Action<JsonObject> change)
   {
      JsonObject tree = tree_of(project, id);
      change(tree);
      set_tree(project, id, tree, label);
   }

   /// <summary>Replaces an owner's text.</summary>
   public static void set_text(BattleProject project, string id, string text, string label = "Edit logic")
   {
      (LogicSource source, int index) = find(project, id);
      OwnerSpan span = source.owners[index].span;
      JsonObject owner = single_owner(text, source.file).child(OWNER)!;

      if (owner.text(KIND) != span.kind || owner.text(Given.NAME) != span.name)
      {
         throw new DocumentError($"the text is the logic of {owner["kind"]} {JsonText.repr(owner[Given.NAME])}, " +
                                 $"not of {span.kind} {JsonText.repr(span.name)}");
      }

      write(source.document, source.splice(new Dictionary<int, string?> { [index] = text.Trim('\n') }), label);
   }

   /// <summary>Gives an entry logic: an empty block at the end of a source.</summary>
   /// <returns>The source.</returns>
   public static string add(BattleProject project, string kind, string name, string? file = null,
                            string label = "Add logic", JsonArray? handlers = null)
   {
      check_kind(kind);

      if (kind == EffectHooks.GLOBAL)
      {
         if (!Given.is_filled(name))
         {
            throw new DocumentError("a global rule needs a name");
         }
      }
      else
      {
         check_entry(project, kind, name);
      }

      if (has(project, kind, name))
      {
         throw new DocumentError($"{kind} {JsonText.repr(name)} already has logic (in " +
                                 $"{find(project, $"{kind}:{name}").source.file})");
      }

      string? chosen = file ?? usual_source(project, kind);
      EditGroup.run(label, () =>
      {
         chosen ??= start_source(project, $"{FOLDER}/{list_of(kind)}{BattleProject.EFFECT_SUFFIX}", label);
         Document source = project.effect_source(chosen);
         string text = source.data.text("text") ?? "";
         string block = LogicSource.format(new JsonObject
         {
            [OWNER] = new JsonObject { [KIND] = kind, [Given.NAME] = name }, [HANDLERS] = handlers ?? [],
         });
         write(source, (Given.is_filled(text) ? text.TrimEnd('\n') + "\n\n" : "") + block + "\n", label);
      });
      return chosen!;
   }

   /// <summary>Takes an owner's logic away.</summary>
   public static void remove(BattleProject project, string id, string label = "Remove logic")
   {
      (LogicSource source, int index) = find(project, id);
      write(source.document, source.splice(new Dictionary<int, string?> { [index] = null }), label);
   }

   /// <summary>Gives an owner's logic to another entry of its kind.</summary>
   public static void rename(BattleProject project, string id, string name, string label = "Rename logic")
   {
      (LogicSource source, int index) = find(project, id);
      OwnerSpan span = source.owners[index].span;

      if (name == span.name)
      {
         return;
      }

      if (span.kind != EffectHooks.GLOBAL)
      {
         check_entry(project, span.kind, name);
      }

      if (has(project, span.kind, name))
      {
         throw new DocumentError($"{span.kind} {JsonText.repr(name)} already has logic");
      }

      JsonObject node = JsonValues.copy_object(source.owners[index].node);
      node.child(OWNER)![Given.NAME] = name;
      write(source.document, source.splice(new Dictionary<int, string?> { [index] = LogicSource.format(node) }), label);
   }

   /// <summary>Puts the sources into their canonical form.</summary>
   /// <returns>The sources that are not.</returns>
   public static List<string> format_all(BattleProject project, bool writes, string label = "Format logic")
   {
      List<string> changed = [];

      foreach (LogicSource source in LogicSource.all(project))
      {
         string canonical = EffectFormatter.format(source.tree);

         if (canonical != source.text)
         {
            changed.Add(source.file);

            if (writes)
            {
               write(source.document, canonical, label);
            }
         }
      }

      return changed;
   }

   /// <summary>The handlers of an owner.</summary>
   public static List<HandlerRow> handlers(BattleProject project, string id)
   {
      (LogicSource source, int index) = find(project, id);
      return (from one in (source.owners[index].node.array(HANDLERS) ?? []).Index()
              let handler = (JsonObject)one.Item!
              where is_member(handler)
              let member = MEMBERS.First(handler.ContainsKey)
              select new HandlerRow(one.Index, member, handler.text(member) ?? "",
                                    handler.get(EffectHooks.PER_FOE) is true,
                                    handler.ContainsKey("when") ? EffectFormatter.format_expression(handler["when"])
                                       : "", handler.array("body")?.Count ?? 0)).ToList();
   }

   /// <summary>The names of each owner's handlers, by kind and name.</summary>
   public static Dictionary<(string kind, string name), List<string>> member_names(BattleProject project)
   {
      return (from source in LogicSource.all(project)
              from one in source.owners
              group one.node by (one.span.kind, one.span.name)).ToDictionary(
         group => group.Key,
         group => group.SelectMany(node => node.objects(HANDLERS)).Where(is_member)
                       .Select(one => one.text(MEMBERS.First(one.ContainsKey)) ?? "").ToList());
   }

   /// <summary>The names an owner of a kind can have.</summary>
   public static List<string> entry_names(BattleProject project, string kind)
   {
      return kind == EffectHooks.GLOBAL ? all(project, kind).Select(one => one.name).ToList()
         : project.data_of(list_of(kind)).names(list_of(kind));
   }

   /// <summary>The list an owner's kind belongs to.</summary>
   public static string list_of(string kind) => LogicSources.KINDS.GetValueOrDefault(kind, "field");

   /// <summary>Changes a source's text as a step to undo.</summary>
   public static void write(Document source, string text, string label)
   {
      if (text != source.data.text("text"))
      {
         source.edit(label, () => source.data["text"] = text);
      }
   }

   private static bool is_member(JsonObject handler) => MEMBERS.Any(handler.ContainsKey);

   private static (string? kind, string name) split(string id)
   {
      int at = id.IndexOf(':');
      return at > 0 && KINDS.Contains(id[..at]) ? (id[..at], id[(at + 1)..]) : (null, id);
   }

   private static void check_kind(string kind)
   {
      if (!KINDS.Contains(kind))
      {
         throw new DocumentError($"unknown owner kind {JsonText.repr(kind)} (a battle's logic has " +
                                 $"{string.Join(", ", KINDS)})");
      }
   }

   private static void check_entry(BattleProject project, string kind, string name)
   {
      if (!entry_names(project, kind).Contains(name))
      {
         throw new DocumentError($"no {kind} {JsonText.repr(name)} in the battle manifest's {list_of(kind)}");
      }
   }

   private static JsonObject single_owner(string text, string what)
   {
      try
      {
         return EffectParser.parse(text, what).array("owners") is [JsonObject only] && only.ContainsKey(OWNER) ? only
            : throw new DocumentError($"{what}: give exactly one owner block (no comments outside it)");
      }
      catch (EffectError error)
      {
         throw new DocumentError(error.Message);
      }
   }

   private static JsonObject checked_tree(JsonObject tree)
   {
      JsonObject node = new(tree.Where(one => one.Key != "schema"));
      string text;

      try
      {
         text = LogicSource.format(node);
      }
      catch (Exception e) when (e is EffectError or KeyNotFoundException or InvalidCastException or
                                     NullReferenceException or ArgumentException or InvalidOperationException)
      {
         throw new DocumentError($"the AST is malformed ({e.GetType().Name}: {e.Message})");
      }

      return JsonValues.same(single_owner(text + "\n", "the formatted owner"), node) ? node : throw new DocumentError(
         "the AST does not round-trip through the formatter (a node is malformed)");
   }

   private static string? usual_source(BattleProject project, string kind)
   {
      return LogicSource.all(project).FirstOrDefault(one => one.owners.Any(owner => owner.span.kind == kind))?.file ??
         project.effects.Keys.FirstOrDefault(file => Path.GetFileNameWithoutExtension(file) == list_of(kind)) ??
         project.effects.Keys.FirstOrDefault();
   }

   private static string start_source(BattleProject project, string file, string label)
   {
      OrderedDictionary<string, Document> before = new(project.effects);
      project.battle.edit(label, () => project.battle.data.array_or_new(BattleProject.EFFECTS).Add(file));
      project.effects[file] = project.start_source(file);
      OrderedDictionary<string, Document> after = new(project.effects);
      EditGroup group = EditGroup.current!;
      group.on_undo(() => project.effects = before);
      group.on_redo(() => project.effects = after);
      group.on_rollback(() => project.effects = before);
      return file;
   }
}
