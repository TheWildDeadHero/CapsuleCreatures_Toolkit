using Jade.Core.Pages.Builds;
using Jade.Core.Pages.Native;
using Jade.Core.Panels;

namespace Jade.Core.Pages;

/// <summary>A result of <see cref="Studio.find"/>.</summary>
/// <param name="title">What was found: a page, or a command of a menu.</param>
/// <param name="place">Where it is, such as "Battle" or "File menu".</param>
/// <param name="run">Goes there, or runs it.</param>
public sealed record Finding(string title, string place, Action run)
{
   /// <summary>The command's keys, or null.</summary>
   public string? shortcut { get; init; }
}

/// <summary>What the system's own view needs of the Studio: the places to go to, the way back, its menus and the page
/// taken apart.</summary>
public sealed partial class Studio
{
   private const int MOST_FOUND = 12;

   private readonly Trail trail = new();

   /// <summary>Told when the user asks for the settings. The menus offer them where an application listens.</summary>
   public event Action? settings_asked;

   /// <summary>Whether no game is open yet: then there is only the start page.</summary>
   public bool is_at_start => shows_start;

   /// <summary>The place in front.</summary>
   public Place place => new(page.id, page.front_part);

   /// <summary>The name of what is in front.</summary>
   public string place_title
   {
      get
      {
         return shows_start ? "Start" : data_view is not null ? data_view.title
            : page.parts.FirstOrDefault(part => part.id == page.front_part)?.title ?? page.title;
      }
   }

   /// <summary>The open game's name, with a mark for changes that are not saved; empty without a game.</summary>
   public string game_title => project is null ? "" : $"{game_name}{(dirty ? " *" : "")}";

   /// <summary>What the page in front tells below its part.</summary>
   public IReadOnlyList<Node> front_remarks => shows_start || data_view is not null ? [] : page.front_remarks;

   /// <summary>Whether <see cref="go_back"/> leads somewhere.</summary>
   public bool can_go_back => !shows_start && (data_view is not null || trail.can_go_back);

   /// <summary>Whether <see cref="go_forward"/> leads somewhere.</summary>
   public bool can_go_forward => !shows_start && trail.can_go_forward;

   /// <summary>The panel in front, whose changes change <see cref="front_layout"/>.</summary>
   public Panel front_panel => shows_start ? this : data_view ?? page.front_panel;

   /// <summary>The build's log while it is shown, or null.</summary>
   public Panel? shown_log => build.is_shown ? build : null;

   /// <summary>Hides the build's log.</summary>
   public void hide_log() => build.show_log(false);

   /// <summary>The build's controls: the lists of build types and of targets, and the buttons that start and stop a
   /// build.</summary>
   public BuildControls build_controls => build.controls();

   /// <summary>The commands a window keeps at hand: Save, Undo and Redo.</summary>
   public IReadOnlyList<(ActionRole role, MenuEntry entry)> quick_commands
   {
      get
      {
         IReadOnlyList<MenuEntry> edits = edit_menu().entries;
         return [(ActionRole.Save, save_entry), (ActionRole.Undo, edits[0]), (ActionRole.Redo, edits[1])];
      }
   }

   /// <summary>The menus of the system's own view.</summary>
   public IReadOnlyList<Menu> native_menus
   {
      get
      {
         return
         [
            file_menu(), edit_menu(), view_menu(), .. shows_start ? [] : page.menus, build.menu(), help_menu(),
         ];
      }
   }

   private MenuEntry settings_entry => new("Settings...", () => settings_asked?.Invoke()) { shortcut = "Ctrl+," };

   /// <summary>Takes what is in front apart for the system's own view.</summary>
   public PageLayout front_layout()
   {
      if (shows_start)
      {
         return PageArranger.arrange(start_view(), "start", "Start");
      }

      if (data_view is not null)
      {
         return PageArranger.arrange(data_view.view(), data_view.id, data_view.title);
      }

      return page.id == WORLD_PAGE && page.file is null
         ? PageArranger.arrange(no_world_view(), page.id, page.title)
         : PageArranger.arrange(page.front_panel.view(), page.front_panel.id, place_title);
   }

