using System.Buffers.Binary;
using System.Numerics;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Saves;

/// <summary>
/// The Game section of a test save: the bytes a game keeps in the save for itself, with their version. Changes work
/// inside <see cref="Document.edit"/>.
/// </summary>
internal static class GameBlock
{
   /// <summary>The section's name in a save, and the test save's key.</summary>
   public const string SECTION = "game";

   /// <summary>Highest version of a block.</summary>
   public const int MAX_VERSION = 0xFFFF;

   private const string VERSION = "version";
   private const string SIZE = "size";
   private const string BYTES = "bytes";
   private const int ROW_BYTES = 16;
   private const int HEAD_BYTES = 6;
   private const int SIZE_AT = 2;

   /// <summary>The block's settings, or null when the save has none.</summary>
   public static JsonObject? settings(Document save) => save.data.child(SECTION);

   /// <summary>The block's bytes in full, or null when the save has none.</summary>
   /// <exception cref="DocumentError">They are damaged.</exception>
   public static byte[]? bytes(Document save)
   {
      if (settings(save) is not JsonObject block)
      {
         return null;
      }

      byte[] given = parse(PythonValues.text_of(block.get(BYTES, "")));
      long size = block.integer(SIZE, 0);

      if (given.Length > size)
      {
         throw new DocumentError($"the game block holds {given.Length} bytes; its size is {size}");
      }

      if (size > Array.MaxLength)
      {
         throw new DocumentError($"a game block of {size} bytes is too large");
      }

      Array.Resize(ref given, (int)size);
      return given;
   }

   /// <summary>Reads hex digits, two per byte; spaces and line breaks do not count.</summary>
   /// <exception cref="DocumentError">There is something else.</exception>
   public static byte[] parse(string text)
   {
      try
      {
         return Convert.FromHexString(string.Concat(text.Where(c => !char.IsWhiteSpace(c))));
      }
      catch (FormatException)
      {
         throw new DocumentError("the game block's bytes are hex digits (two per byte)");
      }
   }

   /// <summary>Gives the save a block.</summary>
   /// <param name="save">The test save.</param>
   /// <param name="version">The game's version of its data.</param>
   /// <param name="size">Its bytes.</param>
   /// <param name="data">The first of them; the others are zeros.</param>
   public static void set(Document save, long version, long size, ReadOnlySpan<byte> data)
   {
      if (version is < 0 or > MAX_VERSION)
      {
         throw new DocumentError($"a game block's version is 0-{MAX_VERSION}");
      }

      if (size < 1)
      {
         throw new DocumentError("a game block has 1 byte or more (the game's game_block_bytes())");
      }

      if (data.Length > size)
      {
         throw new DocumentError($"{data.Length} bytes do not fit a {size}-byte block");
      }

      save.data[SECTION] = new JsonObject
      {
         [VERSION] = version, [SIZE] = size, [BYTES] = Convert.ToHexStringLower(data.TrimEnd((byte)0)),
      };
   }

   /// <summary>Changes some bytes of the block.</summary>
   public static void set_bytes(Document save, int offset, byte[] data)
   {
      byte[] block = sound(save) ?? throw new DocumentError("the test save has no game block (set one first)");

      if (offset < 0 || offset + data.Length > block.Length)
      {
         throw new DocumentError($"bytes {offset}-{offset + data.Length - 1} are past the {block.Length}-byte block");
      }

      data.CopyTo(block, offset);
      set(save, settings(save)!.integer(VERSION, 0), block.Length, block);
   }

   /// <summary>Takes the block away.</summary>
   public static void clear(Document save) => save.data.Remove(SECTION);

   /// <summary>What is wrong with the block, a line for each problem.</summary>
   public static List<string> check(Document save)
   {
      List<string> problems = [];

      if (settings(save) is not JsonObject block)
      {
         return problems;
      }

      if (block.get(VERSION) is not long and not BigInteger || block.integer(VERSION, -1) is < 0 or > MAX_VERSION)
      {
         problems.Add($"game: version {JsonText.repr(block.get(VERSION))} (0-{MAX_VERSION})");
      }

      if (block.get(SIZE) is not long size || size < 1)
      {
         problems.Add($"game: size {JsonText.repr(block.get(SIZE))} (1 or more bytes)");
         return problems;
      }

      try
      {
         bytes(save);
      }
      catch (DocumentError e)
      {
         problems.Add($"game: {e.Message}");
      }

      return problems;
   }

   /// <summary>Takes the block of a save the game wrote.</summary>
   /// <param name="save">The test save.</param>
   /// <param name="path">The save file.</param>
   public static void take(Document save, string path)
   {
      string name = Path.GetFileName(path);
      byte[] file;

      try
      {
         file = File.ReadAllBytes(path);
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         throw new DocumentError($"cannot read {path}: {FileProblems.reason(e, path)}");
      }

      SaveImage image = SaveImage.newest(file) ?? throw new DocumentError($"{name} holds no engine save image");

      if (image.sections.GetValueOrDefault(SECTION) is not { Length: >= HEAD_BYTES } section)
      {
         throw new DocumentError($"{name}'s newest copy has no Game section");
      }

      uint size = BinaryPrimitives.ReadUInt32LittleEndian(section.AsSpan(SIZE_AT));
      ReadOnlySpan<byte> block = section.AsSpan(HEAD_BYTES);
      set(save, BinaryPrimitives.ReadUInt16LittleEndian(section), size, block[..(int)Math.Min(size, block.Length)]);
   }

   /// <summary>A save image with the test save's block as its Game section.</summary>
   /// <exception cref="DocumentError">The image or the block is damaged.</exception>
   public static byte[] with_block(byte[] image, Document save)
   {
      if (sound(save) is not byte[] block)
      {
         return image;
      }

      SaveImage read = SaveImage.read(image) ??
                       throw new DocumentError("the engine's save image could not be read back");
      byte[] section = new byte[HEAD_BYTES + block.Length];
      BinaryPrimitives.WriteUInt16LittleEndian(section, (ushort)settings(save)!.integer(VERSION, 0));
      BinaryPrimitives.WriteUInt32LittleEndian(section.AsSpan(SIZE_AT), (uint)block.Length);
      block.CopyTo(section, HEAD_BYTES);
      Dictionary<string, byte[]> sections = new(read.sections) { [SECTION] = section };
      return (read with { sections = sections }).bytes();
   }

   /// <summary>The block's bytes, refused when anything is wrong with the block.</summary>
   private static byte[]? sound(Document save)
   {
      byte[]? block = bytes(save);
      return check(save) is [string problem, ..] ? throw new DocumentError(problem) : block;
   }

   /// <summary>The bytes as rows of hex digits.</summary>
   public static List<string> hex_rows(Document save)
   {
      return (bytes(save) ?? []).Chunk(ROW_BYTES)
                                .Select(row => string.Join(' ', row.Select(b => b.ToString("x2")))).ToList();
   }

   /// <summary>The block in a line, or null when the save has none.</summary>
   public static string? describe(Document save)
   {
      if (settings(save) is not JsonObject block)
      {
         return null;
      }

      try
      {
         byte[] all = bytes(save)!;
         return $"game block: version {PythonValues.text_of(block.get(VERSION))}, {all.Length} bytes " +
                $"({all.AsSpan().TrimEnd((byte)0).Length} up to the last non-zero byte)";
      }
      catch (DocumentError e)
      {
         return $"game block: {e.Message}";
      }
   }
}
