/// @file
/// The settings of the Studio.

#pragma once

#include <QString>

#include <functional>

class QWidget;

namespace lapis
{

/// Opens the settings.
/// @param view    the view the window is shown in
/// @param parent  the window
/// @param chosen  called with the view the user chose, when they take it
void configure(const QString& view, QWidget* parent, const std::function<void(const QString&)>& chosen);

} // namespace lapis
