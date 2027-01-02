using Agate.App.Controls;
using Agate.Painting;
using Jade.Core.Pages;
using Jade.Core.Pages.Native;

namespace Agate.App.Classic;

/// <summary>The tree of every page with its parts, as the folders in Windows' file manager.</summary>
internal sealed class PageTree
{
   private const string UNSAVED = " *";

   private readonly Studio studio;
   private readonly Dictionary<nint, Place> places = [];
   private readonly Dictionary<Place, nint> nodes = [];
   private string? built_for;
   private Place? shown;

   /// <summary>Creates it.</summary>
   public PageTree(Element parent, Studio studio)
   {
      this.studio = studio;
      tree = new TreeList(parent) { can_choose = places.ContainsKey };
      tree.set_pictures([Glyphs.of(Glyph.Folder), Glyphs.of(Glyph.Page)]);
      tree.chosen += node =>
      {
         studio.go_to(places[node]);

         // A page that was chosen itself stays chosen, with its part in front.
         shown = studio.place;
      };
   }

   /// <summary>The control.</summary>
   public TreeList tree { get; }

   /// <summary>Shows the pages as they are now.</summary>
   public void refresh()
   {
      string wanted = studio.is_at_start ? "" : string.Join('\n', studio.pages.Select(describe));

      if (wanted != built_for)
      {
         built_for = wanted;
         shown = null;
         tree.rebuild(build);
      }

      if (studio.is_at_start)
      {
         return;
      }

      foreach (StudioPage page in studio.pages)
      {
         tree.change(nodes[new Place(page.id)], row_of(page));
      }

      if (shown != studio.place && nodes.TryGetValue(studio.place, out nint node))
      {
         shown = studio.place;
         tree.selected = node;
      }
   }

   private static string describe(StudioPage page)
   {
      return $"{page.title}:{string.Join('|', page.parts.Select(part => $"{part.id},{part.title},{part.group}"))}";
   }

   private static TreeRow row_of(StudioPage page)
   {
      return new TreeRow(page.title + (page.dirty ? UNSAVED : ""),
                         picture: Glyphs.of(page.parts.Count > 0 ? Glyph.Folder : Glyph.Page),
                         tip: page.dirty ? "Has unsaved changes" : null);
   }

   private void build()
   {
      tree.clear();
      places.Clear();
      nodes.Clear();

      foreach (StudioPage page in studio.is_at_start ? [] : studio.pages)
      {
         nint top = tree.add(TreeList.TOP, row_of(page));
         note(top, new Place(page.id));

         foreach (IGrouping<string?, PagePart> group in page.parts.GroupBy(part => part.group))
         {
            nint above = group.Key is null ? top
               : tree.add(top, new TreeRow(group.Key, picture: Glyphs.of(Glyph.Folder)));

            foreach (PagePart part in group)
            {
               note(tree.add(above, new TreeRow(part.title, picture: Glyphs.of(Glyph.Page), tip: part.tip)),
                    new Place(page.id, part.id));
            }

            if (above != top)
            {
               // The keyboard passes over what can't be chosen, so what is in it has to be in sight.
               tree.open(above);
            }
         }
      }
   }

   private void note(nint node, Place place)
   {
      places[node] = place;
      nodes[place] = node;
   }
}
