using System.Runtime.InteropServices;

namespace Agate.App.Native;

/// <summary>A window class (WNDCLASSW).</summary>
[StructLayout(LayoutKind.Sequential)]
internal unsafe struct WindowClass
{
   public uint style;
   public delegate* unmanaged[Stdcall]<nint, uint, nint, nint, nint> procedure;
   public int class_extra;
   public int window_extra;
   public nint instance;
   public nint icon;
   public nint cursor;
   public nint background;
   public nint menu_name;
   public char* class_name;
}

/// <summary>A place on the screen or in a window (POINT).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct Point
{
   public int x;
   public int y;
}

/// <summary>A rectangle by its edges (RECT).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct Rect
{
   public int left;
   public int top;
   public int right;
   public int bottom;
}

/// <summary>A message (MSG).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct Message
{
   public nint window;
   public uint id;
   public nint w;
   public nint l;
   public uint time;
   public Point point;
}

/// <summary>What a notification of a common control begins with (NMHDR).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct Notification
{
   public nint from;
   public nint id;
   public int code;
}

/// <summary>A window's smallest and largest size (MINMAXINFO).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct SizeLimits
{
   public Point reserved;
   public Point largest;
   public Point position;
   public Point smallest_track;
   public Point largest_track;
}

/// <summary>What is being painted (PAINTSTRUCT).</summary>
[StructLayout(LayoutKind.Sequential)]
internal unsafe struct PaintInfo
{
   private const int RESERVED_BYTES = 32;

   public nint context;
   public int erase;
   public Rect rect;
   public int restore;
   public int update;
   public fixed byte reserved[RESERVED_BYTES];
}

/// <summary>A bitmap's description (BITMAPINFOHEADER).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct BitmapHeader
{
   public int size;
   public int w;

   /// <summary>Negative: the first row is the top one.</summary>
   public int h;
   public ushort planes;
   public ushort bits_per_pixel;
   public uint compression;
   public uint image_bytes;
   public int pixels_per_metre_x;
   public int pixels_per_metre_y;
   public uint colors_used;
   public uint colors_important;
}

/// <summary>A scroll bar's range and position (SCROLLINFO).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct ScrollInfo
{
   public uint size;
   public uint mask;
   public int lowest;
   public int highest;
   public uint page;
   public int position;
   public int track_position;
}

/// <summary>A request to be told when the mouse leaves (TRACKMOUSEEVENT).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct MouseTracking
{
   public uint size;
   public uint flags;
   public nint window;
   public uint hover_time;
}

/// <summary>A keyboard shortcut (ACCEL).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct Accelerator
{
   public byte flags;
   public ushort key;
   public ushort command;
}

/// <summary>Which common controls are used (INITCOMMONCONTROLSEX).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct CommonControls
{
   public uint size;
   public uint classes;
}

/// <summary>A tool with a tip (TOOLINFOW, without the field Windows XP added).</summary>
[StructLayout(LayoutKind.Sequential)]
internal unsafe struct ToolInfo
{
   public uint size;
   public uint flags;
   public nint window;
   public nint id;
   public Rect rect;
   public nint instance;
   public char* text;
   public nint data;
}

/// <summary>A node of a tree view (TVITEMW).</summary>
[StructLayout(LayoutKind.Sequential)]
internal unsafe struct TreeItem
{
   public uint mask;
   public nint item;
   public uint state;
   public uint state_mask;
   public char* text;
   public int text_size;
   public int image;
   public int selected_image;
   public int children;
   public nint data;
}

/// <summary>Where a node goes in a tree view (TVINSERTSTRUCTW).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct TreeInsertion
{
   public nint parent;
   public nint after;
   public TreeItem item;
}

/// <summary>What happened to a tree view's node (NMTREEVIEWW).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct TreeNotification
{
   public Notification header;
   public uint action;
   public TreeItem old_item;
   public TreeItem new_item;
   public Point point;
}

/// <summary>What is at a place of a tree view (TVHITTESTINFO).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct TreeHit
{
   public Point point;
   public uint flags;
   public nint item;
}

/// <summary>A column of a list view (LVCOLUMNW, the fields every version has).</summary>
[StructLayout(LayoutKind.Sequential)]
internal unsafe struct ListColumn
{
   public uint mask;
   public int format;
   public int width;
   public char* text;
   public int text_size;
   public int sub_item;
}

/// <summary>An entry of a list view (LVITEMW, the fields every version has).</summary>
[StructLayout(LayoutKind.Sequential)]
internal unsafe struct ListItem
{
   public uint mask;
   public int item;
   public int sub_item;
   public uint state;
   public uint state_mask;
   public char* text;
   public int text_size;
   public int image;
   public nint data;
}

/// <summary>What happened to a list view's entry (NMLISTVIEW).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct ListNotification
{
   public Notification header;
   public int item;
   public int sub_item;
   public uint new_state;
   public uint old_state;
   public uint changed;
   public Point point;
   public nint data;
}

/// <summary>A click on the arrows of a number box (NMUPDOWN).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct SpinNotification
{
   public Notification header;
   public int position;
   public int delta;
}

