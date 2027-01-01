/// @file
/// The application's icons: vector pictures from its resources (icons.rdef), drawn at the size that fits the font.
#pragma once

#include <memory>
#include <string_view>

#include <Bitmap.h>
#include <Button.h>

namespace jasper::app
{

/// Draws an icon.
/// @param name  its name in the resources
/// @param size  width and height at the system's default font size; it grows with the font
/// @return the picture, or nothing where there is no such icon
std::unique_ptr<BBitmap> draw_icon(std::string_view name, int32 size);

/// Size of the icons on buttons.
inline constexpr int32 kButtonIcon = 16;

/// Gives a button an icon beside its label, or takes it away where there is none of that name.
void show_icon(BButton& button, std::string_view name, int32 size = kButtonIcon);

} // namespace jasper::app
