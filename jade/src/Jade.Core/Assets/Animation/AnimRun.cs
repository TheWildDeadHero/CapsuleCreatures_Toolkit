using Jade.Core.Compilers;
using Jade.Core.Compilers.Animation;

namespace Jade.Core.Assets.Animation;

/// <summary>Something a script made.</summary>
/// <param name="lane">Its lane.</param>
/// <param name="name">Its symbol.</param>
/// <param name="made">The frame it was made on.</param>
/// <param name="finished">The frame it is gone on, or null when the run ended before.</param>
/// <param name="address">The command that made it.</param>
public sealed record AnimVisual(string lane, string name, int made, int? finished, int address);

/// <summary>A command that ran.</summary>
/// <param name="frame">When.</param>
/// <param name="lane">Its lane.</param>
/// <param name="address">Where it stands.</param>
/// <param name="name">Its name.</param>
/// <param name="text">Its operands.</param>
/// <param name="note">What it did.</param>
public sealed record AnimEvent(int frame, string lane, int address, string name, string text, string note);

/// <summary>The player at the end of a frame.</summary>
/// <param name="frame">The frame.</param>
/// <param name="pc">The next command's address.</param>
/// <param name="is_waiting">Whether a delay is running.</param>
/// <param name="frames_to_wait">Frames of it left (-1: as if one).</param>
/// <param name="is_active">Whether the script runs.</param>
/// <param name="args">The arguments.</param>
/// <param name="stack">The addresses calls return to.</param>
/// <param name="visuals">Visuals alive.</param>
/// <param name="sounds">Sound tasks alive.</param>
/// <param name="ran">The commands that ran on this frame.</param>
/// <param name="error">Why it stopped, or "".</param>
public sealed record AnimState(int frame, int pc, bool is_waiting, int frames_to_wait, bool is_active,
                               IReadOnlyList<int> args, IReadOnlyList<int> stack, int visuals, int sounds,
                               IReadOnlyList<int> ran, string error);

/// <summary>What a run needs to know about the game.</summary>
public sealed record AnimRunOptions
{
   /// <summary>Frames run when nothing is said.</summary>
   public const int DEFAULT_FRAMES = 600;

   /// <summary>How long visuals live, by symbol.</summary>
   public IReadOnlyDictionary<string, AnimLifetime> lifetimes { get; init; } = new Dictionary<string, AnimLifetime>();

   /// <summary>How long the others live.</summary>
   public AnimLifetime default_lifetime { get; init; } = new();

   /// <summary>Frames a sound plays.</summary>
   public int sound_frames { get; init; }

   /// <summary>Frames run at most.</summary>
   public int most_frames { get; init; } = DEFAULT_FRAMES;
}

/// <summary>Runs an animation script frame by frame, as the engine's player does.</summary>
public sealed class AnimRun
{
   private const int CALL_DEPTH = 4;
   private const int COMMANDS_PER_FRAME = 1024;
   private const int WAIT_AS_ONE = -1;
   private const int LAYERS = 4;
   private const int BLEND_MODES = 4;
   private const int DELAY_EXTRA_FRAMES = 2;
   private const string BAD_OPERAND = "bad operand";
   private const string TOO_DEEP = "call depth";

   private readonly AnimBank bank;
   private readonly AnimRunOptions options;
   private readonly Dictionary<int, AnimCommand> decoded = [];
   private readonly int[] args = new int[AnimBank.MAX_ARGUMENTS];
   private readonly List<int> stack = [];
   private readonly List<AnimState> made_states = [];
   private readonly List<AnimEvent> made_events = [];
   private readonly List<AnimVisual> made_visuals = [];
   private List<int> ran = [];
   private int frame;
   private int pc;
   private bool is_waiting;
   private int frames_to_wait;
   private bool is_active;
   private string error = "";
   private int visual_count;
   private int sound_count;
   private int busy_until;

   private AnimRun(AnimBank bank, int script, AnimRunOptions options)
   {
      (this.bank, this.options) = (bank, options);

      if (script >= 0 && script < bank.scripts.Count)
      {
         (pc, is_active) = (bank.scripts[script].address, true);
      }
      else
      {
         error = "bad script";
      }

      made_states.Add(state());
   }

