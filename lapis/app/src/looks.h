/// @file
/// How the core's tones and marks look in KDE's colors.

#pragma once

#include "studio_bridge/src/lib.cxxqt.h"

#include <QBrush>
#include <QTextCharFormat>
#include <QTextLayout>

namespace lapis
{

/// The color of a text; without a style for a plain one, which keeps the usual color.
QBrush brush_of(RowTone tone);

/// The look of a part of a source text.
QTextCharFormat format_of(MarkKind kind);

/// The looks of a short text's marked parts.
/// @param marks   the parts
/// @param length  the text's length; what is beyond it is left out
QList<QTextLayout::FormatRange> formats_of(const ::rust::Vec<MarkData>& marks, int length);

} // namespace lapis
