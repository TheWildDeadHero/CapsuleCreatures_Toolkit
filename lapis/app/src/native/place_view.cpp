#include "native/place_view.h"

#include "form_view.h"
#include "scroll_column.h"

#include <KConfigGroup>
#include <KSharedConfig>

#include <QDockWidget>
#include <QFrame>
#include <QMainWindow>
#include <QScrollArea>
#include <QStyle>
#include <QVBoxLayout>

#include <algorithm>

namespace lapis
{

namespace
{

/// Height a panel at the bottom starts with, pixels.
constexpr int BOTTOM_HEIGHT = 180;

/// The settings of the places' panels.
const QString GROUP = QStringLiteral("Panels");

KConfigGroup settings()
{
   return KSharedConfig::openConfig()->group(GROUP);
}

/// The name of a place in the settings. Places join their names with a mark that can't be written there.
QString setting_of(const QString& place)
{
   constexpr QChar PART_MARK(0x1F);
   return QString(place).replace(PART_MARK, QLatin1Char('/'));
}

Qt::DockWidgetArea area_of(PaneDock dock)
{
   switch (dock)
   {
   case PaneDock::Start:
      return Qt::LeftDockWidgetArea;

   case PaneDock::End:
      return Qt::RightDockWidgetArea;

   default:
      return Qt::BottomDockWidgetArea;
   }
}

} // namespace

PlaceView::PlaceView(Studio& studio, const QString& place, QWidget* parent)
   : QWidget(parent), studio(studio), place(place), strip(new QWidget(this)), tools(make_form(strip)),
     inside(new QMainWindow(this))
{
   auto* const across = new QVBoxLayout(strip);
   const int margin = style()->pixelMetric(QStyle::PM_ToolBarItemMargin, nullptr, this) +
                      style()->pixelMetric(QStyle::PM_ToolBarFrameWidth, nullptr, this);
   across->setContentsMargins(margin, margin, margin, 0);
   across->addWidget(tools);
   auto* const line = new QFrame(strip);
   line->setFrameShape(QFrame::HLine);
   across->addWidget(line);

   // A main window inside the window holds the panels: only it lets the user move them.
   inside->setWindowFlags(Qt::Widget);
   inside->setDockOptions(QMainWindow::AnimatedDocks | QMainWindow::AllowNestedDocks | QMainWindow::AllowTabbedDocks);

   // The panels at the sides go down to the bottom; what is below belongs to what is edited.
   inside->setCorner(Qt::BottomLeftCorner, Qt::LeftDockWidgetArea);
   inside->setCorner(Qt::BottomRightCorner, Qt::RightDockWidgetArea);

   auto* const middle = new QWidget(inside);
   main = make_form(middle);
   foot = make_form(middle);
   auto* const column = new QVBoxLayout(middle);
   column->setContentsMargins(0, 0, 0, 0);
   column->setSpacing(0);
   auto* const area = new QScrollArea(middle);
   area->setFrameShape(QFrame::NoFrame);
   area->setWidgetResizable(true);
   area->setWidget(main);
   column->addWidget(area, 1);
   column->addWidget(foot);
   const int edge = style()->pixelMetric(QStyle::PM_LayoutLeftMargin, nullptr, this);
   foot->setContentsMargins(edge, 0, edge, 0);
   inside->setCentralWidget(middle);

   auto* const layout = new QVBoxLayout(this);
   layout->setContentsMargins(0, 0, 0, 0);
   layout->setSpacing(0);
   layout->addWidget(strip);
   layout->addWidget(inside, 1);
}

PlaceView::~PlaceView()
{
   save_panels();
}

FormView* PlaceView::make_form(QWidget* parent) const
{
   auto* const form = new FormView(studio, true, parent);
   form->use_native_layout();
   return form;
}

QList<QDockWidget*> PlaceView::panels() const
{
   QList<QDockWidget*> found;
   std::transform(known.begin(), known.end(), std::back_inserter(found), [](const Panel& panel) { return panel.widget; });
   return found;
}

void PlaceView::save_panels() const
{
   if (!known.empty())
   {
      settings().writeEntry(setting_of(place), inside->saveState());
   }
}

void PlaceView::place_panels()
{
   for (const PaneDock dock : {PaneDock::Start, PaneDock::End, PaneDock::Bottom})
   {
      QList<QDockWidget*> beside;
      QList<int> sizes;

      for (const Panel& panel : known)
      {
         if (panel.dock == dock)
         {
            inside->addDockWidget(area_of(dock), panel.widget, Qt::Vertical);
            panel.widget->setVisible(true);
            beside.append(panel.widget);
            sizes.append(dock == PaneDock::Bottom ? BOTTOM_HEIGHT : panel.width);
         }
      }

      if (!beside.isEmpty())
      {
         inside->resizeDocks(beside, sizes, dock == PaneDock::Bottom ? Qt::Vertical : Qt::Horizontal);

         // Panels below each other share the height.
         if (dock != PaneDock::Bottom)
         {
            inside->resizeDocks(beside, QList<int>(beside.size(), inside->height()), Qt::Vertical);
         }
      }
   }
}

void PlaceView::reset_panels()
{
   for (const Panel& panel : known)
   {
      inside->removeDockWidget(panel.widget);
   }

   place_panels();
}

void PlaceView::build_panels(const ::rust::Vec<PaneData>& panes)
{
   save_panels();
   std::vector<Panel> old = std::exchange(known, {});

   for (const PaneData& pane : panes)
   {
      const auto kept = std::find_if(old.begin(), old.end(), [&pane](const Panel& panel) { return panel.id == pane.id; });

      if (kept != old.end())
      {
         known.push_back(*kept);
         old.erase(kept);
         continue;
      }

      auto* const dock = new QDockWidget(inside);
      dock->setObjectName(pane.id);
      // A panel that floats would stay when the user goes to another place.
      dock->setFeatures(QDockWidget::DockWidgetClosable | QDockWidget::DockWidgetMovable);
      FormView* const form = make_form(dock);
      // A panel is never narrower than what it holds.
      auto* const area = new ScrollColumn(dock);
      area->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
      area->setFrameShape(QFrame::NoFrame);
      area->setWidgetResizable(true);
      area->setWidget(form);
      dock->setWidget(area);
      known.push_back(Panel{pane.id, pane.dock, pane.width, dock, form});
   }

   for (const Panel& gone : old)
   {
      delete gone.widget;
   }

   place_panels();

   if (const QByteArray places = settings().readEntry(setting_of(place), QByteArray()); !places.isEmpty())
   {
      inside->restoreState(places);
   }
}

void PlaceView::show_layout(const LayoutData& layout)
{
   const bool is_same = std::equal(known.begin(), known.end(), layout.panes.begin(), layout.panes.end(),
                                   [](const Panel& panel, const PaneData& pane) { return panel.id == pane.id; });

   if (!is_same)
   {
      build_panels(layout.panes);
   }

   strip->setVisible(!layout.tools.empty());
   tools->show_form(layout.tools);
   main->show_form(layout.main);
   foot->setVisible(!layout.foot.empty());
   foot->show_form(layout.foot);

   for (size_t index = 0; index < known.size(); index++)
   {
      const PaneData& pane = layout.panes[index];
      known[index].widget->setWindowTitle(pane.title);
      known[index].widget->setToolTip(pane.tip);
      known[index].form->show_form(pane.form);
   }
}

void PlaceView::commit()
{
   tools->commit();
   main->commit();
   foot->commit();
   std::for_each(known.begin(), known.end(), [](const Panel& panel) { panel.form->commit(); });
}

void PlaceView::update_values(const ::rust::Vec<ElementData>& elements)
{
   tools->update_values(elements);
   main->update_values(elements);
   foot->update_values(elements);
   std::for_each(known.begin(), known.end(), [&elements](const Panel& panel) { panel.form->update_values(elements); });
}

} // namespace lapis
