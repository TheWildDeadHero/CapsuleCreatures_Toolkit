/// @file
/// The breeze icons for what buttons and tools do.

#pragma once

#include "studio_bridge/src/lib.cxxqt.h"

class QAbstractButton;
class QIcon;

namespace lapis
{

/// The icon for what a button or a tool does; none where it has no role.
QIcon icon_of(ActionRole role);

/// What a role is called, for a button that shows its icon only.
QString name_of(ActionRole role);

/// Gives a button its text, and in the desktop's own view its icon. A label that is only a sign, such as "..." or
/// "|<", and those of the painting tools give way to the icon.
void show_role(QAbstractButton& button, const ElementData& element);

} // namespace lapis
