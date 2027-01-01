/// @file
/// See text_colors.h.
#include "asset_panels/text_colors.h"

#include <algorithm>

#include "text.h"
#include "unicode.h"

namespace jasper::text_colors
{

namespace
{

/// Marks each character a line has that the page lacks.
void mark_characters(const CodePage& page, const std::string& line, size_t start, std::vector<CodeNode::Span>& spans)
{
   std::vector<std::string> missing = page.missing_plain(line);
   size_t at = start;

   for (uint32_t point : code_points(line))
   {
      std::string character = text_of({point});

      if (std::ranges::any_of(missing,
                              [&](const std::string& lacked) { return lacked.find(character) != std::string::npos; }))
      {
         spans.push_back({at, character.size(), CodeNode::SpanKind::Error});
      }

      at += character.size();
   }
}

} // namespace

std::vector<CodeNode::Span> unmapped(const CodePage& page, const std::string& text)
{
   std::vector<CodeNode::Span> spans;
   size_t start = 0;

   for (const std::string& line : split(text, '\n'))
   {
      std::vector<CodePage::Piece> pieces = page.pieces(line);
      std::string composed;

      for (const CodePage::Piece& piece : pieces)
      {
         composed += piece.text;
      }

      // Combining marks typed apart move the places of the pieces.
      if (composed != line)
      {
         mark_characters(page, line, start, spans);
      }
      else
      {
         size_t at = start;

         for (const CodePage::Piece& piece : pieces)
         {
            if (piece.codes == nullptr)
            {
               spans.push_back({at, piece.text.size(), CodeNode::SpanKind::Error});
            }

            at += piece.text.size();
         }
      }

      start += line.size() + 1;
   }

   return spans;
}

} // namespace jasper::text_colors
