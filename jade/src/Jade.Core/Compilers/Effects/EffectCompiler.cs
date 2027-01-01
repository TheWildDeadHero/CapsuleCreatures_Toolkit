using Jade.Core.Json;
using static Jade.Core.Compilers.Effects.EffectHooks;
using static Jade.Core.Compilers.Effects.EffectLimits;

namespace Jade.Core.Compilers.Effects;

/// <summary>Compiles the syntax trees of effect logic to code.</summary>
internal sealed partial class EffectCompiler
{
   private static readonly HashSet<string> own_label_codes =
      ["too-many-locals", "stack-depth", "hook-budget", "step-budget", "program-size"];

   private static readonly IReadOnlyList<string> body_keys = ["then", "else", "body"];
   private readonly EffectCatalog catalog;
   private readonly string file;
   private readonly IReadOnlyDictionary<object, (int line, int column)> positions;
   private readonly IReadOnlyDictionary<object, string> files;
   private readonly Dictionary<(int owner, string name), int> subs = [];
   private readonly HashSet<(string code, object? node)> warned = [];
   private Dictionary<int, List<int>> calls = [];
   private EffectContext context = new();
   private EffectScope scope = new();
   private EffectProgram program;
   private object? current;
   private int repeats;

   private EffectCompiler(EffectCatalog catalog, string file,
                          IReadOnlyDictionary<object, (int line, int column)>? positions,
                          IReadOnlyDictionary<object, string>? files)
   {
      this.catalog = catalog;
      this.file = file;
      this.positions = positions ?? new Dictionary<object, (int, int)>();
      this.files = files ?? new Dictionary<object, string>();
      program = new EffectProgram { index = -1, owner = 0, label = "", node = [], hook = "" };
   }

   /// <summary>What is wrong.</summary>
   public List<EffectDiagnostic> diagnostics { get; } = [];

   /// <summary>The mistakes alone.</summary>
   public List<EffectDiagnostic> errors => diagnostics.Where(one => one.is_error).ToList();

   /// <summary>The owners, by number.</summary>
   public List<EffectOwner> owners { get; } = [];

   /// <summary>The programs, by number.</summary>
   public List<EffectProgram> programs { get; } = [];

   /// <summary>The functions of the points, by number.</summary>
   public List<PointFunction> points { get; } = [];

   /// <summary>The points of the catalog.</summary>
   public IReadOnlyList<string> point_names => catalog.points.Keys;

   private EffectAssembler assembler => program.assembler;

   /// <summary>Compiles owners; what is wrong is in <see cref="diagnostics"/>.</summary>
   /// <param name="owners">Their trees.</param>
   /// <param name="catalog">The names they can use.</param>
   /// <param name="file">Their file, for messages.</param>
   /// <param name="positions">Where the nodes stand.</param>
   /// <param name="files">The files of handlers from others.</param>
   public static EffectCompiler compile(IEnumerable<JsonObject> owners, EffectCatalog catalog, string file = "",
                                        IReadOnlyDictionary<object, (int line, int column)>? positions = null,
                                        IReadOnlyDictionary<object, string>? files = null)
   {
      EffectCompiler compiler = new(catalog, file, positions, files);
      compiler.run(owners.Where(owner => owner.ContainsKey("owner")).ToList());
      return compiler;
   }

   /// <summary>The function of a point's handler.</summary>
   /// <exception cref="EffectError">It has a mistake.</exception>
   public static PureHandler point_function(JsonObject handler, EffectCatalog catalog)
   {
      EffectCompiler compiler = new(catalog, "", null, null);
      string point = handler.text("point") ?? "";
      compiler.context = new EffectContext { label = $"point {point}", in_point = true, hook = point };
      PureHandler function = new PureBuilder(compiler).handler(handler);
      return compiler.errors.Count == 0
         ? function
         : throw new EffectError(string.Join("; ", compiler.errors.Select(one => $"{one.severity}: {one.message}")));
   }

   private void run(List<JsonObject> given)
   {
      HashSet<(string, string)> seen = [];
      List<(int owner, JsonObject node, string label)> point_nodes = [];
      given.ForEach(owner => declare_owner(owner, seen, point_nodes));
      check_calls();
      programs.ForEach(generate);

      foreach ((int owner, JsonObject node, string label) in point_nodes)
      {
         generate_point(owner, node, label);
      }

      context = new EffectContext();

      if (errors.Count == 0)
      {
         link();
      }
   }

   /// <summary>Notes a mistake.</summary>
   internal void error(string code, object? node, params IReadOnlyList<(string name, object? value)> values)
   {
      report(EffectDiagnostic.ERROR, code, node, values);
   }

   private void warn(string code, object? node, params IReadOnlyList<(string name, object? value)> values)
   {
      if (warned.Add((code, node)))
      {
         report(EffectDiagnostic.WARNING, code, node, values);
      }
   }

   private void report(string severity, string code, object? node, IReadOnlyList<(string name, object? value)> values)
   {
      (int line, int column) = node is null ? (0, 0) : positions.GetValueOrDefault(node);

      if (line == 0 && current is not null)
      {
         (line, column) = positions.GetValueOrDefault(current);
      }

      string label = context.label.Length > 0 && !own_label_codes.Contains(code) ? context.label + ": " : "";
      string? own_file = node is null ? null : files.GetValueOrDefault(node);
      string place = own_file is { Length: > 0 } ? own_file : context.file.Length > 0 ? context.file : file;
      diagnostics.Add(new EffectDiagnostic(code, severity, label + EffectMessages.format(code, values), place, line,
                                           column));
   }

