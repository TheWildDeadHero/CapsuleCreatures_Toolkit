#include "native/native_view.h"

#include "native/place_view.h"

#include <QElapsedTimer>
#include <QStackedWidget>
#include <QVBoxLayout>

namespace lapis
{

namespace
{

/// For the times in the performance report.
constexpr double NANOSECONDS_PER_MILLISECOND = 1e6;

} // namespace

NativeView::NativeView(Studio& studio, QWidget* parent)
   : PageArea(parent), studio(studio), stack(new QStackedWidget(this))
{
   auto* const layout = new QVBoxLayout(this);
   layout->setContentsMargins(0, 0, 0, 0);
   layout->addWidget(stack);
}

PlaceView* NativeView::front() const
{
   return static_cast<PlaceView*>(stack->currentWidget());
}

QString NativeView::help() const
{
   return help_text;
}

void NativeView::show_pages()
{
   const QString place = studio.place();
   const LayoutData layout = studio.layout();
   QElapsedTimer passed;
   passed.start();
   PlaceView*& view = places[place];

   if (view == nullptr)
   {
      view = new PlaceView(studio, place, stack);
      stack->addWidget(view);
   }

   help_text = layout.help;
   view->show_layout(layout);
   stack->setCurrentWidget(view);
   studio.note_call(place + QStringLiteral(": show the form's controls"),
                    static_cast<double>(passed.nsecsElapsed()) / NANOSECONDS_PER_MILLISECOND);
}

void NativeView::commit()
{
   if (PlaceView* const view = front(); view != nullptr)
   {
      view->commit();
   }
}

void NativeView::follow_mouse(const ::rust::Vec<ElementData>& elements)
{
   if (PlaceView* const view = front(); view != nullptr)
   {
      view->update_values(elements);
   }
}

} // namespace lapis
