using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;
using Xunit;

namespace Jade.Core.Tests;

public sealed class TextTablesPanelTests : IDisposable
{
   private const string KEY = "text:HELLO";

   private readonly string folder = Directory.CreateTempSubdirectory("jade-tables-").FullName;
   private readonly SilentHost host = new();
   private readonly AssetsPage page = new();

   public TextTablesPanelTests()
   {
      // A font of two letters, 4 pixels wide each.
      write("small.font.json", """
         {"schema": "capsule.font/2", "name": "small", "cell": [8, 4], "line_height": 10,
          "glyphs": {"A": {"width": 4, "rows": ["01000000", "10100000", "11100000", "10100000"]},
                     "B": {"width": 4, "rows": ["11000000", "11100000", "10100000", "11000000"]},
                     " ": {"width": 4, "rows": ["00000000", "00000000", "00000000", "00000000"]}}}
         """);
      write("en/texts.json", """
         {"schema": "capsule.texts/1", "language": "en", "fonts": {"small": "../small.font.json"},
          "box": {"font": "small", "width": 12, "lines": 2},
          "texts": {"text:HELLO": {"text": "AB\nABAB", "wrap": "original"}, "text:BYE": "AB AB AB"}}
         """);
      write("fr/texts.json", """
         {"schema": "capsule.texts/1", "language": "fr", "texts": {"text:HELLO": "BA"}}
         """);
      write("assets.json", """
         {"schema": "capsule.assets/1", "text_tables": ["en/texts.json"], "assets": []}
         """);
      page.host = host;
      page.open(Path.Combine(folder, "assets.json"));
      page.show_panel("text_tables");
      page.view();
   }

   private Node shown => page.panel.view();

   private Document table => page.documents.First(
      document => document.path == Path.GetFullPath(Path.Combine(folder, "en/texts.json")));

   public void Dispose() => Directory.Delete(folder, true);

   [Fact]
   public void a_line_wider_than_its_box_is_shown_until_it_fits()
   {
      Assert.Equal("1 line(s) wider than the box (12 px): line 2 is 16 px", shown.find<Label>("verdict").text);
      Assert.Equal($"! {KEY}", shown.find<EntryList>("texts").entries[0].text);
      shown.find<CodeField>($"text:{KEY}").commit("AB\nAB");
      Assert.Equal("Fits the box.", shown.find<Label>("verdict").text);
      Assert.Equal("Edit text", page.undo_label);
      Assert.StartsWith("1 authored texts checked against the box: 0 lines wider",
         shown.find<Label>("fit_summary").text);
      page.undo();
      shown.find<NumberField>("Width").commit(16);
      Assert.Equal("Fits the box.", shown.find<Label>("verdict").text);
   }

   [Fact]
   public void a_wrapped_text_shows_a_picture_for_each_page()
   {
      shown.find<EntryList>("texts").select("text:BYE");
      Assert.Equal("Broken to the box at spaces (auto).", shown.find<Label>("verdict").text);
      Assert.Equal("of 2", shown.find<Label>("waits").text);
      Canvas first = shown.find<Canvas>("preview");
      Assert.Equal((20, 28), (first.w, first.h));
      byte[] page_one = first.paint().rgba;
      shown.find<NumberField>("Wait").commit(1);
      Assert.NotEqual(page_one, shown.find<Canvas>("preview").paint().rgba);
   }

   [Fact]
   public void the_languages_show_what_is_missing()
   {
      Table languages = shown.find<Table>("languages");
      Assert.Equal(["Key", "en (build)", "fr"], languages.columns.Select(column => column.title));
      Assert.Equal(["text:BYE", "AB AB AB", "(missing)"], languages.rows[1].Select(cell => cell.text));
      Assert.Contains("fr lacks 1 keys: text:BYE", shown.find<Label>("language_summary").text);
      shown.find<Check>("Missing only").set(true);
      Assert.Single(shown.find<Table>("languages").rows);
      shown.find<Table>("languages").select!(0, 0);
      Assert.True(shown.shows<CodeField>("text:text:BYE"));
   }

   [Fact]
   public void texts_are_added_renamed_and_removed()
   {
      host.answer("text:NEW ONE");
      shown.press("Add...");
      host.answer(KEY);
      shown.press("Rename...");
      Assert.True(table.data.child("texts")!.ContainsKey("text:NEW ONE"));
      host.answer("text:THREE");
      shown.press("Rename...");
      Assert.Equal("text:THREE", shown.find<EntryList>("texts").selected);
      shown.press("Remove");
      Assert.Equal([KEY, "text:BYE"], table.data.child("texts")!.Keys);
   }

   [Fact]
   public void markup_is_put_in_and_colored()
   {
      MenuEntry controls = shown.find<MenuButton>("Insert").entries[0];
      controls.entries.First(entry => entry.label.StartsWith("{colors:0,0,0}")).click!();
      CodeField field = shown.find<CodeField>($"text:{KEY}");
      Assert.Equal(("{colors:0,0,0}", 1), (field.insert_text, field.insert_request));
      Assert.Equal([SpanKind.Command, SpanKind.Error], field.color("a{pause:3} {nothing}").Select(span => span.kind));
   }

   private void write(string file, string text)
   {
      string path = Path.Combine(folder, file);
      Directory.CreateDirectory(Path.GetDirectoryName(path)!);
      File.WriteAllText(path, text);
   }
}
