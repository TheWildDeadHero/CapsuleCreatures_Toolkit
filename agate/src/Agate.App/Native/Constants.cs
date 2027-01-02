namespace Agate.App.Native;

/// <summary>Messages (WM_*).</summary>
internal static class WindowMessage
{
   public const uint DESTROY = 0x0002;
   public const uint ACTIVATE = 0x0006;
   public const uint FOCUS_GOT = 0x0007;
   public const uint FOCUS_LOST = 0x0008;
   public const uint SET_TEXT = 0x000C;
   public const uint SIZE = 0x0005;
   public const uint PAINT = 0x000F;
   public const uint CLOSE = 0x0010;
   public const uint QUERY_END_SESSION = 0x0011;
   public const uint ERASE_BACKGROUND = 0x0014;
   public const uint SET_CURSOR = 0x0020;
   public const uint GET_SIZE_LIMITS = 0x0024;
   public const uint SET_REDRAW = 0x000B;
   public const uint SET_FONT = 0x0030;
   public const uint NOTIFY = 0x004E;
   public const uint PAINT_FRAME = 0x0085;
   public const uint KEY_DOWN = 0x0100;

   /// <summary>A key goes down while Alt is held.</summary>
   public const uint ALT_KEY_DOWN = 0x0104;

   public const uint COMMAND = 0x0111;
   public const uint SCROLL_ACROSS = 0x0114;
   public const uint SCROLL_DOWN = 0x0115;
   public const uint COLOR_STATIC = 0x0138;
   public const uint MOUSE_ACTIVATES = 0x0021;

   /// <summary>The left button goes down on a window's frame or title.</summary>
   public const uint FRAME_LEFT_DOWN = 0x00A1;

   public const uint MOUSE_MOVE = 0x0200;
   public const uint LEFT_DOWN = 0x0201;
   public const uint LEFT_UP = 0x0202;
   public const uint LEFT_DOUBLE = 0x0203;
   public const uint RIGHT_DOWN = 0x0204;
   public const uint RIGHT_UP = 0x0205;
   public const uint RIGHT_DOUBLE = 0x0206;
   public const uint MOUSE_WHEEL = 0x020A;
   public const uint CAPTURE_CHANGED = 0x0215;
   public const uint MOUSE_LEAVE = 0x02A3;

   /// <summary>Messages of the application's own: work to do, and a panel to show again.</summary>
   public const uint RUN_WORK = 0x8001;
}

/// <summary>Styles of every window (WS_*) and extended ones (WS_EX_*).</summary>
internal static class WindowStyle
{
   public const uint TAB_STOP = 0x00010000;

   /// <summary>The first of the controls the arrow keys go through.</summary>
   public const uint GROUP = 0x00020000;

   public const uint SCROLL_DOWN = 0x00200000;
   public const uint SCROLL_ACROSS = 0x00100000;
   public const uint CLIP_CHILDREN = 0x02000000;
   public const uint CLIP_SIBLINGS = 0x04000000;
   public const uint VISIBLE = 0x10000000;
   public const uint CHILD = 0x40000000;
   public const uint POPUP = 0x80000000;

   /// <summary>A window with a frame, a title and every button.</summary>
   public const uint OVERLAPPED = 0x00CF0000;

   /// <summary>A dialog: a frame, a title and a close button.</summary>
   public const uint DIALOG = 0x80C80000;

   public const uint EX_CLIENT_EDGE = 0x00000200;
   public const uint EX_DIALOG_FRAME = 0x00000001;
   public const uint EX_CONTROL_PARENT = 0x00010000;
   public const uint EX_TOPMOST = 0x00000008;

   /// <summary>A window that is not in the task bar, and one that does not take the keyboard.</summary>
   public const uint EX_TOOL = 0x00000080;
   public const uint EX_NO_ACTIVATE = 0x08000000;
}

/// <summary>How a window is drawn again (RDW_*).</summary>
internal static class RedrawCode
{
   /// <summary>Its frame, its background and all that is inside it.</summary>
   public const uint EVERYTHING = INVALIDATE | ERASE | ALL_INSIDE | FRAME;

   private const uint INVALIDATE = 0x0001;
   private const uint ERASE = 0x0004;
   private const uint ALL_INSIDE = 0x0080;
   private const uint FRAME = 0x0400;
}

/// <summary>How a window is shown (SW_*).</summary>
internal static class ShowMode
{
   public const int HIDE = 0;
   public const int SHOW = 5;
}

