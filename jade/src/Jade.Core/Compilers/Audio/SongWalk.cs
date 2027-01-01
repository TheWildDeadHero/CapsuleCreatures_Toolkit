namespace Jade.Core.Compilers.Audio;

/// <summary>A command a track plays.</summary>
/// <param name="tick">When.</param>
/// <param name="at">Where it stands in the song.</param>
/// <param name="command">Its byte.</param>
/// <param name="arguments">What follows it.</param>
public sealed record SongStep(long tick, int at, int command, IReadOnlyList<long> arguments);

/// <summary>What a track plays from its start to its end or its loop.</summary>
public sealed class SongWalk
{
   /// <summary>Ticks followed unless told otherwise.</summary>
   public const long TICK_LIMIT = 1 << 20;

   private const int CALL_DEPTH = 3;
   private const int EXTENDED_HOLD = 3;
   private const int EXTENDED_START = 4;
   private const int FIRST_FROM_VARIABLE = 3;
   private const int JUMP_KINDS = 6;
   private const int MOST_STEPS = 1 << 22;
   private const int TICK_THRESHOLD = 150;
   private const int START_TEMPO = 150;
   private const int TEMPO_FACTOR = 2;

   private readonly byte[] data;
   private readonly List<SongStep> found = [];
   private readonly Stack<int> calls = [];
   private readonly byte[] variables = new byte[SongFormat.VARIABLES];
   private int position;
   private int running;
   private int repeats;

   private SongWalk(byte[] data, int start)
   {
      this.data = data;
      position = start;
   }

   /// <summary>The commands, in the order they are played.</summary>
   public IReadOnlyList<SongStep> steps => found;

   /// <summary>When the track ends, or null.</summary>
   public long? end_tick { get; private set; }

   /// <summary>When it jumps back, or null.</summary>
   public long? loop_tick { get; private set; }

   /// <summary>Where it jumps back to, or null.</summary>
   public int? loop_to { get; private set; }

   /// <summary>Follows a track.</summary>
   /// <param name="data">The song.</param>
   /// <param name="start">Where the track starts.</param>
   /// <param name="limit">Ticks after which a track that neither ends nor loops is left.</param>
   /// <exception cref="ManifestError">The track leaves the song or repeats without waiting.</exception>
   public static SongWalk follow(byte[] data, int start, long limit = TICK_LIMIT)
   {
      SongWalk walk = new(data, start);
      long tick = 0;

      while (tick <= limit && walk.end_tick is null && walk.loop_tick is null)
      {
         tick += walk.step(tick);

         if (walk.found.Count > MOST_STEPS)
         {
            throw new ManifestError("a track repeats without waiting");
         }
      }

      return walk;
   }

   /// <summary>The frame on which a song ends, or null when a track loops.</summary>
   public static int? frames_to_end(IReadOnlyList<SongWalk> tracks)
   {
      if (tracks.Any(t => t.end_tick is null))
      {
         return null;
      }

      if (tracks.Count == 0)
      {
         return 1;
      }

      long end = tracks.Max(t => t.end_tick!.Value);
      (long tick, long tempo)[] changes =
      [
         .. tracks.SelectMany(t => t.steps).Where(s => s.command == SongFormat.TEMPO)
                  .Select(s => (s.tick, s.arguments[0])).OrderBy(c => c.tick),
      ];
      long rate = START_TEMPO;
      long counter = 0;
      long tick = 0;
      int next = 0;

      for (int frame = 1; ; frame++)
      {
         for (counter += rate; counter >= TICK_THRESHOLD; tick++)
         {
            counter -= TICK_THRESHOLD;

            for (; next < changes.Length && changes[next].tick <= tick; next++)
            {
               rate = changes[next].tempo * TEMPO_FACTOR;
            }

            if (tick >= end)
            {
               return frame;
            }
         }

         if (rate == 0)
         {
            return null;
         }
      }
   }

   private long step(long tick)
   {
      int at = position;
      int command = next();

      if (command < SongFormat.COMMAND_FIRST)
      {
         command = running != 0
            ? running : throw new ManifestError($"offset {at}: an argument without a running command");
         position = at;
      }
      else if (SongFormat.is_running(command))
      {
         running = command;
      }

      if (SongFormat.is_wait(command))
      {
         found.Add(new SongStep(tick, at, command, []));
         return SongFormat.LENGTHS[command - SongFormat.WAIT_FIRST];
      }

      List<long> arguments = read_arguments(command);
      found.Add(new SongStep(tick, at, command, arguments));
      play(command, arguments, at, tick);
      return 0;
   }

