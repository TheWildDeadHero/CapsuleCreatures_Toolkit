using Jade.Core.Assets.Animation;
using Jade.Core.Compilers.Animation;
using Jade.Core.Json;

namespace Jade.Cli.Probes;

/// <summary>Animation scripts, affine animations and scanline effects (the engine's tools/anim_bank.py and the Python
/// editor's core/anim_*.py).</summary>
internal static class AnimationProbes
{
   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table)
   {
      table.add("anim.assemble", request =>
      {
         Dictionary<string, int> counts = [];
         byte[] bank = AnimAssembler.assemble(request.text("text")!, request.text("folder")!,
                                              request.get("indexed") is true, counts);
         JsonObject usage = [];

         foreach ((string name, int count) in counts)
         {
            usage[name] = (long)count;
         }

         return new JsonObject { ["bank"] = Convert.ToHexStringLower(bank), ["usage"] = usage };
      });
      table.add("anim.read", request =>
      {
         AnimBank bank = AnimBank.read(Convert.FromHexString(request.text("bank")!));
         return new JsonObject
         {
            ["problems"] = new JsonArray(bank.problems()), ["text"] = AnimAssembler.disassemble(bank),
         };
      });
      table.add("anim.run", run);
      table.add("anim.affine", affine);
      table.add("anim.scanline", scanline);
      table.add("anim.scenes", _ => new JsonArray(SceneViewer.scenes().Select(
         s => new JsonArray([(long)s.index, s.name, (long)s.first, (long)s.frames]))));
   }

   private static JsonObject run(JsonObject request)
   {
      AnimBank bank = AnimBank.read(Convert.FromHexString(request.text("bank")!));
      JsonObject lives = request.child("lifetimes")!;
      AnimRun run = AnimRun.of(bank, (int)request.integer("script", 0), new AnimRunOptions
      {
         lifetimes = lives.ToDictionary(e => e.Key, e => lifetime((JsonArray)e.Value!)),
         default_lifetime = lifetime(request.array("default")!), sound_frames = (int)request.integer("sound", 0),
         most_frames = (int)request.integer("frames", 0),
      });
      return new JsonObject
      {
         ["states"] = new JsonArray(run.states.Select(s => new JsonArray(
         [
            (long)s.frame, (long)s.pc, s.is_waiting, (long)s.frames_to_wait, s.is_active, EditRun.numbers(s.args),
            EditRun.numbers(s.stack), (long)s.visuals, (long)s.sounds, EditRun.numbers(s.ran), s.error,
         ]))),
         ["events"] = new JsonArray(run.events.Select(e => new JsonArray(
            [(long)e.frame, e.lane, (long)e.address, e.name, e.text, e.note]))),
         ["visuals"] = new JsonArray(run.visuals.Select(v => new JsonArray(
            [v.lane, v.name, (long)v.made, (long?)v.finished, (long)v.address]))),
         ["alive"] = new JsonArray(run.states.Select(s => (object?)(long)run.alive_at(s.frame).Count())),
      };
   }

   private static AnimLifetime lifetime(JsonArray given)
   {
      return new AnimLifetime((int)(long)given[0]!, (int?)(long?)given[1], (int)(long)given[^1]!);
   }

   private static JsonObject affine(JsonObject request)
   {
      JsonObject data = request.child("data")!;
      JsonObject made = new() { ["problems"] = new JsonArray(AffineAnimations.check(data)) };

      if (((JsonArray)made["problems"]!).Count > 0)
      {
         return made;
      }

      made["source"] = AffineAnimations.export(data, request.text("source")!);
      made["steps"] = new JsonArray(data.array("anims")!.objects().Select(animation => new JsonArray(
         AffineRun.of(animation.array("cmds")!.Select(AffineAnimations.compile).ToList()).Select(s => new JsonArray(
         [
            (long)s.number, (long)s.command, (long)s.delay, (long)s.loop, (long)s.x_scale, (long)s.y_scale,
            (long)s.rotation, (long)s.matrix.pa, (long)s.matrix.pb, (long)s.matrix.pc, (long)s.matrix.pd, s.is_ended,
            s.problem,
         ])))));

      if (data.array("anims")!.Count == 0)
      {
         return made;
      }

      AffineMatrix matrix = AffineRun.of(data.array("anims")!.objects().First().array("cmds")!
                                             .Select(AffineAnimations.compile).ToList())[^1].matrix;
      made["pictures"] = new JsonArray(AffinePicture.SHAPES.SelectMany(shape => new[] { true, false }.Select(
         is_double => (object?)EditRun.digest(AffinePicture.draw(matrix, shape, is_double)))));
      return made;
   }

   private static JsonObject scanline(JsonObject request)
   {
      JsonObject given = request.child("effect")!;
      int number(string key) => (int)given.integer(key, 0);
      ScanlineEffect effect = new()
      {
         register = given.text("register")!, source = given.text("source")!, start_line = number("start_line"),
         end_line = number("end_line"), frequency = number("frequency"), amplitude = number("amplitude"),
         delay = number("delay"), start = number("base"), period = number("period"), speed = number("speed"),
         radius = number("radius"), growth = number("growth"),
      };
      JsonObject made = new() { ["problems"] = new JsonArray(effect.problems()) };

      if (((JsonArray)made["problems"]!).Count == 0)
      {
         List<int[]> tables = effect.tables((int)request.integer("frames", 1));
         made["tables"] = new JsonArray(tables.Select(EditRun.numbers));
         made["picture"] = EditRun.digest(ScanlineEffect.draw(effect.register, tables[^1]));
      }

      return made;
   }
}