/// <summary>Buttons and check boxes (BS_*, BM_*, BN_*).</summary>
internal static class ButtonCode
{
   public const uint STYLE_DEFAULT = 0x0001;
   public const uint STYLE_CHECK = 0x0003;
   public const uint STYLE_RADIO = 0x0009;
   public const uint STYLE_LEFT = 0x0100;
   public const uint STYLE_LOOKS_PUSHED = 0x1000;
   public const uint STYLE_WRAPS = 0x2000;
   public const uint GET_CHECK = 0x00F0;
   public const uint SET_CHECK = 0x00F1;
   public const int CLICKED = 0;
}

/// <summary>Texts and edit boxes (SS_*, ES_*, EM_*, EN_*).</summary>
internal static class TextCode
{
   public const uint STATIC_NO_PREFIX = 0x0080;
   public const uint STATIC_BREAKS_WORDS = 0x2000;
   public const uint STATIC_END_ELLIPSIS = 0x4000;
   public const uint EDIT_SCROLL_ACROSS = 0x0080;
   public const uint EDIT_MULTILINE = 0x0004;
   public const uint EDIT_SCROLL_ALONG = 0x0040;
   public const uint EDIT_READ_ONLY = 0x0800;
   public const uint EDIT_WANT_RETURN = 0x1000;
   public const uint EDIT_SELECT = 0x00B1;
   public const uint EDIT_FORGET_UNDO = 0x00CD;
   public const uint EDIT_CAN_UNDO = 0x00C6;
   public const uint EDIT_SET_READ_ONLY = 0x00CF;
   public const uint EDIT_GET_ROOM = 0x00B2;
   public const int EDIT_CHANGED = 0x0300;
   public const int EDIT_FOCUS_LOST = 0x0200;
}

/// <summary>Drop-down lists (CBS_*, CB_*, CBN_*).</summary>
internal static class ComboCode
{
   public const uint STYLE_TYPED = 0x0002;
   public const uint STYLE_LIST = 0x0003;
   public const uint STYLE_SCROLL_ACROSS = 0x0040;
   public const uint SELECT_TEXT = 0x0142;
   public const uint ADD = 0x0143;
   public const uint GET_SELECTION = 0x0147;
   public const uint RESET = 0x014B;
   public const uint SELECT = 0x014E;
   public const uint OPEN = 0x014F;
   public const uint SET_LIST_WIDTH = 0x0160;
   public const int SELECTION_CHANGED = 1;
   public const int FOCUS_GOT = 3;
   public const int FOCUS_LOST = 4;
   public const int OPENS = 7;
   public const int CLOSED = 8;
}

/// <summary>Number arrows (UDS_*, UDM_*, UDN_*).</summary>
internal static class SpinCode
{
   public const uint STYLE_ARROW_KEYS = 0x0020;
   public const uint SET_BUDDY = 0x0469;
   public const uint SET_RANGE = 0x046F;
   public const int CHANGING = -722;
}

/// <summary>Tree views (TVS_*, TVM_*, TVN_*, TVI_*).</summary>
internal static class TreeCode
{
   public const uint STYLE_BUTTONS = 0x0001;
   public const uint STYLE_LINES = 0x0002;
   public const uint STYLE_LINES_AT_ROOT = 0x0004;
   public const uint STYLE_KEEP_SELECTION = 0x0020;
   public const uint STYLE_TIPS = 0x0800;
   public const uint DELETE = 0x1101;
   public const uint EXPAND = 0x1102;
   public const uint SELECT = 0x110B;
   public const uint ITEM_RECT = 0x1104;
   public const uint SET_IMAGES = 0x1109;
   public const uint GET_NEXT = 0x110A;
   public const uint SET_ITEM = 0x113F;
   public const uint ENSURE_VISIBLE = 0x1114;
   public const uint SET_MARK = 0x111A;
   public const uint SET_ITEM_HEIGHT = 0x111B;
   public const uint HIT_TEST = 0x1111;
   public const uint INSERT = 0x1132;
   public const nint ROOT = -0x10000;
   public const nint LAST = -0x0FFFE;
   public const nint EXPAND_OPEN = 2;
   public const nint ROOT_NODE = 0;
   public const nint SELECT_CARET = 9;
   public const nint SELECT_TARGET = 8;
   public const nint FIRST_VISIBLE = 5;
   public const nint NEXT_VISIBLE = 6;
   public const nint PREVIOUS_VISIBLE = 7;
   public const nint IMAGES_NORMAL = 0;
   public const nint IMAGES_STATE = 2;
   public const uint MASK_TEXT = 0x0001;
   public const uint MASK_IMAGE = 0x0002;
   public const uint MASK_STATE = 0x0008;
   public const uint MASK_HANDLE = 0x0010;
   public const uint MASK_SELECTED_IMAGE = 0x0020;
   public const uint BOLD = 0x0010;

