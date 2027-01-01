using Jade.Core.Compilers.Overworld;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>What the engine says of the whole world, found in the background and kept until something changes.
/// </summary>
internal sealed class RegionsCheck
{
   private World? world;
   private string? state;
   private string? error;

   /// <summary>What is wrong with the world; null when nothing is, or while that isn't known yet.</summary>
   /// <param name="open">The world.</param>
   /// <param name="host">The window the work runs through.</param>
   /// <param name="done">Called when an answer comes later.</param>
   public string? problem(World open, IPanelHost host, Action done)
   {
      string now = open.state();

      if (world != open || state != now)
      {
         (world, state, error) = (open, now, null);
         find(open, now, host, done);
      }

      return error;
   }

   /// <summary>Keeps an answer found elsewhere for the world as it is.</summary>
   public void keep(World open, string? found) => (world, state, error) = (open, open.state(), found);

   private async void find(World open, string now, IPanelHost host, Action done)
   {
      Task<Compiled<CompiledWorld>> work = host.background(open.compile_later());
      bool is_later = !work.IsCompleted;
      string? found = (await work).error;

      // A newer change has its own answer on the way.
      if (world == open && state == now)
      {
         error = found;

         if (is_later)
         {
            done();
         }
      }
   }
}
