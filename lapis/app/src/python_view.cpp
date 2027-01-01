#include "python_view.h"

#include "form_view.h"

#include <KPageWidget>
#include <KPageWidgetItem>

#include <QAbstractItemView>
#include <QElapsedTimer>
#include <QHelpEvent>
#include <QIcon>
#include <QLineEdit>
#include <QScrollArea>
#include <QToolTip>
#include <QVBoxLayout>

namespace lapis
{

namespace
{

/// For the times in the performance report.
constexpr double NANOSECONDS_PER_MILLISECOND = 1e6;

} // namespace

PythonView::PythonView(Studio& studio, QWidget* parent) : PageArea(parent), studio(studio), pages(new KPageWidget(this))
{
   auto* const layout = new QVBoxLayout(this);
   layout->setContentsMargins(0, 0, 0, 0);
   layout->addWidget(pages);
   const ::rust::Vec<PageData> names = studio.pages();
   pages->setFaceType(names.size() > 1 ? KPageView::List : KPageView::Plain);

   for (const PageData& page : names)
   {
      auto* const form = new FormView(studio, true, pages);
      // A page that needs more room than a small window has scrolls as a whole.
      auto* const area = new QScrollArea(pages);
      area->setFrameShape(QFrame::NoFrame);
      area->setWidgetResizable(true);
      area->setWidget(form);
      auto* const item = new KPageWidgetItem(area, page.title);
      item->setHeaderVisible(false);
      item->setIcon(page_icon(page.id));
      pages->addPage(item);
      items.append(item);
      forms.append(form);
   }

   // A handful of pages needs no search.
   for (QLineEdit* const line : pages->findChildren<QLineEdit*>())
   {
      line->hide();
   }

   // The list of the pages has no tips of its own.
   if (page_list = pages->findChild<QAbstractItemView*>(); page_list != nullptr)
   {
      page_list->viewport()->installEventFilter(this);
   }

   connect(pages, &KPageWidget::currentPageChanged, this, [this](KPageWidgetItem* item)
   {
      const auto index = static_cast<int>(items.indexOf(item));

      if (index >= 0 && index != this->studio.current_page())
      {
         this->studio.show_page(index);
      }
   });
}

void PythonView::show_labels(const ::rust::Vec<PageData>& labels)
{
   tips.clear();

   for (qsizetype index = 0; index < items.size(); index++)
   {
      const PageData& label = labels[static_cast<size_t>(index)];
      tips.append(label.tip);

      if (items[index]->name() != label.title)
      {
         items[index]->setName(label.title);
      }
   }
}

void PythonView::show_pages()
{
   const int page = studio.current_page();
   const ::rust::Vec<PageData> labels = studio.pages();
   show_labels(labels);
   pages->setCurrentPage(items[page]);
   const ::rust::Vec<ElementData> form = studio.form();
   QElapsedTimer passed;
   passed.start();
   forms[page]->show_form(form);
   studio.note_call(labels[static_cast<size_t>(page)].id + QStringLiteral(": show the form's controls"),
                    static_cast<double>(passed.nsecsElapsed()) / NANOSECONDS_PER_MILLISECOND);
}

void PythonView::commit()
{
   forms[studio.current_page()]->commit();
}

void PythonView::follow_mouse(const ::rust::Vec<ElementData>& elements)
{
   forms[studio.current_page()]->update_values(elements);
}

bool PythonView::eventFilter(QObject* watched, QEvent* event)
{
   if (event->type() == QEvent::ToolTip && page_list != nullptr && watched == page_list->viewport())
   {
      const auto* const help = static_cast<const QHelpEvent*>(event);
      QToolTip::showText(help->globalPos(), tips.value(page_list->indexAt(help->pos()).row()), page_list);
      return true;
   }

   return PageArea::eventFilter(watched, event);
}

} // namespace lapis