   /// <summary>The bits of a node's state that hold the number of its check mark's picture.</summary>
   public const uint STATE_IMAGE_MASK = 0xF000;
   public const int STATE_IMAGE_SHIFT = 12;
   public const uint ON_STATE_IMAGE = 0x0040;
   public const uint ON_ITEM = 0x0046;
   public const uint ACTION_COLLAPSE = 1;
   public const uint ACTION_KEYBOARD = 2;
   public const int WANTS_TIP = -414;
   public const int SELECTION_CHANGING = -450;
   public const int SELECTION_CHANGED = -451;
   public const int EXPANDED = -455;
   public const int DRAG_STARTS = -456;
}

/// <summary>List views (LVS_*, LVM_*, LVN_*, LVIS_*).</summary>
internal static class ListCode
{
   public const uint STYLE_REPORT = 0x0001;
   public const uint STYLE_SINGLE = 0x0004;
   public const uint STYLE_KEEP_SELECTION = 0x0008;
   public const uint STYLE_VIRTUAL = 0x1000;
   public const uint STYLE_NO_HEADER = 0x4000;
   public const uint STYLE_NO_SORTING = 0x8000;
   public const uint EX_CHECK_BOXES = 0x0004;
   public const uint EX_GRID_LINES = 0x0001;
   public const uint EX_FULL_ROW = 0x0020;
   public const uint EX_DOUBLE_BUFFER = 0x00010000;
   public const uint DELETE = 0x1008;
   public const uint ENSURE_VISIBLE = 0x1013;
   public const uint GET_NEXT = 0x100C;
   public const nint NEXT_SELECTED = 0x0002;
   public const uint REDRAW = 0x1015;
   public const uint DELETE_COLUMN = 0x101C;
   public const uint GET_HEADER = 0x101F;
   public const uint SET_COUNT = 0x102F;
   public const uint CELL_RECT = 0x1038;
   public const uint CELL_HIT_TEST = 0x1039;
   public const int KEEP_SCROLL = 0x0002;
   public const int RECT_LABEL = 2;
   public const uint HEADER_HIT_TEST = 0x1206;
   public const uint GET_COLUMN_WIDTH = 0x101D;
   public const uint SET_COLUMN_WIDTH = 0x101E;
   public const uint SET_STATE = 0x102B;
   public const uint GET_STATE = 0x102C;
   public const uint SET_EXTENDED_STYLE = 0x1036;
   public const uint INSERT = 0x104D;
   public const uint INSERT_COLUMN = 0x1061;
   public const uint SET_TEXT = 0x1074;
   public const uint MASK_TEXT = 0x0001;
   public const uint MASK_STATE = 0x0008;
   public const uint COLUMN_WIDTH = 0x0002;
   public const uint COLUMN_TEXT = 0x0004;
   public const uint COLUMN_SUB_ITEM = 0x0008;
   public const uint FOCUSED = 0x0001;
   public const uint SELECTED = 0x0002;

   /// <summary>The bits of an entry's state that hold its check mark: 1 is off, 2 is on.</summary>
   public const uint CHECK_MASK = 0xF000;
   public const uint UNCHECKED = 0x1000;
   public const uint CHECKED = 0x2000;
   public const int ITEM_CHANGED = -101;
   public const int WANTS_TEXT = -177;
   public const int SCROLL_BEGINS = -180;
}

/// <summary>Tabs (TCM_*, TCN_*).</summary>
internal static class TabCode
{
   public const uint GET_SELECTION = 0x130B;
   public const uint SELECT = 0x130C;
   public const uint CLEAR = 0x1309;
   public const uint ADJUST = 0x1328;
   public const uint INSERT = 0x133E;
   public const uint MASK_TEXT = 0x0001;
   public const int SELECTION_CHANGED = -551;
}