   /// <summary>The player at each frame; the first is before the script starts.</summary>
   public IReadOnlyList<AnimState> states => made_states;

   /// <summary>Every command that ran.</summary>
   public IReadOnlyList<AnimEvent> events => made_events;

   /// <summary>Everything the script made.</summary>
   public IReadOnlyList<AnimVisual> visuals => made_visuals;

   /// <summary>Runs a script to its end or the frame limit.</summary>
   public static AnimRun of(AnimBank bank, int script, AnimRunOptions? options = null)
   {
      AnimRun run = new(bank, script, options ?? new AnimRunOptions());

      while (run.is_active && run.frame < run.options.most_frames)
      {
         run.step();
      }

      if (run.is_active)
      {
         run.made_states[^1] = run.made_states[^1] with { error = "still running at the frame limit" };
      }

      for (int i = 0; i < run.made_visuals.Count; i++)
      {
         if (run.made_visuals[i].finished > run.frame)
         {
            run.made_visuals[i] = run.made_visuals[i] with { finished = null };
         }
      }

      return run;
   }

   /// <summary>What is alive at the end of a frame.</summary>
   public IEnumerable<AnimVisual> alive_at(int frame)
   {
      return visuals.Where(v => v.made <= frame && (v.finished is null || v.finished > frame));
   }

   private void step()
   {
      frame++;
      ran = [];

      if (is_waiting)
      {
         // The frame the count is used up only leaves the wait; commands run again the next frame.
         is_waiting = frames_to_wait > 0;
         frames_to_wait = is_waiting ? frames_to_wait - 1 : 0;
      }
      else
      {
         run_commands();
      }

      foreach (AnimVisual gone in made_visuals.Where(visual => visual.finished == frame))
      {
         _ = gone.lane == "sound" ? sound_count = Math.Max(0, sound_count - 1)
            : visual_count = Math.Max(0, visual_count - 1);
      }

      made_states.Add(state());
   }

   private void run_commands()
   {
      int count = 0;

      do
      {
         if (++count > COMMANDS_PER_FRAME)
         {
            fail("runaway", pc);
            return;
         }

         if (decode(pc) is AnimCommand command)
         {
            ran.Add(command.address);
            run(command);
         }
      }
      while (frames_to_wait == 0 && is_active);
   }

   private AnimCommand? decode(int address)
   {
      if (decoded.TryGetValue(address, out AnimCommand? known))
      {
         return known;
      }

      if (address >= 0 && address < bank.code.Length && bank.command_of(bank.code[address]) is null)
      {
         fail("bad opcode", address);
         return null;
      }

      try
      {
         return decoded[address] = bank.decode(address);
      }
      catch (ManifestError)
      {
         fail(BAD_OPERAND, address);
         return null;
      }
   }

   private void run(AnimCommand command)
   {
      if (command.op >= AnimBank.FIRST_GAME_OPCODE)
      {
         pc = command.address + command.size;
         note(command, "game", "the game's command: its behaviour is the game's");
         return;
      }

      switch (command.name)
      {
         case "end":
            end(command);
            break;

         case "wait_visual":
            wait(command, "control", visual_count > 0, $"waits ({visual_count} visual)");
            break;

         case "wait_sound":
            wait(command, "sound", sound_count > 0 || frame < busy_until, "waits for the sound");
            break;

         case "return":
            go_back(command);
            break;

         default:
            pc = command.address + command.size;
            run_next(command);
            break;
      }
   }

