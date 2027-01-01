#include "native/navigation.h"

#include "page_area.h"

#include <KColorScheme>
#include <KLocalizedString>

#include <QIcon>
#include <QKeyEvent>
#include <QLineEdit>
#include <QScopedValueRollback>
#include <QTreeWidget>
#include <QVBoxLayout>

#include <utility>

namespace lapis
{

namespace
{

constexpr int PLACE_ROLE = Qt::UserRole;

/// Width the sidebar asks for, pixels.
constexpr int WANTED_WIDTH = 220;

/// Side of the pages' icons, pixels.
constexpr int ICON_SIZE = 22;

/// Room around the filter, pixels.
constexpr int FILTER_MARGIN = 6;

QString place_of(const QTreeWidgetItem* item)
{
   return item == nullptr ? QString() : item->data(0, PLACE_ROLE).toString();
}

/// The page an entry belongs to.
const QTreeWidgetItem* page_of(const QTreeWidgetItem* item)
{
   return item != nullptr && item->parent() != nullptr ? item->parent() : item;
}

} // namespace

Navigation::Navigation(Studio& studio, QWidget* parent)
   : QWidget(parent), studio(studio), search(new QLineEdit(this)), tree(new QTreeWidget(this))
{
   search->setPlaceholderText(i18n("Filter…"));
   search->setAccessibleName(i18n("Filter the pages"));
   search->setClearButtonEnabled(true);
   search->installEventFilter(this);

   tree->setHeaderHidden(true);
   tree->setFrameShape(QFrame::NoFrame);
   tree->setIconSize(QSize(ICON_SIZE, ICON_SIZE));
   tree->setVerticalScrollMode(QAbstractItemView::ScrollPerPixel);
   tree->setAccessibleName(i18n("Pages"));
   // The dock is as wide as the longest entry needs; the sidebar's own color tells it from the page.
   tree->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);

   auto* const field = new QVBoxLayout;
   field->setContentsMargins(FILTER_MARGIN, FILTER_MARGIN, FILTER_MARGIN, FILTER_MARGIN);
   field->addWidget(search);
   auto* const layout = new QVBoxLayout(this);
   layout->setContentsMargins(0, 0, 0, 0);
   layout->setSpacing(0);
   layout->addLayout(field);
   layout->addWidget(tree);

   connect(search, &QLineEdit::textChanged, this, &Navigation::filter);
   connect(tree, &QTreeWidget::currentItemChanged, this, [this](const QTreeWidgetItem* item) { go_to(item); });
   connect(tree, &QTreeWidget::itemClicked, this, [this](QTreeWidgetItem* item)
   {
      // A page opens with its parts.
      if (item->childCount() > 0 && !item->isExpanded())
      {
         item->setExpanded(true);
      }
   });
}

QSize Navigation::sizeHint() const
{
   return {WANTED_WIDTH, QWidget::sizeHint().height()};
}

void Navigation::go_to(const QTreeWidgetItem* item)
{
   const QString place = place_of(item);

   if (!is_filling && !place.isEmpty() && place != front)
   {
      studio.go_to(place);
   }
}

void Navigation::start_filter()
{
   search->setFocus(Qt::ShortcutFocusReason);
   search->selectAll();
}

bool Navigation::eventFilter(QObject* watched, QEvent* event)
{
   if (watched == search && event->type() == QEvent::KeyPress)
   {
      const auto* const keys = static_cast<const QKeyEvent*>(event);

      if (keys->key() == Qt::Key_Escape && !search->text().isEmpty())
      {
         search->clear();
         return true;
      }

      if (keys->key() == Qt::Key_Return || keys->key() == Qt::Key_Enter)
      {
         if (QTreeWidgetItem* const item = best_match(search->text().trimmed()); item != nullptr)
         {
            tree->setCurrentItem(item);
            search->clear();
            tree->setFocus();
         }

         return true;
      }

      if (keys->key() == Qt::Key_Down)
      {
         tree->setFocus();
         return true;
      }
   }

   return QWidget::eventFilter(watched, event);
}

QTreeWidgetItem* Navigation::best_match(const QString& text) const
{
   if (text.isEmpty())
   {
      return nullptr;
   }

   QTreeWidgetItem* first = nullptr;
   QTreeWidgetItem* beginning = nullptr;

   for (QTreeWidgetItemIterator at(tree, QTreeWidgetItemIterator::NotHidden | QTreeWidgetItemIterator::Selectable);
        *at != nullptr; ++at)
   {
      QTreeWidgetItem* const item = *at;

      // A page with parts has no place of its own.
      if (item->childCount() > 0)
      {
         continue;
      }

      if (item->text(0).compare(text, Qt::CaseInsensitive) == 0)
      {
         return item;
      }

      if (beginning == nullptr && item->text(0).startsWith(text, Qt::CaseInsensitive))
      {
         beginning = item;
      }

      first = first == nullptr ? item : first;
   }

   return beginning != nullptr ? beginning : first;
}