/// <summary>Toolbars (TBSTYLE_*, CCS_*, BTNS_*, TB_*, TBN_*).</summary>
internal static class ToolCode
{
   public const uint STYLE_TIPS = 0x0100;
   public const uint STYLE_FLAT = 0x0800;
   public const uint STYLE_TEXT_BESIDE = 0x1000;
   public const uint STYLE_KEEPS_SIZE = 0x0004;
   public const uint STYLE_KEEPS_PLACE = 0x0008;
   public const uint STYLE_NO_LINE = 0x0040;
   public const int EX_ARROWS = 0x0001;

   /// <summary>Only buttons that ask for it show their text.</summary>
   public const int EX_SOME_TEXTS = 0x0008;

   public const byte STATE_ENABLED = 0x04;
   public const int BUTTON_LINE = 0x01;
   public const int BUTTON_HAS_ARROW = 0x08;
   public const int BUTTON_FITS = 0x10;
   public const int BUTTON_SHOWS_TEXT = 0x40;
   public const int BUTTON_IS_ARROW = 0x80;
   public const uint ENABLE = 0x0401;
   public const uint PUSH = 0x0402;
   public const uint DELETE = 0x0416;
   public const uint COUNT = 0x0418;
   public const uint BUTTON_RECT = 0x041D;
   public const uint SET_BUTTON_SIZE = 0x041E;
   public const uint FIT = 0x0421;
   public const uint SET_IMAGES = 0x0430;
   public const uint ADD = 0x0444;
   public const uint SET_EXTENDED_STYLE = 0x0454;
   public const int ARROW_PRESSED = -710;
   public const int WANTS_TIP = -719;
}

/// <summary>Status bars (SB_*).</summary>
internal static class StatusCode
{
   public const uint SET_PARTS = 0x0404;
   public const uint SET_TEXT = 0x040B;
}

/// <summary>Tips (TTS_*, TTF_*, TTM_*).</summary>
internal static class TipCode
{
   public const uint STYLE_ALWAYS = 0x01;
   public const uint STYLE_NO_PREFIX = 0x02;
   public const uint ID_IS_WINDOW = 0x0001;
   public const uint WATCHES_MOUSE = 0x0010;
   public const uint SET_WIDTH = 0x0418;
   public const uint ADD = 0x0432;
   public const uint REMOVE = 0x0433;
   public const uint CHANGE_TEXT = 0x0439;
   public const uint POP = 0x041C;
   public const uint SET_LONGEST = 0x0403;
   public const nint TIME_SHOWN = 2;
}

/// <summary>Notifications every common control sends (NM_*).</summary>
internal static class CommonCode
{
   public const int CLICK = -2;
   public const int DOUBLE_CLICK = -3;
   public const int RIGHT_CLICK = -5;
   public const int CUSTOM_DRAW = -12;

   /// <summary>Stages of drawing a control entry by entry (CDDS_*) and the answers (CDRF_*, CDIS_*).</summary>
   public const uint DRAW_STARTS = 0x00000001;
   public const uint DRAW_ENTRY = 0x00010001;
   public const uint DRAW_CELL = 0x00030001;
   public const nint DRAW_EACH_ENTRY = 0x20;
   public const nint DRAW_AS_USUAL = 0;
   public const nint DRAWN_ALREADY = 4;
   public const uint IS_SELECTED = 0x0001;
}

/// <summary>Menus (MF_*, TPM_*).</summary>
internal static class MenuCode
{
   public const uint GRAYED = 0x0001;
   public const uint CHECKED = 0x0008;
   public const uint POPUP = 0x0010;
   public const uint SEPARATOR = 0x0800;
   public const uint RETURN_COMMAND = 0x0100;
   public const uint RIGHT_BUTTON = 0x0002;
}

/// <summary>Scroll bars (SB_*, SIF_*).</summary>
internal static class ScrollCode
{
   public const int ACROSS = 0;
   public const int DOWN = 1;
   public const int LINE_BACK = 0;
   public const int LINE_ON = 1;
   public const int PAGE_BACK = 2;
   public const int PAGE_ON = 3;
   public const int THUMB = 4;
   public const int THUMB_MOVING = 5;
   public const int FIRST = 6;
   public const int LAST = 7;
   public const uint MASK_RANGE = 0x0001;
   public const uint MASK_PAGE = 0x0002;
   public const uint MASK_POSITION = 0x0004;
   public const uint MASK_TRACK = 0x0010;
}

