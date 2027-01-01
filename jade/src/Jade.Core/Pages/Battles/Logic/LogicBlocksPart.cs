using Jade.Core.Battles;
using Jade.Core.Battles.Logic;
using Jade.Core.Compilers.Effects;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Logic;

/// <summary>The statements of an owner as blocks, the statements to insert, and the fields of the picked one.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class LogicBlocksPart(EffectsPanel panel)
{
   private const string HANDLERS = "handlers";
   private const string BODY = "body";
   private const string STATEMENT = "stmt";
   private const string COMMENT = "comment";
   private const string EMPTY = "(empty)";
   private const double TREE_WEIGHT = 3;

   private readonly LogicFieldsPart fields = new(panel);
   private List<StatementTemplate> templates = [];
   private string? template;

   /// <summary>Forgets what was typed and not taken.</summary>
   public void forget() => fields.forget();

   /// <summary>The blocks, the palette and the fields.</summary>
   public Node node(BattleProject battle)
   {
      templates = StatementPalette.all(battle);
      JsonObject? now = panel.picked is NodePath path && panel.tree is JsonObject tree
         ? LogicTree.node_at(tree, path) as JsonObject : null;
      bool is_statement = now?.ContainsKey(STATEMENT) == true && panel.picked!.count > 2;
      return new Split(false,
         new Split(true, tree_node(is_statement) with { weight = TREE_WEIGHT },
                   palette() with { weight = 1 }) { weight = 2 },
         new Scroll(fields.node(battle, now)) { weight = 1 });
   }

   private Column tree_node(bool is_statement)
   {
      List<ListEntry> entries = (panel.tree?.array(HANDLERS) ?? []).objects().Index()
         .Select(one => handler_entry(new NodePath(HANDLERS, one.Index), one.Item)).ToList();
      return new Column(
         new EntryList(entries, panel.picked?.text, id => panel.select(new NodePath(id)))
         {
            key = "statements", weight = 1, move = panel.is_editable ? drop_before : null,
            drop_into = panel.is_editable ? drop_into : null,
         },
         Fields.row(button("Up", () => move(-1)), button("Down", () => move(1)), button("Delete", remove)));

      Button button(string label, Action click)
      {
         return new Button(label, click) { enabled = panel.is_editable && is_statement, key = $"statement {label}" };
      }
   }

   private static ListEntry handler_entry(NodePath path, JsonObject handler)
   {
      return handler.text(STATEMENT) == COMMENT
         ? new ListEntry(path.text, EffectFormatter.handler_head(handler)) { style = TextStyle.Muted }
         : new ListEntry(path.text, EffectFormatter.handler_head(handler))
         {
            style = TextStyle.Heading, entries = block_entries(path.then(BODY), handler.array(BODY)),
         };
   }

   private static List<ListEntry> block_entries(NodePath path, JsonArray? body)
   {
      return body is not { Count: > 0 } ? [new ListEntry(path.text, EMPTY) { style = TextStyle.Muted }]
         : body.objects().Index().Select(one => statement_entry(path.then(one.Index), one.Item)).ToList();
   }

   private static ListEntry statement_entry(NodePath path, JsonObject statement)
   {
      List<ListEntry> inside = [];

      foreach ((int i, string key) in StatementFields.blocks_of(statement).Index())
      {
         NodePath at = path.then(key);
         JsonArray? body = statement.array(key);

         if (i == 0)
         {
            inside.AddRange(block_entries(at, body));
         }
         else if (body is not null)
         {
            inside.Add(new ListEntry(at.text, key) { entries = body.Count > 0 ? block_entries(at, body) : [] });
         }
      }

      return new ListEntry(path.text, EffectFormatter.statement_head(statement))
      {
         entries = inside, style = statement.text(STATEMENT) == COMMENT ? TextStyle.Muted : TextStyle.Normal,
      };
   }

   private Column palette()
   {
      List<ListEntry> groups = templates.Index().GroupBy(one => one.Item.group).Select(
         group => new ListEntry($"group {group.Key}", group.Key)
         {
            selectable = false,
            entries = group.Select(one => new ListEntry(id_of(one.Item), one.Item.label)
            {
               tip = one.Item.text ?? "the battle has no name for it yet", selectable = one.Item.text is not null,
               style = one.Item.text is null ? TextStyle.Muted : TextStyle.Normal,
            }).ToList(),
         }).ToList();
      return new Column(
         new Label("Insert", TextStyle.Heading),
         new EntryList(groups, template, id => template = id)
         {
            key = "palette", weight = 1, activate = insert, enabled = panel.is_editable,
         },
         new Button("Insert", () => insert(template))
         {
            key = "insert statement", enabled = panel.is_editable,
            tip = "Insert the palette's statement after the selected row (or into the selected block)",
         });
   }

   private static string id_of(StatementTemplate one) => $"{one.group}/{one.label}";

   private void insert(string? id)
   {
      template = id;

      if (templates.Find(one => id_of(one) == id)?.text is not string text
          || target() is not (NodePath block, var index))
      {
         panel.report("Insert: pick a statement of the list and a place in the logic");
         return;
      }

      panel.change("Insert statement", tree => block.then(LogicTree.insert(tree, block, index,
                                                                           LogicParts.statement(text))));
   }

   private (NodePath block, int? index)? target()
   {
      if (panel.picked is not NodePath path)
      {
         return null;
      }

      return LogicTree.node_at(panel.tree, path) is JsonArray ? (path, null)
         : path.count > 2 ? (path.parent, (int)path.last! + 1)
         : (path.then(BODY), null);
   }

   private void move(int by)
   {
      if (panel.picked is NodePath path)
      {
         panel.change("Move statement",
                      tree => LogicTree.move(tree, path, by) ? path.parent.then((int)path.last! + by) : null);
      }
   }

   private void remove()
   {
      if (panel.picked is not NodePath path)
      {
         return;
      }

      panel.change("Delete statement", tree =>
      {
         LogicTree.remove(tree, path);
         int left = ((JsonArray)LogicTree.node_at(tree, path.parent)!).Count;
         return left == 0 ? path.first(2) : path.parent.then(Math.Min((int)path.last!, left - 1));
      });
   }

   private void drop_before(string id, string? before)
   {
      if (before is null)
      {
         return;
      }

      NodePath place = new(before);
      drop(id, place.count > 2 && place.last is int at ? (place.parent, at) : (block_of(place), 0));
   }

   private void drop_into(string id, string? onto)
   {
      if (onto is null)
      {
         return;
      }

      NodePath place = new(onto);
      bool is_plain = LogicTree.node_at(panel.tree, place) is JsonObject node && place.count > 2 &&
         StatementFields.blocks_of(node).Count == 0;
      drop(id, is_plain ? (place.parent, (int)place.last! + 1) : (block_of(place), null));
   }

   private NodePath block_of(NodePath place)
   {
      return LogicTree.node_at(panel.tree, place) is not JsonObject node ? place
         : place.then(place.count > 2 ? StatementFields.blocks_of(node)[0] : BODY);
   }

   private void drop(string id, (NodePath block, int? index) place)
   {
      NodePath path = new(id);

      if (path.count > 2 && path.last is int)
      {
         panel.change("Move statement", tree => LogicTree.move_to(tree, path, place.block, place.index));
      }
   }
}
