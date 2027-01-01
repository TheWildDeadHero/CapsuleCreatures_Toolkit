using System.Buffers.Binary;
using System.Numerics;

namespace Jade.Core.Compilers.Scripts;

/// <summary>Writes the code of one script: opcodes, operands, and branches to labels placed later.</summary>
/// <param name="vm">The script machine's table.</param>
/// <param name="emitted">Told of each opcode.</param>
internal sealed class ScriptEmitter(ScriptVmTable vm, Action<string> emitted)
{
   private readonly List<byte> bytes = [];
   private int serial;

   /// <summary>Where each label stands.</summary>
   public Dictionary<string, int> labels { get; } = [];

   /// <summary>The branches: where each target is written, its label and the statement.</summary>
   public List<(int position, string label, ScriptNode? node)> branches { get; } = [];

   /// <summary>The branches of `goto`: they may name another script.</summary>
   public HashSet<int> jumps { get; } = [];

   /// <summary>The code's length.</summary>
   public int length => bytes.Count;

   /// <summary>The code.</summary>
   public byte[] code() => bytes.ToArray();

   /// <summary>A label no source can name.</summary>
   public string new_label() => $".L{++serial}";

   /// <summary>Puts a label here.</summary>
   public void place(string label) => labels[label] = bytes.Count;

   /// <summary>Writes an opcode.</summary>
   public void op(string name)
   {
      bytes.Add(vm.op(name));
      emitted(name);
   }

   /// <summary>Changes an opcode written before.</summary>
   public void replace_op(int position, string name)
   {
      emitted(name);
      bytes[position] = vm.op(name);
   }

   /// <summary>Writes a byte.</summary>
   public void u8(BigInteger value) => bytes.Add((byte)(value & byte.MaxValue));

   /// <summary>Writes two bytes.</summary>
   public void u16(BigInteger value)
   {
      u8(value);
      u8(value >> 8);
   }

   /// <summary>Writes four bytes.</summary>
   public void u32(BigInteger value)
   {
      u16(value);
      u16(value >> 16);
   }

   /// <summary>Writes bytes.</summary>
   public void add(IEnumerable<byte> values) => bytes.AddRange(values);

   /// <summary>Writes a branch's target, filled in when the script is done.</summary>
   public void target(string label, ScriptNode? node = null)
   {
      branches.Add((bytes.Count, label, node));
      u16(0);
   }

   /// <summary>Fills in a target.</summary>
   public void patch(int position, int value)
   {
      BinaryPrimitives.WriteUInt16LittleEndian(
         System.Runtime.InteropServices.CollectionsMarshal.AsSpan(bytes)[position..], unchecked((ushort)value));
   }
}
