using System.Runtime.InteropServices;

namespace Agate.App.Native;

/// <summary>The Windows functions the application calls. They keep their Windows names.</summary>
internal static unsafe partial class Win32
{
   private const string USER = "user32.dll";
   private const string GDI = "gdi32.dll";
   private const string KERNEL = "kernel32.dll";
   private const string COMMON_CONTROLS = "comctl32.dll";
   private const string COMMON_DIALOGS = "comdlg32.dll";
   private const string SHELL = "shell32.dll";
   private const string SOUND = "winmm.dll";
   private const string OLE = "ole32.dll";

   // -- windows ---------------------------------------------------------------------------------------------------

   [LibraryImport(USER, SetLastError = true)]
   public static partial ushort RegisterClassW(in WindowClass description);

   [LibraryImport(USER, StringMarshalling = StringMarshalling.Utf16, SetLastError = true)]
   public static partial nint CreateWindowExW(uint extended_style, string class_name, string? title, uint style, int x,
                                              int y, int w, int h, nint parent, nint menu_or_id, nint instance,
                                              nint data);

   [LibraryImport(USER)]
   public static partial int DestroyWindow(nint window);

   [LibraryImport(USER)]
   public static partial nint DefWindowProcW(nint window, uint message, nint w, nint l);

   [LibraryImport(USER)]
   public static partial nint SetWindowLongW(nint window, int which, nint value);

   [LibraryImport(USER)]
   public static partial nint CallWindowProcW(nint procedure, nint window, uint message, nint w, nint l);

   [LibraryImport(USER)]
   public static partial nint SendMessageW(nint window, uint message, nint w, nint l);

   [LibraryImport(USER, EntryPoint = "SendMessageW", StringMarshalling = StringMarshalling.Utf16)]
   public static partial nint send_text(nint window, uint message, nint w, string text);

   [LibraryImport(USER)]
   public static partial int GetMessageW(out Message message, nint window, uint first, uint last);

   [LibraryImport(USER)]
   public static partial int TranslateMessage(in Message message);

   [LibraryImport(USER)]
   public static partial nint DispatchMessageW(in Message message);

   [LibraryImport(USER)]
   public static partial int IsDialogMessageW(nint window, in Message message);

   [LibraryImport(USER)]
   public static partial void PostQuitMessage(int exit_code);

   [LibraryImport(USER)]
   public static partial int MoveWindow(nint window, int x, int y, int w, int h, int repaint);

   [LibraryImport(USER)]
   public static partial int ShowWindow(nint window, int how);

   [LibraryImport(USER)]
   public static partial int EnableWindow(nint window, int enabled);

   [LibraryImport(USER)]
   public static partial int GetClientRect(nint window, out Rect rect);

   [LibraryImport(USER)]
   public static partial int GetWindowRect(nint window, out Rect rect);

   [LibraryImport(USER)]
   public static partial int AdjustWindowRectEx(ref Rect rect, uint style, int has_menu, uint extended_style);

   [LibraryImport(USER)]
   public static partial int ScreenToClient(nint window, ref Point point);

   [LibraryImport(USER, StringMarshalling = StringMarshalling.Utf16)]
   public static partial int SetWindowTextW(nint window, string text);

   [LibraryImport(USER)]
   public static partial int GetWindowTextLengthW(nint window);

   [LibraryImport(USER)]
   public static partial int GetWindowTextW(nint window, char* text, int size);

   [LibraryImport(USER)]
   public static partial nint SetFocus(nint window);

   [LibraryImport(USER)]
   public static partial nint GetFocus();

   [LibraryImport(USER)]
   public static partial int IsWindowVisible(nint window);

   [LibraryImport(USER)]
   public static partial int IsWindowEnabled(nint window);

   [LibraryImport(USER)]
   public static partial nint GetNextDlgTabItem(nint window, nint control, int is_backwards);

   [LibraryImport(USER)]
   public static partial int SetForegroundWindow(nint window);

   [LibraryImport(USER)]
   public static partial int IsChild(nint parent, nint window);

   [LibraryImport(USER, StringMarshalling = StringMarshalling.Utf16)]
   public static partial int MessageBoxW(nint owner, string text, string title, uint kind);

   [LibraryImport(USER, EntryPoint = "SystemParametersInfoW")]
   public static partial int SystemParametersInfoW(uint action, uint size, void* data, uint update);

   [LibraryImport(KERNEL)]
   public static partial nint GetModuleHandleW(nint name);

   [LibraryImport(KERNEL, StringMarshalling = StringMarshalling.Utf16)]
   public static partial nint LoadLibraryW(string name);

