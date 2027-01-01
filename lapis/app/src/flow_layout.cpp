#include "flow_layout.h"

#include <QLabel>
#include <QStyle>

#include <algorithm>

namespace lapis
{

namespace
{

/// Largest height of a line of fields, pixels.
constexpr int HIGHEST_FIELD = 72;

/// Sides of a text that have a margin: left and right.
constexpr int OPPOSITE_SIDES = 2;

/// The size an item gets where there is room for it. A text that may wrap does so only where its line has no room.
QSize wanted_size(const QLayoutItem& item, int room)
{
   if (item.isEmpty())
   {
      return {0, 0};
   }

   const auto* const label = qobject_cast<const QLabel*>(const_cast<QLayoutItem&>(item).widget());

   if (label == nullptr || !label->wordWrap())
   {
      // Rows in a row wrap as well where they are too wide.
      const QSize size = item.sizeHint();
      return size.width() > room && item.hasHeightForWidth() ? QSize(room, item.heightForWidth(room)) : size;
   }

   const QMargins around = label->contentsMargins();
   const int text = label->fontMetrics().size(Qt::TextExpandTabs, label->text()).width() + 1;
   const int width = std::min(text + around.left() + around.right() + OPPOSITE_SIDES * label->margin(), std::max(room, 1));
   return {width, label->heightForWidth(width)};
}

/// Whether an item is the label of the one after it: they are never parted.
bool is_label_of(const QLayoutItem& item, const QLayoutItem& after)
{
   const auto* const label = qobject_cast<const QLabel*>(const_cast<QLayoutItem&>(item).widget());
   return label != nullptr && label->buddy() != nullptr && label->buddy() == const_cast<QLayoutItem&>(after).widget();
}

} // namespace

FlowLayout::FlowLayout(QWidget* parent) : QLayout(parent)
{
   setContentsMargins(0, 0, 0, 0);
}

void FlowLayout::addItem(QLayoutItem* item)
{
   items.emplace_back(item);
}

int FlowLayout::count() const
{
   return static_cast<int>(items.size());
}

QLayoutItem* FlowLayout::itemAt(int index) const
{
   return index >= 0 && index < count() ? items[static_cast<size_t>(index)].get() : nullptr;
}

QLayoutItem* FlowLayout::takeAt(int index)
{
   if (itemAt(index) == nullptr)
   {
      return nullptr;
   }

   // The caller owns the item from here on, as QLayout asks for.
   const auto place = items.begin() + index;
   QLayoutItem* const taken = place->release();
   items.erase(place);
   return taken;
}

Qt::Orientations FlowLayout::expandingDirections() const
{
   const bool is_high = std::any_of(items.begin(), items.end(), [](const auto& item)
   {
      return !item->isEmpty() && item->expandingDirections().testFlag(Qt::Vertical);
   });
   return is_high ? Qt::Vertical : Qt::Orientations();
}

bool FlowLayout::hasHeightForWidth() const
{
   return true;
}

int FlowLayout::heightForWidth(int width) const
{
   return arrange(QRect(0, 0, width, 0), false);
}

QSize FlowLayout::minimumSize() const
{
   QSize size;

   for (const auto& item : items)
   {
      size = size.expandedTo(item->minimumSize());
   }

   return size;
}

QSize FlowLayout::sizeHint() const
{
   int width = 0;
   int height = 0;

   for (const auto& item : items)
   {
      width += item->sizeHint().width() + (width > 0 ? spacing() : 0);
      height = std::max(height, item->sizeHint().height());
   }

   return {width, height};
}

void FlowLayout::setGeometry(const QRect& rect)
{
   QLayout::setGeometry(rect);
   arrange(rect, true);
}

int FlowLayout::arrange(const QRect& rect, bool is_real) const
{
   const int gap = std::max(spacing(), 0);
   int y = rect.y();
   size_t next = 0;

   while (next < items.size())
   {
      // Which items fit on this line, and how high it is.
      const size_t first = next;
      int width = 0;
      int height = 0;

      for (; next < items.size(); next++)
      {
         const QSize wanted = wanted_size(*items[next], rect.width());
         const bool has_partner = next + 1 < items.size() && is_label_of(*items[next], *items[next + 1]);
         const int partner = has_partner ? gap + wanted_size(*items[next + 1], rect.width()).width() : 0;

         if (width > 0 && width + wanted.width() + partner > rect.width() &&
             (next == first || !is_label_of(*items[next - 1], *items[next])))
         {
            break;
         }

         width += items[next]->isEmpty() ? 0 : wanted.width() + gap;
         height = std::max(height, wanted.height());
      }

      int x = rect.x();

      // What is left of the line goes to the items that grow, and a lone line takes the whole height.
      const auto grows = [this](size_t i, Qt::Orientation way)
      {
         return !items[i]->isEmpty() && items[i]->expandingDirections().testFlag(way);
      };
      int growing = 0;

      for (size_t i = first; i < next; i++)
      {
         growing += grows(i, Qt::Horizontal) ? 1 : 0;
      }

      const int extra = growing > 0 ? std::max(0, rect.width() - (width - gap)) / growing : 0;
      const int room = first == 0 && next == items.size() ? std::max(height, rect.height()) : height;

      for (size_t i = first; is_real && i < next; i++)
      {
         if (!items[i]->isEmpty())
         {
            QSize wanted = wanted_size(*items[i], rect.width());
            wanted.rwidth() += grows(i, Qt::Horizontal) ? extra : 0;
            wanted.setHeight(grows(i, Qt::Vertical) ? room : wanted.height());
            wanted.setWidth(std::min({wanted.width(), rect.width(), items[i]->maximumSize().width()}));
            const QRect place(QPoint(x, y), QSize(wanted.width(), std::max(height, wanted.height())));
            // Fields stand on one line; beside a list or a group everything starts at the top.
            const Qt::Alignment height_way = height > HIGHEST_FIELD ? Qt::AlignTop : Qt::AlignVCenter;
            items[i]->setGeometry(QStyle::alignedRect(Qt::LeftToRight, Qt::AlignLeft | height_way, wanted, place));
            x += wanted.width() + gap;
         }
      }

      y += height + (next < items.size() ? gap : 0);
   }

   return y - rect.y();
}

} // namespace lapis