   private void declare_owner(JsonObject node, HashSet<(string, string)> seen,
                              List<(int owner, JsonObject node, string label)> point_nodes)
   {
      string kind = node.child("owner")!.text("kind")!;
      string name = node.child("owner")!.text("name")!;
      string label = $"{kind} {JsonText.format_flat(name)}";
      context = new EffectContext { label = label };

      if (!seen.Add((kind, name)))
      {
         error("duplicate-owner", node, ("kind", kind), ("name", name));
      }

      EffectOwner owner = new()
      {
         kind = kind, name = name, id = owner_id(node, kind, name), tags = tags_of(node),
         flags = node.get("announce") is true ? EffectOwner.ANNOUNCE : 0,
      };
      int index = owners.Count;
      owners.Add(owner);
      List<JsonObject> members = (node.array("handlers") ?? []).objects()
         .Where(member => member.text("stmt") != "comment").ToList();

      foreach (JsonObject member in members.Where(member => member.ContainsKey("sub")))
      {
         declare_sub(member, index, label);
      }

      foreach (JsonObject member in members.Where(member => !member.ContainsKey("sub")))
      {
         if (member.text("point") is string point)
         {
            declare_point(member, owner, point, $"{label} point {point}", point_nodes, index);
         }
         else
         {
            declare_handler(member, owner, index, label);
         }
      }
   }

   private int owner_id(JsonObject node, string kind, string name)
   {
      if (!OWNER_KINDS.TryGetValue(kind, out string? list))
      {
         error("syntax", node, ("text", $"unknown owner kind {JsonText.repr(kind)}"));
         return 0;
      }

      if (list is null)
      {
         return owners.Count(owner => owner.kind == GLOBAL);
      }

      if (catalog.find(list, name) is int id)
      {
         return id;
      }

      error("unknown-owner", node, ("kind", kind), ("name", name), ("list", list));
      return 0;
   }

   private int tags_of(JsonObject node)
   {
      List<string> names = (node.array("tags") ?? []).OfType<string>().ToList();
      int tags = names.Aggregate(0, (all, name) => all | (1 << lookup("tags", name, node, "tag")));

      if (names.Count > MAX_TAGS)
      {
         error("too-many-tags", node, ("limit", MAX_TAGS));
      }

      return tags & U16_MAX;
   }

   private void declare_sub(JsonObject node, int owner, string label)
   {
      string name = node.text("sub")!;

      if (!subs.TryAdd((owner, name), programs.Count))
      {
         error("duplicate-sub", node, ("name", name));
         return;
      }

      programs.Add(new EffectProgram
      {
         index = programs.Count, owner = owner, label = $"{label} sub {name}", node = node, hook = "",
      });
   }

   private void declare_point(JsonObject node, EffectOwner owner, string point, string label,
                              List<(int owner, JsonObject node, string label)> point_nodes, int index)
   {
      int number = catalog.points.IndexOf(point);

      if (number < 0)
      {
         error("unknown-point", node, ("name", point));
         return;
      }

      owner.handlers.Add(new EffectHandler(number, EffectHandler.POINT, point_nodes.Count));
      point_nodes.Add((index, node, label));
   }

   private void declare_handler(JsonObject node, EffectOwner owner, int index, string label)
   {
      bool is_hook = node.ContainsKey("on");
      string hook = (is_hook ? node.text("on") : node.text("phase"))!;

      if (!check_handler(node, owner.kind, hook, is_hook))
      {
         return;
      }

      bool per_foe = node.get(PER_FOE) is true;
      owner.handlers.Add(new EffectHandler(number(hook), per_foe ? EffectHandler.PER_FOE : 0, programs.Count));
      programs.Add(new EffectProgram
      {
         index = programs.Count, owner = index, label = $"{label} {(is_hook ? "on " : "")}{hook}", node = node,
         hook = hook,
         may_yield = (owner.kind == MOVE && YIELD_PHASES.Contains(hook)) ||
            (CONDITION_KINDS.Contains(owner.kind) && YIELD_HOOKS.Contains(hook)),
      });
   }

   private bool check_handler(JsonObject node, string kind, string hook, bool is_hook)
   {
      if (!is_hook)
      {
         if (kind != MOVE)
         {
            error("phase-owner", node, ("phase", hook));
         }

         return kind == MOVE;
      }

      if (find(hook) is not HookSpec spec)
      {
         error("unknown-hook", node, ("name", hook));
      }
      else if (kind == MOVE)
      {
         error("move-hook", node, ("phases", string.Join(", ", MOVE_PHASES)), ("hook", hook));
      }
      else if (!spec.owners.Contains(kind))
      {
         error("hook-owner", node, ("kind", kind), ("hook", hook));
      }
      else if (node.get(PER_FOE) is true && !PER_FOE_HOOKS.Contains(hook))
      {
         error("per-foe", node, ("hook", hook));
      }
      else
      {
         return true;
      }

      return false;
   }

   /// <summary>Every statement of a body, with those inside others.</summary>
   private static IEnumerable<JsonObject> flat(JsonArray? body)
   {
      return (body ?? []).objects().SelectMany(
         one => body_keys.SelectMany(key => flat(one.array(key))).Prepend(one));
   }
}