   /// <summary>Brings a place to the front.</summary>
   public void go_to(Place wanted)
   {
      note_place();
      show_page(wanted.page);

      if (wanted.part is string part)
      {
         page.show_part(part);
      }

      note_place();
      refresh();
   }

   /// <summary>Notes the place in front, which a page may have changed on its own.</summary>
   public void note_place()
   {
      if (!shows_start)
      {
         trail.note(place);
      }
   }

   /// <summary>Goes back to the place before this one.</summary>
   public void go_back() => step_back();

   /// <summary>Goes forward again.</summary>
   public void go_forward()
   {
      if (can_go_forward)
      {
         show(trail.go(1));
      }
   }

   /// <summary>Finds places and commands by words of their names.</summary>
   /// <param name="text">The words, in any order.</param>
   /// <returns>The best ones first.</returns>
   public IReadOnlyList<Finding> find(string text)
   {
      string[] words = text.Split(' ', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries);

      if (words.Length == 0)
      {
         return [];
      }

      bool has_all(Finding one) => words.All(word => one.title.Contains(word, StringComparison.CurrentCultureIgnoreCase)
                                                     || one.place.Contains(
                                                        word, StringComparison.CurrentCultureIgnoreCase));

      // First what starts with the text, then what has it in its name, then what is only in a place of that name.
      int rank(Finding one) => one.title.StartsWith(words[0], StringComparison.CurrentCultureIgnoreCase) ? 0
         : one.title.Contains(words[0], StringComparison.CurrentCultureIgnoreCase) ? 1 : 2;
      return places_found().Concat(commands_found()).Where(has_all).OrderBy(rank).Take(MOST_FOUND).ToList();
   }

   private void step_back()
   {
      if (data_view is not null)
      {
         close_data_view();
      }
      else if (can_go_back)
      {
         show(trail.go(-1));
      }
   }

   private void show(Place wanted)
   {
      show_page(wanted.page);

      if (wanted.part is string part)
      {
         page.show_part(part);
      }

      refresh();
   }

   private IEnumerable<Finding> places_found()
   {
      if (shows_start)
      {
         yield break;
      }

      foreach (StudioPage one in pages)
      {
         yield return new Finding(one.title, "Page", () => go_to(new Place(one.id)));

         foreach (PagePart part in one.parts)
         {
            yield return new Finding(part.title, part.group is null ? one.title : $"{one.title}, {part.group}",
                                     () => go_to(new Place(one.id, part.id)));
         }
      }
   }

   private IEnumerable<Finding> commands_found()
   {
      return native_menus.SelectMany(menu => commands_of(menu.entries, $"{menu.title} menu"));
   }

   private static IEnumerable<Finding> commands_of(IReadOnlyList<MenuEntry> entries, string place)
   {
      foreach (MenuEntry entry in entries.Where(entry => entry.enabled))
      {
         if (entry.click is Action click)
         {
            yield return new Finding(entry.label.Replace(MORE, ""), place, click) { shortcut = entry.shortcut };
         }

         foreach (Finding inner in commands_of(entry.entries, $"{place}, {entry.label}"))
         {
            yield return inner;
         }
      }
   }

   private Menu file_menu()
   {
      return new Menu("File",
      [
         .. game_entries(), new MenuEntry(), settings_entry, new MenuEntry(),
         new MenuEntry("Exit", () => quit_asked?.Invoke()),
      ]);
   }

   private Menu view_menu()
   {
      return new Menu("View",
      [
         new MenuEntry("Back", go_back) { shortcut = "Alt+Left", enabled = can_go_back },
         new MenuEntry("Forward", go_forward) { shortcut = "Alt+Right", enabled = can_go_forward },
         new MenuEntry(),
         .. page_entries(),
      ]);
   }
}
