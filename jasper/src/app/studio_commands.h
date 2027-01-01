/// @file
/// The messages by which the windows' menus reach the main window.
#pragma once

#include <SupportDefs.h>

namespace jasper::app
{

inline constexpr uint32 kChooseFile = 'jOpn';
inline constexpr uint32 kNewGame = 'jNew';
inline constexpr uint32 kOpenSample = 'jSam';
inline constexpr uint32 kAddWorld = 'jAdd';
inline constexpr uint32 kViewData = 'jDat';
inline constexpr uint32 kSave = 'jSav';
inline constexpr uint32 kSavePage = 'jSvP';
inline constexpr uint32 kShowPage = 'jShw';
inline constexpr uint32 kShowProject = 'jPrj';
inline constexpr uint32 kSetView = 'jVew';

/// Shows a window again after what it shows has changed.
inline constexpr uint32 kRefresh = 'jRef';

/// An entry of a page's own menus was used.
inline constexpr uint32 kMenuUsed = 'jMnu';

/// Field with the number of a menu entry, a page or a view.
inline constexpr const char* kEntry = "entry";

} // namespace jasper::app
