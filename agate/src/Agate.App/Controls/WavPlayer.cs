using System.Buffers.Binary;
using System.Runtime.InteropServices;
using Agate.App.Native;

namespace Agate.App.Controls;

/// <summary>
/// Plays WAV files, one at a time, straight on the sound device. ReactOS's own PlaySound ends the program after a few
/// sounds, and nowhere says that there is no device.
/// </summary>
internal sealed unsafe class WavPlayer
{
   private const int FORM_BYTES = 12;
   private const int CHUNK_BYTES = 8;
   private const int NAME_BYTES = 4;

   private nint device;
   private WaveBlock* block;

   /// <summary>Plays a file from its start, in place of what still plays.</summary>
   /// <exception cref="IOException">When it can't be played; the message says why.</exception>
   public void play(string path)
   {
      stop();
      byte[] file = File.ReadAllBytes(path);
      ReadOnlySpan<byte> written_format = chunk(file, "fmt "u8);
      ReadOnlySpan<byte> samples = chunk(file, "data"u8);

      if (samples.IsEmpty)
      {
         return;
      }

      WaveFormat format = default;
      written_format[..Math.Min(written_format.Length, sizeof(WaveFormat))].CopyTo(
         MemoryMarshal.AsBytes(new Span<WaveFormat>(ref format)));
      format.extra_bytes = 0;

      if (Win32.waveOutOpen(out device, SoundCode.ANY_DEVICE, &format, 0, 0, 0) != 0)
      {
         device = 0;
         throw new IOException("no sound device takes it");
      }

      // The device reads both while it plays, so they stay where they are until it stopped.
      block = (WaveBlock*)NativeMemory.AllocZeroed((nuint)(sizeof(WaveBlock) + samples.Length));
      block->data = (nint)(block + 1);
      block->length = (uint)samples.Length;
      samples.CopyTo(new Span<byte>(block + 1, samples.Length));

      if (Win32.waveOutPrepareHeader(device, block, (uint)sizeof(WaveBlock)) != 0 ||
          Win32.waveOutWrite(device, block, (uint)sizeof(WaveBlock)) != 0)
      {
         stop();
         throw new IOException("the sound device refuses it");
      }
   }

   /// <summary>Stops what plays, if anything does.</summary>
   public void stop()
   {
      if (device == 0)
      {
         return;
      }

      _ = Win32.waveOutReset(device);
      bool is_given_back = Win32.waveOutUnprepareHeader(device, block, (uint)sizeof(WaveBlock)) == 0;
      bool is_closed = Win32.waveOutClose(device) == 0;

      // A device that still uses the samples would write into memory that belongs to something else by then: rather
      // leave them where they are.
      if (is_given_back && is_closed)
      {
         NativeMemory.Free(block);
      }

      block = null;
      device = 0;
   }

   /// <summary>What a part of a WAV file holds, or nothing when there is no such part.</summary>
   private static ReadOnlySpan<byte> chunk(ReadOnlySpan<byte> file, ReadOnlySpan<byte> name)
   {
      for (int at = FORM_BYTES; at + CHUNK_BYTES <= file.Length;)
      {
         uint written = BinaryPrimitives.ReadUInt32LittleEndian(file[(at + NAME_BYTES)..]);
         int length = (int)Math.Min(written, (uint)(file.Length - at - CHUNK_BYTES));

         if (file.Slice(at, NAME_BYTES).SequenceEqual(name))
         {
            return file.Slice(at + CHUNK_BYTES, length);
         }

         // Parts start at even places.
         at += CHUNK_BYTES + length + (length & 1);
      }

      return default;
   }
}