/// <summary>A tab (TCITEMW).</summary>
[StructLayout(LayoutKind.Sequential)]
internal unsafe struct TabItem
{
   public uint mask;
   public uint state;
   public uint state_mask;
   public char* text;
   public int text_size;
   public int image;
   public nint data;
}

/// <summary>The system's dialog for choosing a file (OPENFILENAMEW).</summary>
[StructLayout(LayoutKind.Sequential)]
internal unsafe struct FileDialog
{
   public uint size;
   public nint owner;
   public nint instance;
   public char* filter;
   public char* custom_filter;
   public uint custom_filter_size;
   public uint filter_index;
   public char* file;
   public uint file_size;
   public char* file_title;
   public uint file_title_size;
   public char* initial_folder;
   public char* title;
   public uint flags;
   public ushort file_offset;
   public ushort extension_offset;
   public char* default_extension;
   public nint custom_data;
   public nint hook;
   public char* template_name;
   public nint reserved_pointer;
   public uint reserved;
   public uint extended_flags;
}

/// <summary>The system's dialog for choosing a color (CHOOSECOLORW).</summary>
[StructLayout(LayoutKind.Sequential)]
internal unsafe struct ColorDialog
{
   public uint size;
   public nint owner;
   public nint instance;
   public uint color;
   public uint* custom_colors;
   public uint flags;
   public nint custom_data;
   public nint hook;
   public char* template_name;
}

/// <summary>A key pressed in a tree or list view (NMTVKEYDOWN, NMLVKEYDOWN).</summary>
[StructLayout(LayoutKind.Sequential, Pack = 1)]
internal struct KeyNotification
{
   public Notification header;
   public ushort key;
   public uint flags;
}

/// <summary>A tree view asking for a node's tip (NMTVGETINFOTIPW).</summary>
[StructLayout(LayoutKind.Sequential)]
internal unsafe struct TipRequest
{
   public Notification header;
   public char* text;
   public int text_size;
   public nint item;
   public nint data;
}

/// <summary>A button of a toolbar (TBBUTTON, as 32-bit programs know it).</summary>
[StructLayout(LayoutKind.Sequential)]
internal unsafe struct ToolButton
{
   public int image;
   public int command;
   public byte state;
   public byte style;
   public ushort reserved;
   public nint data;
   public char* text;
}

/// <summary>What happened to a toolbar's button (NMTOOLBARW, its first fields).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct ToolNotification
{
   public Notification header;
   public int item;
}

/// <summary>An entry about to be drawn (NMTVCUSTOMDRAW, NMLVCUSTOMDRAW: the fields both have).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct DrawNotification
{
   public Notification header;
   public uint stage;
   public nint context;
   public Rect rect;
   public nint item;
   public uint state;
   public nint data;
   public uint text_color;
   public uint back_color;

   /// <summary>A list view's column; a tree view's level.</summary>
   public int sub_item;
}

/// <summary>A list view asking for a cell's text (NMLVDISPINFOW).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct TextRequest
{
   public Notification header;
   public ListItem item;
}

/// <summary>What is at a place of a list view (LVHITTESTINFO) or of its heading (HDHITTESTINFO, without the last).
/// </summary>
[StructLayout(LayoutKind.Sequential)]
internal struct ListHit
{
   public Point point;
   public uint flags;
   public int item;
   public int sub_item;
}

/// <summary>A stretch of a formatted text (CHARRANGE).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct TextRange
{
   public int start;
   public int end;
}

/// <summary>How letters look (CHARFORMATW).</summary>
[StructLayout(LayoutKind.Sequential)]
internal unsafe struct LetterFormat
{
   private const int NAME_LENGTH = 32;

   public uint size;
   public uint mask;
   public uint effects;
   public int height;
   public int offset;
   public uint color;
   public byte character_set;
   public byte pitch;
   public fixed char name[NAME_LENGTH];
}

/// <summary>How a formatted text is read (GETTEXTEX).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct TextReading
{
   public uint bytes;
   public uint flags;
   public uint code_page;
   public nint default_letter;
   public nint used_default;
}

/// <summary>How the length of a formatted text is counted (GETTEXTLENGTHEX).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct LengthReading
{
   public uint flags;
   public uint code_page;
}

/// <summary>The system's dialog for choosing a folder (BROWSEINFOW).</summary>
[StructLayout(LayoutKind.Sequential)]
internal unsafe struct FolderDialog
{
   public nint owner;
   public nint root;
   public char* name;
   public char* title;
   public uint flags;
   public nint callback;
   public nint data;
   public int image;
}

/// <summary>What the samples of a sound are (WAVEFORMATEX, which is packed).</summary>
[StructLayout(LayoutKind.Sequential, Pack = 2)]
internal struct WaveFormat
{
   public ushort kind;
   public ushort sides;
   public uint rate;
   public uint bytes_per_second;
   public ushort bytes_per_moment;
   public ushort bits;
   public ushort extra_bytes;
}

/// <summary>Samples handed to the sound device (WAVEHDR).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct WaveBlock
{
   public nint data;
   public uint length;
   public uint recorded;
   public nint user;
   public uint flags;
   public uint loops;
   public nint next;
   public nint reserved;
}
