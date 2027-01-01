/// @file
/// The core's questions as dialogs.

#pragma once

#include "studio_bridge/src/lib.cxxqt.h"

class QWidget;

namespace lapis
{

/// Shows a question over a window and passes the answer on. Returns at once; the dialog goes away by itself.
/// @param studio    the window's state
/// @param question  the question
/// @param parent    the window
void ask(Studio& studio, const QuestionData& question, QWidget* parent);

} // namespace lapis
