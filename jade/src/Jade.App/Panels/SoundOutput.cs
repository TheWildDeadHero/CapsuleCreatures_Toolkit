using System.Runtime.InteropServices;
using Windows.Media.Core;
using Windows.Media.Playback;

namespace Jade.App.Panels;

/// <summary>A WAV file that plays until it ends or this is disposed.</summary>
internal sealed class SoundOutput : IDisposable
{
   private const string WAV_TYPE = "audio/wav";

   /// <summary>How long the system may take to say that it can't play something. It is far quicker as a rule.</summary>
   private static readonly TimeSpan patience = TimeSpan.FromMilliseconds(500);

   private readonly MemoryStream content;
   private readonly MediaPlayer player;

   /// <summary>Starts playing.</summary>
   /// <param name="wav">The file's bytes.</param>
   /// <exception cref="IOException">The system can't play it.</exception>
   public SoundOutput(byte[] wav)
   {
      content = new MemoryStream(wav);
      TaskCompletionSource<string?> opened = new(TaskCreationOptions.RunContinuationsAsynchronously);

      try
      {
         player = new MediaPlayer();
      }
      catch (COMException e)
      {
         throw new IOException(e.Message, e);
      }

      try
      {
         // The player tells these on a thread of its own.
         player.MediaOpened += (_, _) => opened.TrySetResult(null);
         player.MediaFailed += (_, problem) => opened.TrySetResult(
            problem.ErrorMessage.Length > 0 ? problem.ErrorMessage : $"the system can't play it ({problem.Error})");
         player.Source = MediaSource.CreateFromStream(content.AsRandomAccessStream(), WAV_TYPE);
         player.Play();
      }
      catch (COMException e)
      {
         Dispose();
         throw new IOException(e.Message, e);
      }

      if (opened.Task.Wait(patience) && opened.Task.Result is string why)
      {
         Dispose();
         throw new IOException(why);
      }
   }

   /// <inheritdoc/>
   public void Dispose()
   {
      player.Dispose();
      content.Dispose();
   }
}