   [LibraryImport(USER)]
   public static partial int SetWindowPos(nint window, nint after, int x, int y, int w, int h, uint flags);

   [LibraryImport(USER)]
   public static partial int PostMessageW(nint window, uint message, nint w, nint l);

   [LibraryImport(USER)]
   public static partial nint GetParent(nint window);

   [LibraryImport(USER)]
   public static partial nint SetTimer(nint window, nint id, uint milliseconds,
                                       delegate* unmanaged[Stdcall]<nint, uint, nint, uint, void> tick);

   [LibraryImport(USER)]
   public static partial int KillTimer(nint window, nint id);

   [LibraryImport(COMMON_CONTROLS)]
   public static partial int InitCommonControlsEx(in CommonControls which);

   // -- mouse and keyboard ----------------------------------------------------------------------------------------

   [LibraryImport(USER)]
   public static partial nint SetCapture(nint window);

   [LibraryImport(USER)]
   public static partial int ReleaseCapture();

   [LibraryImport(USER)]
   public static partial nint GetCapture();

   [LibraryImport(USER)]
   public static partial int GetCursorPos(out Point point);

   [LibraryImport(USER)]
   public static partial nint WindowFromPoint(Point point);

   [LibraryImport(USER)]
   public static partial nint LoadCursorW(nint instance, nint name);

   [LibraryImport(USER)]
   public static partial nint SetCursor(nint cursor);

   [LibraryImport(USER)]
   public static partial int TrackMouseEvent(ref MouseTracking tracking);

   [LibraryImport(USER)]
   public static partial short GetKeyState(int key);

   [LibraryImport(USER)]
   public static partial uint GetDoubleClickTime();

   [LibraryImport(USER)]
   public static partial int ClientToScreen(nint window, ref Point point);

   [LibraryImport(USER)]
   public static partial int DestroyAcceleratorTable(nint table);

   [LibraryImport(USER)]
   public static partial int DrawMenuBar(nint window);

   [LibraryImport(USER)]
   public static partial nint CreateAcceleratorTableW(Accelerator* keys, int count);

   [LibraryImport(USER)]
   public static partial int TranslateAcceleratorW(nint window, nint table, in Message message);

   // -- menus -----------------------------------------------------------------------------------------------------

   [LibraryImport(USER)]
   public static partial nint CreateMenu();

   [LibraryImport(USER)]
   public static partial nint CreatePopupMenu();

   [LibraryImport(USER)]
   public static partial int SetMenu(nint window, nint menu);

   [LibraryImport(USER)]
   public static partial int DestroyMenu(nint menu);

   [LibraryImport(USER, StringMarshalling = StringMarshalling.Utf16)]
   public static partial int AppendMenuW(nint menu, uint flags, nint id_or_menu, string? label);

   [LibraryImport(USER)]
   public static partial int TrackPopupMenu(nint menu, uint flags, int x, int y, int reserved, nint owner, nint rect);

   // -- scroll bars -----------------------------------------------------------------------------------------------

   [LibraryImport(USER)]
   public static partial int SetScrollInfo(nint window, int bar, in ScrollInfo info, int redraw);

   [LibraryImport(USER)]
   public static partial int GetScrollInfo(nint window, int bar, ref ScrollInfo info);

   // -- painting --------------------------------------------------------------------------------------------------

   [LibraryImport(USER)]
   public static partial nint BeginPaint(nint window, out PaintInfo paint);

   [LibraryImport(USER)]
   public static partial int EndPaint(nint window, in PaintInfo paint);

   [LibraryImport(USER)]
   public static partial int InvalidateRect(nint window, Rect* rect, int erase);

   [LibraryImport(USER)]
   public static partial int RedrawWindow(nint window, Rect* rect, nint region, uint how);

   [LibraryImport(USER)]
   public static partial int UpdateWindow(nint window);

   [LibraryImport(USER)]
   public static partial nint GetSysColorBrush(int index);

   [LibraryImport(GDI)]
   public static partial nint CreateCompatibleDC(nint context);

   [LibraryImport(GDI)]
   public static partial nint CreateCompatibleBitmap(nint context, int w, int h);

   [LibraryImport(GDI)]
   public static partial int DeleteDC(nint context);

   [LibraryImport(GDI)]
   public static partial nint SelectObject(nint context, nint thing);

   [LibraryImport(GDI)]
   public static partial int DeleteObject(nint thing);

   [LibraryImport(GDI)]
   public static partial int SetDIBitsToDevice(nint context, int x, int y, uint w, uint h, int source_x, int source_y,
                                               uint first_line, uint lines, uint* pixels, in BitmapHeader header,
                                               uint usage);

