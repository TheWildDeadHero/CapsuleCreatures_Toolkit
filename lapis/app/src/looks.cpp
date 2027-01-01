#include "looks.h"

#include <KColorScheme>

#include <algorithm>

namespace lapis
{

QBrush brush_of(RowTone tone)
{
   // Reading the scheme takes longer than all the rest of a row.
   if (tone == RowTone::Plain)
   {
      return {};
   }

   const KColorScheme colors(QPalette::Active, KColorScheme::View);

   switch (tone)
   {
   case RowTone::Faint:
      return colors.foreground(KColorScheme::InactiveText);

   case RowTone::Problem:
      return colors.foreground(KColorScheme::NegativeText);

   case RowTone::Warning:
      return colors.foreground(KColorScheme::NeutralText);

   case RowTone::Good:
      return colors.foreground(KColorScheme::PositiveText);

   default:
      return {};
   }
}

QTextCharFormat format_of(MarkKind kind)
{
   const KColorScheme colors(QPalette::Active, KColorScheme::View);
   QTextCharFormat format;

   switch (kind)
   {
   case MarkKind::Keyword:
      format.setForeground(colors.foreground(KColorScheme::ActiveText));
      format.setFontWeight(QFont::Bold);
      break;

   case MarkKind::Name:
      format.setForeground(colors.foreground(KColorScheme::LinkText));
      break;

   case MarkKind::Text:
      format.setForeground(colors.foreground(KColorScheme::PositiveText));
      break;

   case MarkKind::Number:
      format.setForeground(colors.foreground(KColorScheme::VisitedText));
      break;

   case MarkKind::Comment:
      format.setForeground(colors.foreground(KColorScheme::InactiveText));
      format.setFontItalic(true);
      break;

   case MarkKind::Problem:
      format.setUnderlineStyle(QTextCharFormat::WaveUnderline);
      format.setUnderlineColor(colors.foreground(KColorScheme::NegativeText).color());
      format.setBackground(colors.background(KColorScheme::NegativeBackground));
      break;

   case MarkKind::Warning:
      format.setUnderlineStyle(QTextCharFormat::WaveUnderline);
      format.setUnderlineColor(colors.foreground(KColorScheme::NeutralText).color());
      break;
   }

   return format;
}

QList<QTextLayout::FormatRange> formats_of(const ::rust::Vec<MarkData>& marks, int length)
{
   QList<QTextLayout::FormatRange> found;

   for (const MarkData& mark : marks)
   {
      if (const int end = std::min(mark.start + mark.length, length); mark.start < end)
      {
         found.append({mark.start, end - mark.start, format_of(mark.kind)});
      }
   }

   return found;
}

} // namespace lapis