   /// <summary>Runs a command that goes on with the next one first.</summary>
   private void run_next(AnimCommand command)
   {
      long value(int place) => command.operands[place].value;

      switch (command.name)
      {
         case "delay":
            int frames = (int)value(0);
            is_waiting = true;
            frames_to_wait = frames != 0 ? frames : WAIT_AS_ONE;
            note(command, "control", $"the next command runs {frames + DELAY_EXTRA_FRAMES} frames later");
            break;

         case "load_gfx":
            is_waiting = true;
            frames_to_wait = 1;
            note(command, "bg", "the next command runs 3 frames later");
            break;

         case "jump":
            go_to(command, value(0), "jumps");
            break;

         case "call":
            call(command, value(0));
            break;

         case "set_arg" or "jump_if_arg_eq" when value(0) >= AnimBank.MAX_ARGUMENTS:
         case "set_blend" when value(0) >= BLEND_MODES:
         case "bg_show" or "bg_scroll" when value(0) >= LAYERS:
            refuse(command, AnimScripts.lane_of(command), BAD_OPERAND);
            break;

         case "set_arg":
            args[value(0)] = (int)value(1);
            note(command, "control");
            break;

         case "jump_if_arg_eq" when args[value(0)] == value(1):
            go_to(command, command.operands[^1].value, "jumps");
            break;

         case "jump_if_arg_eq":
            note(command, "control", "goes on");
            break;

         case "create_sprite" or "create_task" or "create_sound_task":
            make(command);
            break;

         case "play_se":
            busy_until = options.sound_frames != 0 ? frame + options.sound_frames : busy_until;
            note(command, "sound");
            break;

         default:
            note(command, AnimScripts.lane_of(command));
            break;
      }
   }

   private void end(AnimCommand command)
   {
      if (visual_count > 0 || sound_count > 0)
      {
         frames_to_wait = 1;
         note(command, "control", "waits for the visuals and sound tasks");
         return;
      }

      pc = command.address + command.size;
      is_active = false;
      note(command, "control", "the script ends");
   }

   private void wait(AnimCommand command, string lane, bool goes_on, string text)
   {
      if (goes_on)
      {
         frames_to_wait = 1;
         note(command, lane, text);
         return;
      }

      pc = command.address + command.size;
      frames_to_wait = 0;
      note(command, lane);
   }

   private void call(AnimCommand command, long address)
   {
      if (stack.Count >= CALL_DEPTH)
      {
         refuse(command, "control", TOO_DEEP);
         return;
      }

      stack.Add(pc);
      go_to(command, address, "calls");
   }

   private void go_back(AnimCommand command)
   {
      if (stack.Count == 0)
      {
         fail(TOO_DEEP, command.address);
         note(command, "control", "return without a call");
         return;
      }

      pc = stack[^1];
      stack.RemoveAt(stack.Count - 1);
      note(command, "control", "returns");
   }

   private void go_to(AnimCommand command, long address, string verb)
   {
      if (address >= bank.code.Length)
      {
         refuse(command, "control", BAD_OPERAND);
         return;
      }

      pc = (int)address;
      note(command, "control", $"{verb} to {AnimScripts.address_text(address)}");
   }

   private void make(AnimCommand command)
   {
      string lane = AnimScripts.lane_of(command);
      int kind = AnimBank.kind_of(command.signature[0]);
      long place = command.operands[0].value;

      if (place >= bank.symbols.Count || bank.symbols[(int)place].kind != kind)
      {
         refuse(command, lane, BAD_OPERAND);
         return;
      }

      // Arguments past the list's end keep their values.
      IReadOnlyList<int> given = command.operands[^1].list!;

      for (int i = 0; i < given.Count; i++)
      {
         args[i] = given[i];
      }

      string name = bank.symbols[(int)place].name;
      int life = options.lifetimes.GetValueOrDefault(name, options.default_lifetime).frames_for(args);
      made_visuals.Add(new AnimVisual(lane, name, frame, frame + life, command.address));
      _ = lane == "sound" ? sound_count++ : visual_count++;
      note(command, lane, $"lives {life} frames");
   }

   private void refuse(AnimCommand command, string lane, string why)
   {
      fail(why, command.address);
      note(command, lane, why);
   }

   private void fail(string why, int address) => (error, is_active, pc) = (why, false, address);

   private void note(AnimCommand command, string lane, string text = "")
   {
      made_events.Add(new AnimEvent(frame, lane, command.address, command.name, AnimScripts.text_of(bank, command),
                                    text));
   }

   private AnimState state()
   {
      return new AnimState(frame, pc, is_waiting, frames_to_wait, is_active, [.. args], [.. stack], visual_count,
                           sound_count, ran, error);
   }
}
