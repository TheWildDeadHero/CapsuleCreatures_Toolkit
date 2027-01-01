using Jade.Core.Documents;
using Jade.Core.Panels;

namespace Jade.Core.Saves;

/// <summary>The part of a test save's editor that shows the game's own data in the save.</summary>
/// <param name="save">Gives the test save, or null while there is none.</param>
internal sealed class GameBlockForm(Func<Document?> save) : Panel
{
   private const int MAX_BYTES = int.MaxValue;
   private const int HEX_LINES = 6;

   /// <summary>Bytes of the largest block whose zeros at the end are shown too.</summary>
   private const int MOST_SHOWN = 0x10000;

   private Document? shown;
   private int revision = -1;
   private long version;
   private long size = 1;
   private string hex = "";

   public override string id => "game_block";

   public override string title => "Game block (the image's Game section: the game's own save data)";

   public override Node view()
   {
      Document? current = save();
      take(current);
      string info = current is null ? ""
         : GameBlock.describe(current) ?? "(no game block: the image has no Game section)";
      return new Group(title, new Column(
         new Row(
            new NumberField("Version", version, 0, GameBlock.MAX_VERSION, value => version = (long)value)
            {
               tip = "The version the game passes in its save::GameBlock (another one: not loaded)",
            },
            new NumberField("Size", size, 1, MAX_BYTES, value => size = (long)value)
            {
               tip = "The game's game_block_bytes() (another size: not loaded)",
            },
            new Button("Apply", () => change("Game block", s => GameBlock.set(s, version, size, typed())))
            {
               tip = "Write the version, size and bytes",
            },
            new Button("From a save file...", () => attempt(take_file))
            {
               tip = "Take the Game section of a save the game wrote",
            },
            new Button("Remove", () => change("No game block", GameBlock.clear))
            {
               enabled = current is not null && GameBlock.settings(current) is not null,
               tip = "The image has no Game section",
            }) { wraps = true },
         new TextField(null, hex, text => hex = text)
         {
            key = "hex", lines = HEX_LINES, mono = true, live = true,
            placeholder = "hex bytes (the rest of the block is zeros)",
         },
         new Label(info) { key = "game_info" }))
      {
         enabled = current is not null,
      };
   }

   /// <summary>Fills the form when another save is shown or the save changed.</summary>
   private void take(Document? current)
   {
      if (current == shown && current?.revision == revision)
      {
         return;
      }

      (shown, revision) = (current, current?.revision ?? -1);
      (version, size, hex) = (0, 1, "");

      if (current is null || GameBlock.settings(current) is not { } block)
      {
         return;
      }

      (version, size) = (block.integer("version", 0), block.integer("size", 1));

      try
      {
         hex = string.Join('\n', GameBlock.hex_rows(current, MOST_SHOWN));
      }
      catch (DocumentError)
      {
         // The line under the bytes says what is wrong with them.
      }
   }

   private byte[] typed()
   {
      try
      {
         return GameBlock.parse(hex);
      }
      catch (DocumentError)
      {
         throw new DocumentError("the bytes are hex digits, two per byte");
      }
   }

   private void change(string label, Action<Document> make)
   {
      if (save() is Document current)
      {
         attempt(() => current.edit(label, () => make(current)));
      }
   }

   private async Task take_file()
   {
      if (await host.open_file(new FileQuestion("Game block from a save file", ".sav", ".bin", "*")) is string path)
      {
         change("Game block from a save", s => GameBlock.take(s, path));
      }
   }
}
