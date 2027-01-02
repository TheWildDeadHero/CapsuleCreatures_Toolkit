namespace Jade.Core.Pages.Native;

/// <summary>A part of a page that is shown alone, such as a tab.</summary>
/// <param name="id">What <see cref="StudioPage.show_part"/> calls it.</param>
/// <param name="title">What the user reads.</param>
public sealed record PagePart(string id, string title)
{
   /// <summary>The title of the group it is in, or null.</summary>
   public string? group { get; init; }

   /// <summary>What the pointer shows over it.</summary>
   public string? tip { get; init; }
}

/// <summary>Where the user can go: a page, or a part of one.</summary>
/// <param name="page">The page's id.</param>
/// <param name="part">The part's id, or null for the page as it is.</param>
public readonly record struct Place(string page, string? part = null);

/// <summary>The places the user was at, for going back and forward.</summary>
internal sealed class Trail
{
   private const int MOST_PLACES = 50;

   private readonly List<Place> places = [];
   private int at = -1;

   /// <summary>Whether there is an earlier place.</summary>
   public bool can_go_back => at > 0;

   /// <summary>Whether there is a later place.</summary>
   public bool can_go_forward => at + 1 < places.Count;

   /// <summary>Forgets every place.</summary>
   public void clear()
   {
      places.Clear();
      at = -1;
   }

   /// <summary>Notes the place in front. Going on from an earlier place forgets those after it.</summary>
   public void note(Place place)
   {
      if (at >= 0 && places[at] == place)
      {
         return;
      }

      places.RemoveRange(at + 1, places.Count - at - 1);
      places.Add(place);

      if (places.Count > MOST_PLACES)
      {
         places.RemoveAt(0);
      }

      at = places.Count - 1;
   }

   /// <summary>Goes some steps along the places.</summary>
   /// <param name="step">-1: back, 1: forward.</param>
   public Place go(int step)
   {
      at = Math.Clamp(at + step, 0, places.Count - 1);
      return places[at];
   }
}
