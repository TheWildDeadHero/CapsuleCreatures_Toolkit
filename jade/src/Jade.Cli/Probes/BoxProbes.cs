using System.Security.Cryptography;
using Jade.Core.Assets;
using Jade.Core.Assets.Boxes;
using Jade.Core.Assets.Menus;
using Jade.Core.Compilers.Assets;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;
using static Jade.Cli.Probes.EditRun;

namespace Jade.Cli.Probes;

/// <summary>Probes of text boxes and menus.</summary>
internal static class BoxProbes
{
   private const int A = 0;
   private const int B = 1;
   private const int C = 2;
   private const int D = 3;
   private const int DRAWN_FRAMES = 7;

   private static readonly Dictionary<string, EditOperation> operations = new()
   {
      ["add"] = (d, a) => BoxStyles.add(d, text(a, A), a[B] as string, a[C] as string),
      ["remove"] = (d, a) => nothing(() => BoxStyles.remove(d, text(a, A))),
      ["key"] = (d, a) => nothing(() => BoxStyles.rename(d, text(a, A), text(a, B))),
      ["font"] = (d, a) => nothing(() => BoxStyles.set_font(d, text(a, A), a[B] as string)),
      ["value"] = (d, a) => nothing(() => BoxStyles.set_value(d, text(a, A), text(a, B), text(a, C), a[D])),
      ["palette"] = (d, a) => nothing(() => BoxStyles.set_palette(d, text(a, A), texts(a[B]))),
      ["frame_palette"] = (d, a) => nothing(() => BoxStyles.set_frame_palette(d, text(a, A), texts(a[B]))),
      ["frame_image"] = (d, a) => nothing(() => BoxStyles.set_frame_image(d, text(a, A), a[B] as string)),
      ["arrow"] = (d, a) => nothing(() => BoxStyles.set_arrow(d, text(a, A), a[B] as JsonObject)),
      ["control_font"] = (d, a) => nothing(() => BoxStyles.set_control_font(d, text(a, A), (int)(long)a[B]!,
                                                                            a[C] as string)),
      ["colors"] = (d, a) => nothing(() => BoxStyles.set_preview_colors(d, text(a, A), texts(a[B])!)),
      ["entries"] = (d, a) => nothing(() => BoxStyles.set_frame_entries(d, text(a, A), integers(a[B]))),
      ["move_old"] = (d, _) => new JsonArray(BoxStyles.move_old_styles(d).Select(
         m => new JsonArray([m.name, m.key, new JsonArray(m.dropped)]))),
      ["menu"] = (d, a) => nothing(() => MenuStyles.set_menu(d, text(a, A), a[B] is true)),
      ["menu_value"] = (d, a) => nothing(() => MenuStyles.set_value(d, text(a, A), text(a, B), a[C])),
      ["menu_preview"] = (d, a) => nothing(() => MenuPreview.set(d, text(a, A), text(a, B), a[C])),
      ["look"] = (d, a) => look(d, text(a, A)),
   };

   /// <summary>Adds the probes to a table.</summary>
   public static void add(ProbeTable table)
   {
      table.add("boxes.edits", request => run(request, operations));
      table.add("boxes.settings", _ => new JsonArray([
         new JsonArray(BoxSettings.ALL.Select(s => new JsonArray([
            s.group, s.name, s.missing, (long)s.lowest, (long)s.highest, new JsonArray(s.words),
            BoxSettings.remarks(s.group).GetValueOrDefault(s.name)]))),
         new JsonArray(MenuStyles.ALL.Select(s => new JsonArray([
            s.name, s.kind.ToString(), (long)s.lowest, (long)s.highest, new JsonArray(s.words), s.missing,
            MenuStyles.remarks().GetValueOrDefault(s.name)])))]));
      table.add("boxes.type", type);
      table.add("boxes.menu", run_menu);
      table.add("boxes.keys", request => numbers(MenuKeys.parse(request.text("script")!, int.MaxValue)));
   }