   [LibraryImport(GDI)]
   public static partial int BitBlt(nint context, int x, int y, int w, int h, nint source, int source_x, int source_y,
                                    uint operation);

   [LibraryImport(GDI)]
   public static partial int SetBkMode(nint context, int mode);

   [LibraryImport(GDI)]
   public static partial uint SetTextColor(nint context, uint color);

   [LibraryImport(GDI, StringMarshalling = StringMarshalling.Utf16)]
   public static partial int TextOutW(nint context, int x, int y, string text, int length);

   [LibraryImport(GDI)]
   public static partial nint CreateFontIndirectW(void* description);

   [LibraryImport(USER)]
   public static partial nint GetDC(nint window);

   [LibraryImport(USER)]
   public static partial int ReleaseDC(nint window, nint context);

   [LibraryImport(USER)]
   public static partial int FillRect(nint context, in Rect rect, nint brush);

   [LibraryImport(USER)]
   public static partial int GetSystemMetrics(int index);

   [LibraryImport(USER)]
   public static partial uint GetSysColor(int index);

   [LibraryImport(USER, StringMarshalling = StringMarshalling.Utf16)]
   public static partial int DrawTextW(nint context, string text, int length, ref Rect rect, uint how);

   [LibraryImport(USER)]
   public static partial int DrawFrameControl(nint context, in Rect rect, uint kind, uint state);

   [LibraryImport(USER)]
   public static partial int DrawEdge(nint context, ref Rect rect, uint edge, uint sides);

   [LibraryImport(USER)]
   public static partial int DrawFocusRect(nint context, in Rect rect);

   [LibraryImport(GDI)]
   public static partial nint CreateSolidBrush(uint color);

   [LibraryImport(COMMON_CONTROLS)]
   public static partial nint ImageList_Create(int w, int h, uint flags, int count, int growth);

   [LibraryImport(COMMON_CONTROLS)]
   public static partial int ImageList_AddMasked(nint images, nint bitmap, uint mask_color);

   [LibraryImport(COMMON_CONTROLS)]
   public static partial int ImageList_Destroy(nint images);

   // -- the system's dialogs --------------------------------------------------------------------------------------

   [LibraryImport(COMMON_DIALOGS)]
   public static partial int GetOpenFileNameW(ref FileDialog dialog);

   [LibraryImport(COMMON_DIALOGS)]
   public static partial int ChooseColorW(ref ColorDialog dialog);

   [LibraryImport(COMMON_DIALOGS)]
   public static partial int GetSaveFileNameW(ref FileDialog dialog);

   [LibraryImport(SHELL)]
   public static partial nint SHBrowseForFolderW(ref FolderDialog dialog);

   [LibraryImport(SHELL)]
   public static partial int SHGetPathFromIDListW(nint item, char* path);

   [LibraryImport(OLE)]
   public static partial void CoTaskMemFree(nint memory);

   // -- other programs, sound and the clipboard --------------------------------------------------------------------

   [LibraryImport(SHELL, StringMarshalling = StringMarshalling.Utf16)]
   public static partial nint ShellExecuteW(nint owner, string? action, string target, string? arguments,
                                            string? folder, int how);

   [LibraryImport(SOUND)]
   public static partial int waveOutOpen(out nint device, uint which, WaveFormat* format, nint callback, nint data,
                                         uint flags);

   [LibraryImport(SOUND)]
   public static partial int waveOutPrepareHeader(nint device, WaveBlock* block, uint block_size);

   [LibraryImport(SOUND)]
   public static partial int waveOutWrite(nint device, WaveBlock* block, uint block_size);

   [LibraryImport(SOUND)]
   public static partial int waveOutReset(nint device);

   [LibraryImport(SOUND)]
   public static partial int waveOutUnprepareHeader(nint device, WaveBlock* block, uint block_size);

   [LibraryImport(SOUND)]
   public static partial int waveOutClose(nint device);

   [LibraryImport(USER)]
   public static partial int OpenClipboard(nint owner);

   [LibraryImport(USER)]
   public static partial int EmptyClipboard();

   [LibraryImport(USER)]
   public static partial int CloseClipboard();

   [LibraryImport(USER)]
   public static partial nint SetClipboardData(uint format, nint memory);

   [LibraryImport(KERNEL)]
   public static partial nint GlobalAlloc(uint flags, nuint bytes);

   [LibraryImport(KERNEL)]
   public static partial void* GlobalLock(nint memory);

   [LibraryImport(KERNEL)]
   public static partial int GlobalUnlock(nint memory);
}