/// <summary>Message boxes (MB_*) and the answers of dialogs (ID*).</summary>
internal static class DialogCode
{
   public const uint YES_NO_CANCEL = 0x0003;
   public const uint ICON_ERROR = 0x0010;
   public const uint COMES_TO_FRONT = 0x00010000;
   public const uint STAYS_IN_FRONT = 0x00040000;
   public const uint ICON_WARNING = 0x0030;
   public const uint ICON_INFORMATION = 0x0040;
   public const int OK = 1;
   public const int CANCEL = 2;
   public const int YES = 6;
   public const int NO = 7;

   /// <summary>The chosen file must exist, and the working folder stays (OFN_*).</summary>
   public const uint FILE_MUST_EXIST = 0x00001000;
   public const uint FILE_HIDE_READ_ONLY = 0x00000004;
   public const uint FILE_KEEP_FOLDER = 0x00000008;
   public const uint FILE_ASK_OVERWRITE = 0x00000002;
   public const uint FILE_SEVERAL = 0x00000200;
   public const uint FILE_EXPLORER = 0x00080000;

   /// <summary>Only folders of the file system, in the dialog that can be resized (BIF_*).</summary>
   public const uint FOLDER_FILE_SYSTEM = 0x0001;
   public const uint FOLDER_RESIZABLE = 0x0040;

   /// <summary>Start from the given color, with every control shown (CC_*).</summary>
   public const uint COLOR_START = 0x0001;
   public const uint COLOR_FULL = 0x0002;
}

/// <summary>Keys, the mouse and cursors (VK_*, MK_*, IDC_*).</summary>
internal static class InputCode
{
   public const nint LEFT_HELD = 0x0001;
   public const nint RIGHT_HELD = 0x0002;
   public const nint WITH_CONTROL = 0x0008;
   public const int BUTTON_LEFT = 0x01;
   public const int KEY_BACK = 0x08;
   public const int KEY_TAB = 0x09;
   public const int KEY_ENTER = 0x0D;
   public const int KEY_SHIFT = 0x10;
   public const int KEY_CONTROL = 0x11;
   public const int KEY_ESCAPE = 0x1B;
   public const int KEY_SPACE = 0x20;
   public const int KEY_PAGE_UP = 0x21;
   public const int KEY_PAGE_DOWN = 0x22;
   public const int KEY_END = 0x23;
   public const int KEY_HOME = 0x24;
   public const int KEY_LEFT = 0x25;
   public const int KEY_UP = 0x26;
   public const int KEY_RIGHT = 0x27;
   public const int KEY_DOWN = 0x28;
   public const int KEY_INSERT = 0x2D;
   public const int KEY_DELETE = 0x2E;
   public const int KEY_ADD = 0x6B;
   public const int KEY_SUBTRACT = 0x6D;
   public const int KEY_F1 = 0x70;
   public const int KEY_F2 = 0x71;
   public const int KEY_COMMA = 0xBC;

   /// <summary>Added to a key's number while Alt is held.</summary>
   public const int WITH_ALT = 0x10000;

   public const byte ACCELERATOR_VIRTUAL_KEY = 0x01;
   public const byte ACCELERATOR_SHIFT = 0x04;
   public const byte ACCELERATOR_CONTROL = 0x08;
   public const byte ACCELERATOR_ALT = 0x10;
   public const uint TRACK_LEAVE = 0x0002;

   /// <summary>The answer to a click that leaves the keyboard where it is (MA_NOACTIVATE).</summary>
   public const nint STAYS_INACTIVE = 3;
   public const nint CURSOR_ARROW = 32512;
   public const nint CURSOR_SIZE_ACROSS = 32644;
   public const nint CURSOR_SIZE_ALONG = 32645;
   public const nint CURSOR_HAND = 32649;
   public const nint CURSOR_NO = 32648;

   /// <summary>How far one notch of the wheel turns.</summary>
   public const int WHEEL_NOTCH = 120;
}

/// <summary>Sizes, colors and drawing.</summary>
internal static class SystemCode
{
   public const uint GET_WORK_AREA = 0x0030;
   public const uint GET_FONTS = 0x0029;
   public const int SCROLL_BAR_HEIGHT = 3;
   public const int COLOR_WINDOW = 5;
   public const int COLOR_TEXT = 8;
   public const int COLOR_HIGHLIGHT = 13;
   public const int COLOR_HIGHLIGHT_TEXT = 14;
   public const int COLOR_FACE = 15;
   public const int TRANSPARENT = 1;
   public const uint COPY = 0x00CC0020;
   public const uint COMMON_CLASSES = 0x0000FFFF;

