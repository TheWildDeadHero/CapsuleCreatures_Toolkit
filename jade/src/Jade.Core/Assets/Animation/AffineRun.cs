using Jade.Core.Compilers;
using Jade.Core.Documents;

namespace Jade.Core.Assets.Animation;

/// <summary>An affine animation after one step.</summary>
/// <param name="number">The step, from 1.</param>
/// <param name="command">The command's place.</param>
/// <param name="delay">Frames of it left.</param>
/// <param name="loop">Repeats left.</param>
/// <param name="x_scale">The x scale, in 256ths.</param>
/// <param name="y_scale">The y scale, in 256ths.</param>
/// <param name="rotation">The angle, 65536 a turn.</param>
/// <param name="matrix">What the sprite is drawn with.</param>
/// <param name="is_ended">Whether it has ended.</param>
/// <param name="problem">What went wrong, or "".</param>
public sealed record AffineStep(int number, int command, int delay, int loop, int x_scale, int y_scale, int rotation,
                                AffineMatrix matrix, bool is_ended, string problem);

/// <summary>Runs an affine animation step by step, as the engine does.</summary>
public sealed class AffineRun
{
   /// <summary>Steps shown when nothing is said.</summary>
   public const int DEFAULT_STEPS = 120;

   private const int MAX_CHAIN = 256;

   private readonly IReadOnlyList<AffineCommand> commands;
   private int place;
   private int delay;
   private int loop;
   private int x_scale = AffineMath.SCALE_ONE;
   private int y_scale = AffineMath.SCALE_ONE;
   private int rotation;
   private bool is_ended;
   private bool is_beginning = true;
   private string problem = "";

   private AffineRun(IReadOnlyList<AffineCommand> commands)
   {
      this.commands = commands;
   }

   /// <summary>A command the animation doesn't have, or a loop that never ends.</summary>
   private sealed class Stuck(string message) : Exception(message);

   /// <summary>Runs an animation.</summary>
   /// <exception cref="DocumentError">It has no commands.</exception>
   public static List<AffineStep> of(IReadOnlyList<AffineCommand> commands, int steps = DEFAULT_STEPS)
   {
      if (commands.Count == 0)
      {
         throw new DocumentError("the animation has no commands");
      }

      AffineRun run = new(commands);
      return Enumerable.Range(1, steps).Select(run.step).ToList();
   }

   private AffineStep step(int number)
   {
      if (problem.Length == 0)
      {
         try
         {
            if (is_beginning)
            {
               begin();
            }
            else
            {
               go_on(1);
            }
         }
         catch (Stuck e)
         {
            problem = e.Message;
         }
      }

      return new AffineStep(number, place, delay, loop, x_scale, y_scale, rotation,
                            AffineMath.matrix(AffineMath.inverse(x_scale), AffineMath.inverse(y_scale), rotation),
                            is_ended, problem);
   }

   private AffineCommand at(int index)
   {
      byte wrapped = (byte)index;
      return wrapped < commands.Count ? commands[wrapped]
         : throw new Stuck($"command {wrapped} is past the animation's {commands.Count} commands");
   }

   private void begin()
   {
      if (at(0).a == AffineCommand.END)
      {
         return;
      }

      (place, delay, loop, is_beginning, is_ended) = (0, 0, 0, false, false);
      delay = apply(at(place));
   }

   private void go_on(int chain)
   {
      if (chain > MAX_CHAIN)
      {
         throw new Stuck("the loop never reaches a frame (the engine would not return from this step)");
      }

      if (delay != 0)
      {
         delay--;
         change(at(place));
         return;
      }

      place = (byte)(place + 1);
      AffineCommand command = at(place);

      switch (command.a)
      {
         case AffineCommand.LOOP:
            loop = loop != 0 ? loop - 1 : (byte)command.b;
            walk_to_loop_top();
            go_on(chain + 1);
            break;

         case AffineCommand.JUMP:
            place = (byte)command.b;
            delay = apply(at(place));
            break;

         case AffineCommand.END:
            is_ended = true;
            place = (byte)(place - 1);
            break;

         default:
            delay = apply(command);
            break;
      }
   }

   private void walk_to_loop_top()
   {
      if (loop == 0)
      {
         return;
      }

      place = (byte)(place - 1);

      while (place != 0 && at(place - 1).a != AffineCommand.LOOP)
      {
         place = (byte)(place - 1);
      }

      // One before: the next step lands on the command after the marker.
      place = (byte)(place - 1);
   }

   private void change(AffineCommand command)
   {
      // A turn is a whole step of the angle's top byte.
      x_scale = (short)(x_scale + command.a);
      y_scale = (short)(y_scale + command.b);
      rotation = (rotation + (command.c << AffineMath.ROTATION_SHIFT)) & (AffineMath.WORD_VALUES - 1) & ~byte.MaxValue;
   }

   private int apply(AffineCommand command)
   {
      if (command.d != 0)
      {
         change(command);
         return command.d - 1;
      }

      (x_scale, y_scale) = ((short)command.a, (short)command.b);
      rotation = (command.c << AffineMath.ROTATION_SHIFT) & (AffineMath.WORD_VALUES - 1);
      return 0;
   }
}
