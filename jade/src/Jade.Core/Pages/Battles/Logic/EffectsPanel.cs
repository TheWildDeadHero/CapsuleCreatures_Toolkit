using Jade.Core.Battles;
using Jade.Core.Battles.Logic;
using Jade.Core.Compilers.Effects;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Logic;

/// <summary>The effect logic of the battle: its owners, their handlers, and the statements as blocks or as
/// text.</summary>
internal sealed class EffectsPanel : BattlePanel
{
   private const string BLOCKS = "blocks";
   private const string TEXT = "text";
   private const string HANDLERS = "handlers";

   private readonly LogicOwnersPart owners;
   private readonly LogicHandlersPart handlers;
   private readonly LogicBlocksPart blocks;
   private readonly LogicTextPart source;
   private string? shown_file;

   /// <summary>Makes the panel.</summary>
   public EffectsPanel(BattlePage page) : base(page)
   {
      owners = new LogicOwnersPart(this);
      handlers = new LogicHandlersPart(this);
      blocks = new LogicBlocksPart(this);
      source = new LogicTextPart(this);
   }

   /// <inheritdoc/>
   public override string id => "effects";

   /// <inheritdoc/>
   public override string title => "Effects";

   /// <summary>The owner shown, or null.</summary>
   public (string kind, string name)? owner { get; private set; }

   /// <summary>The owner as requests name it.</summary>
   public string owner_id => owner is (string kind, string name) ? $"{kind}:{name}" : "";

   /// <summary>The owner's syntax tree as it was when it last parsed, or null.</summary>
   public JsonObject? tree { get; private set; }

   /// <summary>Whether the owner has logic that can be changed now.</summary>
   public bool is_editable { get; private set; }

   /// <summary>Whether every source parses.</summary>
   public bool is_read { get; private set; }

   /// <summary>The picked handler, statement or block of the owner, or null.</summary>
   public NodePath? picked { get; private set; }

   /// <summary>The source shown as text, or null.</summary>
   public string? file => shown_file is not null && project.effects.ContainsKey(shown_file) ? shown_file
      : project.effects.Keys.FirstOrDefault();

   /// <summary>The place of the picked handler, or null.</summary>
   public int? handler => picked is { count: > 1 } path && path.steps[1] is int at ? at : null;

   /// <summary>Which view is open: blocks or text.</summary>
   public string view_name { get; private set; } = BLOCKS;

   /// <inheritdoc/>
   protected override Document document
   {
      get => file is string name && project.effects.TryGetValue(name, out Document? found) ? found : project.battle;
   }

   /// <summary>Shows an owner, named "move:Name" or only by its name; false if there is none.</summary>
   public bool pick(string wanted)
   {
      return owners.find(project, wanted) is (string kind, string name) && show(kind, name);
   }

   /// <summary>Shows an owner.</summary>
   public bool show(string kind, string name)
   {
      owner = (kind, name);
      picked = null;
      tree = null;
      source.go_to(owners.row_of(kind, name)?.line ?? 0);
      refresh();
      return true;
   }

   /// <summary>Picks a handler, a statement or a block.</summary>
   public void select(NodePath? path)
   {
      picked = path;
      handlers.follow();
      blocks.forget();
      refresh();
   }

   /// <summary>Shows a source at a place.</summary>
   public void open_text(string? name, int line)
   {
      if (name is { Length: > 0 } && name != file)
      {
         owner = owners.rows.LastOrDefault(one => one.file == name && one.line <= Math.Max(line, 1)) is OwnerRow row
            ? (row.kind, row.name) : owner;
         picked = null;
         tree = null;
         shown_file = name;
      }

      view_name = TEXT;
      source.go_to(line);
      refresh();
   }

   /// <summary>Changes the owner's syntax tree in one step to undo.</summary>
   /// <param name="label">What the step is called.</param>
   /// <param name="change">Makes the change; says what is picked then, or null for what is picked now.</param>
   public bool change(string label, Func<JsonObject, NodePath?> change)
   {
      if (!is_editable)
      {
         return false;
      }

      NodePath? then = null;
      bool is_done = edit(label, () => LogicOwners.change(project, owner_id, label, tree => then = change(tree)));

      if (is_done && then is not null)
      {
         select(then);
      }

      return is_done;
   }

   /// <summary>Says which owner is shown after its logic was renamed.</summary>
   public void renamed(string name) => owner = owner is (string kind, _) ? (kind, name) : null;

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      read(battle);
      IReadOnlyList<LogicProblem> problems = LogicCheck.problems(battle);
      LogicProblem? unread = battle.effects.Select(one => LogicSource.problem_of(one.Key, one.Value))
         .FirstOrDefault(one => one is not null);
      Node shown = view_name == TEXT ? source.node(battle, problems) : blocks.node(battle);
      return new Split(true, owners.node(battle) with { weight = 2 }, handlers.node(battle) with { weight = 2 },
                       new Column(unread is null ? null : banner(unread),
                                  new Tabs([new Tab(BLOCKS, "Block view"), new Tab(TEXT, "Text view")], view_name,
                                           show_view, shown) { weight = 1 }, state_of(problems)) { weight = 5 });
   }

   private void show_view(string name)
   {
      view_name = name;
      refresh();
   }

   private void read(BattleProject battle)
   {
      is_read = owners.read(battle);
      OwnerRow? row = owner is (string kind, string name) ? owners.row_of(kind, name) : null;
      shown_file = row?.file ?? file;
      bool can_read = row is not null && is_read;
      is_editable = can_read;

      if (can_read)
      {
         tree = LogicOwners.tree_of(battle, owner_id);
      }
      else if (row is null)
      {
         tree = null;
      }

      if (tree is null)
      {
         picked = null;
      }
      else if (picked is null || !exists(picked))
      {
         picked = first_handler();
         handlers.follow();
         blocks.forget();
      }
   }

   private bool exists(NodePath path)
   {
      try
      {
         return LogicTree.node_at(tree, path) is not null;
      }
      catch (DocumentError)
      {
         return false;
      }
   }

   private NodePath? first_handler()
   {
      int at = tree!.objects(HANDLERS).ToList().FindIndex(one => one.text("stmt") != "comment");
      return at < 0 ? null : new NodePath(HANDLERS, at);
   }

   private Row banner(LogicProblem problem)
   {
      return new Row(
         new Label($"Does not parse: {problem}. The blocks show the last version that parsed (read only until the " +
                   $"text parses again).", TextStyle.Error) { weight = 1, selectable = true },
         new Button("Go to", () => open_text(problem.file, problem.line)) { tip = "Show the error in the text" });
   }

   private static Label state_of(IReadOnlyList<LogicProblem> problems)
   {
      int errors = problems.Count(one => one.is_error);
      return new Label(problems.Count == 0 ? "The logic checks."
                          : $"{errors} error(s), {problems.Count - errors} warning(s) in the logic",
                       errors > 0 ? TextStyle.Error : TextStyle.Muted) { key = "logic state" };
   }
}