   /// <summary>A window class that hears of double clicks (CS_DBLCLKS).</summary>
   public const uint HEARS_DOUBLE_CLICKS = 0x0008;

   /// <summary>Moving a window in front or behind (SWP_*).</summary>
   public const uint KEEP_SIZE = 0x0001;
   public const uint KEEP_PLACE = 0x0002;
   public const uint KEEP_INACTIVE = 0x0010;
   public const uint KEEP_ORDER = 0x0004;
   public const uint SHOWS = 0x0040;

   /// <summary>Drawing a text (DT_*).</summary>
   public const uint TEXT_CENTER_ROW = 0x0004;
   public const uint TEXT_WRAP = 0x0010;
   public const uint TEXT_ONE_LINE = 0x0020;
   public const uint TEXT_MEASURE = 0x0400;
   public const uint TEXT_NO_PREFIX = 0x0800;
   public const uint TEXT_BREAKS_WORDS = 0x2000;
   public const uint TEXT_DOTS = 0x8000;
   public const uint TEXT_RIGHT = 0x0002;

   /// <summary>Drawing a check box (DFC_*, DFCS_*).</summary>
   public const uint DRAW_BUTTON = 4;
   public const uint DRAW_CHECK = 0x0000;
   public const uint DRAW_TICKED = 0x0400;
   public const uint DRAW_GRAYED = 0x0100;

   /// <summary>Drawing a frame (EDGE_*, BF_*).</summary>
   public const uint EDGE_ETCHED = 0x0006;
   public const uint EDGE_RAISED_THIN = 0x0004;
   public const uint EDGE_SUNKEN_THIN = 0x0002;
   public const uint EDGE_ALL_ROUND = 0x000F;

   /// <summary>Pictures of a list (ILC_*).</summary>
   public const uint IMAGES_COLOR_AND_MASK = 0x0019;

   /// <summary>The clipboard's plain text, in memory that can be moved (CF_*, GMEM_*).</summary>
   public const uint CLIPBOARD_TEXT = 13;
   public const uint MOVEABLE = 0x0002;
}

/// <summary>Sliders (TBS_*, TBM_*).</summary>
internal static class SliderCode
{
   public const uint STYLE_NO_TICKS = 0x0010;
   public const uint GET = 0x0400;
   public const uint SET = 0x0405;
   public const uint SET_LOWEST = 0x0407;
   public const uint SET_HIGHEST = 0x0408;
   public const uint SET_PAGE = 0x0415;
}

/// <summary>The system's editor for formatted text (EM_*, SCF_*, CFM_*).</summary>
internal static class RichCode
{
   public const uint FIRST_LINE = 0x00CE;
   public const uint LINE_START = 0x00BB;
   public const uint LINE_COUNT = 0x00BA;
   public const uint PLACE_OF_CHARACTER = 0x00D6;
   public const uint CHARACTER_AT = 0x00D7;
   public const uint SCROLL_TO_CURSOR = 0x00B7;
   public const uint REPLACE_SELECTION = 0x00C2;
   public const uint SET_LIMIT = 0x0435;
   public const uint GET_SELECTION = 0x0434;
   public const uint SET_SELECTION = 0x0437;
   public const uint PASTE_AS = 0x0440;
   public const uint SET_FORMAT = 0x0444;
   public const uint SET_EVENTS = 0x0445;
   public const uint SET_UNDO_LIMIT = 0x0452;
   public const uint GET_TEXT = 0x045E;
   public const uint GET_LENGTH = 0x045F;
   public const uint GET_SCROLL = 0x04DD;
   public const uint SET_SCROLL = 0x04DE;
   public const uint HEARS_CHANGES = 0x0001;
   public const uint HEARS_SCROLLING = 0x0004;
   public const uint FORMAT_SELECTION = 0x0001;
   public const uint FORMAT_COLOR = 0x40000000;
   public const uint FORMAT_UNDERLINE = 0x00000004;
   public const uint UNICODE = 1200;
   public const uint COUNT_CHARACTERS = 0x0002;
   public const int SCROLLED_DOWN = 0x0602;
}

/// <summary>Playing sound.</summary>
internal static class SoundCode
{
   /// <summary>The device the user prefers, among those that take the format (WAVE_MAPPER).</summary>
   public const uint ANY_DEVICE = uint.MaxValue;
}