   private void play(int command, List<long> arguments, int at, long tick)
   {
      if (command is >= SongFormat.RESERVED_FIRST or SongFormat.END ||
          (command == SongFormat.CALL && calls.Count >= CALL_DEPTH))
      {
         end_tick = tick;
         return;
      }

      switch (command)
      {
         case SongFormat.JUMP when arguments[0] <= at:
            loop_tick = tick;
            loop_to = (int)arguments[0];
            break;

         case SongFormat.JUMP:
            position = (int)arguments[0];
            break;

         case SongFormat.CALL:
            calls.Push(position);
            position = (int)arguments[0];
            break;

         case SongFormat.RETURN when calls.Count > 0:
            position = calls.Pop();
            break;

         case SongFormat.REPEAT:
            repeats++;

            if (arguments[0] == 0 || repeats < arguments[0])
            {
               position = (int)arguments[1];
            }
            else
            {
               repeats = 0;
            }

            break;

         case SongFormat.VARIABLE:
            play_variable(arguments);
            break;
      }
   }

   private List<long> read_arguments(int command)
   {
      List<long> arguments = [];

      if (SongFormat.is_note(command) || command == SongFormat.NOTE_OFF)
      {
         int most = command == SongFormat.NOTE_OFF ? 1 : SongFormat.NOTE_ARGUMENTS;

         while (arguments.Count < most && position < data.Length && data[position] < SongFormat.COMMAND_FIRST)
         {
            arguments.Add(next());
         }

         return arguments;
      }

      if (command == SongFormat.VARIABLE)
      {
         arguments.AddRange([next(), next(), next()]);

         if (arguments[0] >= SongFormat.VARIABLE_FIRST_JUMP)
         {
            arguments.Add(number(SongFormat.TARGET_BYTES));
         }

         return arguments;
      }

      if (command == SongFormat.EXTENDED)
      {
         int code = next();
         int size = code switch
         {
            EXTENDED_HOLD => sizeof(ushort),
            EXTENDED_START => sizeof(uint),
            _ => 1,
         };
         return [code, number(size)];
      }

      if (SongFormat.name_of(command) is string name)
      {
         arguments.AddRange(SongFormat.COMMANDS[name].arguments.Select(a => number(SongFormat.bytes_of(a))));
      }

      return arguments;
   }

   private void play_variable(List<long> arguments)
   {
      int operation = (int)arguments[0];

      if (operation >= SongFormat.VARIABLE_OPERATIONS)
      {
         return;
      }

      bool is_jump = operation >= SongFormat.VARIABLE_FIRST_JUMP;
      bool from_variable = is_jump ? operation >= SongFormat.VARIABLE_FIRST_JUMP + JUMP_KINDS
         : operation >= FIRST_FROM_VARIABLE;
      long right = from_variable ? variable(arguments[2]) : arguments[2];
      long left = variable(arguments[1]);

      if (!is_jump)
      {
         long result = (operation % FIRST_FROM_VARIABLE) switch
         {
            0 => right,
            1 => left + right,
            _ => left - right,
         };

         if (arguments[1] < SongFormat.VARIABLES)
         {
            variables[arguments[1]] = (byte)result;
         }

         return;
      }

      bool is_taken = ((operation - SongFormat.VARIABLE_FIRST_JUMP) % JUMP_KINDS) switch
      {
         0 => left == right,
         1 => left != right,
         2 => left > right,
         3 => left >= right,
         4 => left <= right,
         _ => left < right,
      };
      position = is_taken ? (int)arguments[3] : position;
   }

   private long variable(long index) => index < SongFormat.VARIABLES ? variables[index] : 0;

   private int next()
   {
      return position < data.Length ? data[position++] : throw new ManifestError("a track runs past the song data");
   }

   private long number(int size)
   {
      long value = 0;

      for (int i = 0; i < size; i++)
      {
         value |= (long)next() << (i * 8);
      }

      return value;
   }
}
