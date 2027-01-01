namespace Jade.Core.Compilers.Effects;

/// <summary>What follows an instruction's number in the code.</summary>
internal enum OperandKind
{
   I8, I16, I32, Local, Offset, Set, Subject, Program, Ref, Argument, Kind, Id, Role, Element, Count, Flags, Text, Mode,
}

/// <summary>An instruction of the effect machine.</summary>
/// <param name="name">Its name.</param>
/// <param name="operands">What follows its number.</param>
/// <param name="pops">What it takes from the stack.</param>
/// <param name="pushes">What it puts on the stack.</param>
internal sealed record EffectOp(string name, IReadOnlyList<OperandKind> operands, int pops, int pushes);

/// <summary>The instructions, by number.</summary>
internal static class EffectOps
{
   /// <summary>Every instruction.</summary>
   public static readonly IReadOnlyList<EffectOp> OPS = read(
      """
      End 0 0|Push8 0 1 I8|Push16 0 1 I16|Push32 0 1 I32|Dup 1 2|Drop 1 0|Swap 2 2|Load 0 1 Local|Store 1 0 Local|
      Add 2 1|Sub 2 1|Mul 2 1|Div 2 1|Mod 2 1|Neg 1 1|Abs 1 1|Min 2 1|Max 2 1|Clamp 3 1|MulQ8 2 1|Shl 2 1|Shr 2 1|
      Pick 1 1 Count|Eq 2 1|Ne 2 1|Lt 2 1|Le 2 1|Gt 2 1|Ge 2 1|Not 1 1|Jmp 0 0 Offset|Jz 1 0 Offset|Jnz 1 0 Offset|
      Loop 0 0 Local Offset|ForEach 0 0 Set Subject Local Offset|Next 0 0 Local Offset|Call 0 0 Program|Ret 0 0|
      Yield 0 0|Stop 0 0|Fail 0 0|Get 0 1 Ref Subject Argument|Has 0 1 Kind Subject Id|Subj 0 1 Subject|
      RoleGet 0 1 Subject Role Element|Set 1 0 Ref Subject Argument|RoleSet 1 0 Subject Role Element|Rand 1 1|
      Between 2 1|Chance 2 1|Damage 0 1|DamageHp 1 1 Subject Flags|SelfHit 1 0 Subject|Heal 1 0 Subject|
      Inflict 0 1 Subject Id Flags|Cure 0 0 Subject Flags|Stage 1 1 Subject Id|VolOn 1 0 Subject Id|
      VolOff 0 0 Subject Id|SideOn 1 0 Subject Id Flags|SideOff 0 0 Subject Id|FieldOn 1 0 Id|FieldOff 0 0 Id|
      Weather 1 0 Id|Switch 1 0 Subject Mode|Lock 0 0 Subject Flags|Unlock 0 0 Subject|UseMove 1 0 Subject|
      SetTarget 1 0|Credit 1 0|ConsumeItem 0 0 Subject|SetItem 1 0 Subject|SetPassive 1 0 Subject|
      SetTypes 0 0 Subject Count|Modify 1 0 Mode|Immune 1 0|Block 0 0 Text|Text 0 0 Text|Say 0 0 Id|Announce 0 0|
      Cue 0 0 Id|Ask 0 1 Kind Subject|SayAt 1 0 Id Subject Subject|Restore 1 1 Subject Id Flags|
      Raise 1 1 Subject Id Flags|Odds 4 1|ResetStages 0 1 Subject|Delay 2 1 Subject|Reward 1 0|EndBattle 0 0|
      Teach 1 1 Subject|CallMove 1 0 Subject Id|DelayHit 1 1 Subject Id|Absorb 0 0|Recruit 1 1 Subject|
      Form 0 1 Subject Id|Transform 0 1 Subject|Train 1 1 Subject Id|Encounter 3 0 Mode Id|FieldEffect 1 1 Id|
      Inherit 2 1 Subject Role Mode|RecruitRate 2 1 Subject|TransformsWith 1 1 Subject|KeepItem 0 0
      """);

   /// <summary>The instructions after which the next one never runs.</summary>
   public static readonly IReadOnlySet<string> TERMINAL =
      new HashSet<string> { "End", "Ret", "Stop", "Fail", "Immune", "Block" };

   private const int WIDE = 4;
   private const int HALF = 2;
   private const int FIRST_OPERAND = 3;
   private static readonly Dictionary<string, int> numbers =
      OPS.Index().ToDictionary(op => op.Item.name, op => op.Index);

   /// <summary>An instruction's number.</summary>
   public static int number(string name) => numbers[name];

   /// <summary>The bytes of an operand.</summary>
   public static int size_of(OperandKind kind)
   {
      return kind switch
      {
         OperandKind.I32 => WIDE,
         OperandKind.I16 or OperandKind.Offset or OperandKind.Program or OperandKind.Text => HALF,
         _ => 1,
      };
   }

   /// <summary>The instructions of some code: where each is, which it is, and its operands.</summary>
   public static List<(int at, EffectOp op, List<int> values)> instructions(IReadOnlyList<byte> code)
   {
      List<(int, EffectOp, List<int>)> found = [];
      int at = 0;

      while (at < code.Count)
      {
         int start = at;
         EffectOp op = OPS[code[at++]];
         List<int> values = [];

         foreach (OperandKind kind in op.operands)
         {
            values.Add(read_value(code, at, kind));
            at += size_of(kind);
         }

         found.Add((start, op, values));
      }

      return found;
   }

   private static int read_value(IReadOnlyList<byte> code, int at, OperandKind kind)
   {
      int value = 0;

      for (int i = size_of(kind) - 1; i >= 0; i--)
      {
         value = (value << 8) | code[at + i];
      }

      return kind switch { OperandKind.I8 => (sbyte)value, OperandKind.I16 => (short)value, _ => value };
   }

   private static List<EffectOp> read(string table)
   {
      return table.Split('|', StringSplitOptions.TrimEntries).Select(entry =>
      {
         string[] words = entry.Split(' ');
         return new EffectOp(words[0], words[FIRST_OPERAND..].Select(Enum.Parse<OperandKind>).ToList(),
                             int.Parse(words[1]), int.Parse(words[HALF]));
      }).ToList();
   }
}