void Navigation::filter(const QString& text)
{
   const QString wanted = text.trimmed();

   // Without a filter the pages are open as they were before it.
   if (!wanted.isEmpty() && !is_filtered)
   {
      open_pages.clear();

      for (int page = 0; page < tree->topLevelItemCount(); page++)
      {
         if (tree->topLevelItem(page)->isExpanded())
         {
            open_pages.append(place_of(tree->topLevelItem(page)));
         }
      }
   }

   const bool was_filtered = std::exchange(is_filtered, !wanted.isEmpty());

   for (int page = 0; page < tree->topLevelItemCount(); page++)
   {
      QTreeWidgetItem* const top = tree->topLevelItem(page);
      const bool is_page_wanted = top->text(0).contains(wanted, Qt::CaseInsensitive);
      bool has_part = false;
      QTreeWidgetItem* heading = nullptr;

      for (int part = 0; part < top->childCount(); part++)
      {
         QTreeWidgetItem* const item = top->child(part);

         // A heading shows while one of the entries below it does.
         if (place_of(item).isEmpty())
         {
            heading = item;
            heading->setHidden(true);
            continue;
         }

         const bool is_wanted = is_page_wanted || item->text(0).contains(wanted, Qt::CaseInsensitive);
         item->setHidden(!is_wanted);
         has_part = has_part || is_wanted;

         if (is_wanted && heading != nullptr)
         {
            heading->setHidden(false);
         }
      }

      top->setHidden(!is_page_wanted && !has_part);

      if (!wanted.isEmpty())
      {
         top->setExpanded(has_part);
      }
      else if (was_filtered)
      {
         top->setExpanded(open_pages.contains(place_of(top)) || top == page_of(items.value(front)));
      }
   }

   if (wanted.isEmpty())
   {
      reveal_front();
   }
}

void Navigation::build(const ::rust::Vec<PlaceData>& places)
{
   tree->clear();
   items.clear();
   QTreeWidgetItem* top = nullptr;
   QString group;

   for (const PlaceData& place : places)
   {
      if (!place.is_part)
      {
         top = new QTreeWidgetItem(tree);
         top->setIcon(0, page_icon(place.page));
         group.clear();
      }
      else if (place.group != group)
      {
         group = place.group;
         auto* const heading = new QTreeWidgetItem(top, {group});
         heading->setFlags(Qt::ItemIsEnabled);
         QFont font = tree->font();
         font.setBold(true);
         heading->setFont(0, font);
         heading->setForeground(0, KColorScheme(QPalette::Active, KColorScheme::View).foreground(KColorScheme::InactiveText));
      }

      auto* const item = place.is_part ? new QTreeWidgetItem(top) : top;
      item->setData(0, PLACE_ROLE, place.id);
      items.insert(place.id, item);
   }
}

void Navigation::show_places()
{
   const QScopedValueRollback guard(is_filling, true);
   const ::rust::Vec<PlaceData> places = studio.places();
   QStringList wanted;

   for (const PlaceData& place : places)
   {
      wanted.append(place.id + QLatin1Char('/') + place.group);
   }

   if (wanted != structure)
   {
      structure = wanted;
      build(places);
      filter(search->text());
      front.clear();
   }

   for (const PlaceData& place : places)
   {
      QTreeWidgetItem* const item = items.value(place.id);
      item->setText(0, place.is_dirty ? i18nc("a page with unsaved changes", "%1 *", place.title) : place.title);
      item->setToolTip(0, place.tip);
   }

   // The user can look at other entries while the page changes.
   if (const QString place = studio.place(); place != front)
   {
      front = place;

      if (QTreeWidgetItem* const item = items.value(place); item != nullptr)
      {
         if (item->parent() != nullptr)
         {
            item->parent()->setExpanded(true);
         }

         tree->setCurrentItem(item);
         reveal_front();
      }
   }
}

void Navigation::reveal_front()
{
   // The entries have their places only after the tree was laid out.
   QMetaObject::invokeMethod(this, [this]
   {
      if (const QTreeWidgetItem* const item = items.value(front); item != nullptr)
      {
         tree->scrollToItem(item);
      }
   }, Qt::QueuedConnection);
}

} // namespace lapis