   private static JsonArray look(Document manifest, string key)
   {
      JsonObject style = BoxStyles.style(manifest, key);
      (int width, int lines) = BoxStyles.table_box(style);
      Dictionary<string, int> numbers = MenuStyles.numbers(style);
      return new JsonArray([
         new JsonArray(BoxChecks.check(style, manifest.folder, null, TextBoxFonts.known(manifest))),
         new JsonArray(BoxChecks.check(style, manifest.folder, font_of(manifest.folder, style.text("font")))),
         digest(BoxPicture.draw(style, manifest.folder)),
         BoxPicture.arrow_strip(style, manifest.folder) is Core.Compilers.PixelImage strip ? digest(strip) : null,
         new JsonArray([(long)width, (long)lines]),
         new WindowStorage(BoxStyle.window(style, "width"), BoxStyle.window(style, "height")).ToString(),
         new JsonObject().with(MenuStyles.ALL.Where(s => s.kind != MenuSettingKind.Sprite)
                                         .Select(s => (s.name, (object?)(long)numbers[s.name])))]);
   }

   private static JsonObject type(JsonObject request)
   {
      JsonObject style = request.child("style")!;
      string folder = request.text("folder")!;
      Dictionary<int, IReadOnlyList<int>> placeholders = request.child("placeholders")!.ToDictionary(
         p => int.Parse(p.Key), p => (IReadOnlyList<int>)integers(p.Value));
      Dictionary<int, CompiledFont> fonts = TextBoxFonts.control_fonts(style).ToDictionary(
         f => f.Key, f => font_of(folder, f.Value)!);
      CompiledFont font = font_of(folder, style.text("font"))!;
      List<int> codes = integers(request.array("codes"));
      TypingRun run = TypingRun.of(BoxStyle.settings(style, folder), font, codes, request.text("keys")!, fonts,
                                   placeholders, (int)request.integer("most", 0), (int)request.integer("sound", 0));
      return new JsonObject
      {
         ["size"] = numbers([run.width, run.height]), ["frames"] = hashes(run.frames), ["waits"] = numbers(run.waits),
         ["presses"] = numbers(run.presses), ["done"] = (long?)run.done, ["drawn"] = (long)run.drawn,
         ["sounds"] = new JsonArray(run.sounds.Select(s => new JsonArray([(long)s.frame, s.name, (long)s.argument]))),
         ["text"] = run.ToString(), ["width"] = (long)TypingRun.line_width(font, codes),
         ["shown"] = new JsonArray(run.wait_frames.Select(
            f => digest(BoxPicture.draw(style, folder, run.width, run.height, run.frame_at(f))))),
      };
   }

   private static JsonObject run_menu(JsonObject request)
   {
      JsonObject style = request.child("style")!;
      string folder = request.text("folder")!;
      MenuRun run = MenuRun.of(style, font_of(folder, style.text("font"))!,
                               request.array("items")!.Select(i => (IReadOnlyList<int>)integers(i)).ToList(), folder);
      return new JsonObject
      {
         ["size"] = numbers([run.width, run.height]), ["frames"] = hashes(run.frames),
            ["cursors"] = numbers(run.cursors),
         ["scrolls"] = numbers(run.scrolls), ["text"] = run.ToString(),
         ["arrows"] = new JsonArray(run.arrows.Select(a =>
            new JsonArray([a.up, a.down, (long)a.up_shift, (long)a.down_shift]))),
         ["answer"] = run.answer is (int option, int frame) ? numbers([option, frame]) : null, ["style"] = run.style,
         ["shown"] = new JsonArray(Enumerable.Range(0, run.frames.Count).Where(f => f % DRAWN_FRAMES == 0).Select(
            f => digest(run.draw(f, folder)))),
      };
   }

   private static CompiledFont? font_of(string folder, string? key)
   {
      string? file = key switch
      {
         "font:UI" => "ui.font.json",
         "font:MENU" => "menu.font.json",
         "font:DEEP" => "deep.font.json",
         _ => null,
      };
      return file is null ? null : FontCompiler.compile(Path.Combine(folder, file), CodePage.DEFAULT);
   }

   private static JsonArray hashes(IEnumerable<byte[]> frames)
   {
      return new JsonArray(frames.Select(f => Convert.ToHexStringLower(MD5.HashData(f))));
   }
}
