#include "action_list.h"

#include "flow_layout.h"
#include "role_icons.h"
#include "row_list.h"

#include <KLocalizedString>

#include <QMenu>
#include <QToolButton>
#include <QVBoxLayout>

#include <algorithm>

namespace lapis
{

ActionList::ActionList(Studio& studio, const QString& id, QWidget* parent)
   : QWidget(parent), studio(studio), strip(new QWidget(this)), buttons(new FlowLayout(strip)),
     list(new RowList(studio, id, this))
{
   auto* const layout = new QVBoxLayout(this);
   layout->setContentsMargins(0, 0, 0, 0);
   layout->setSpacing(0);
   layout->addWidget(strip);
   layout->addWidget(list, 1);
   setFocusProxy(list);

   if (list->focusPolicy() == Qt::WheelFocus)
   {
      list->setFocusPolicy(Qt::StrongFocus);
   }
}

const RowList& ActionList::rows() const
{
   return *list;
}

QToolButton* ActionList::add_button()
{
   auto* const button = new QToolButton(strip);
   button->setAutoRaise(true);
   buttons->addWidget(button);
   button->show();
   return button;
}

void ActionList::build(const ::rust::Vec<MenuData>& actions)
{
   qDeleteAll(strip->findChildren<QToolButton*>(Qt::FindDirectChildrenOnly));
   known.clear();
   adder = nullptr;
   const auto adds = std::count_if(actions.begin(), actions.end(),
                                   [](const MenuData& action) { return action.role == ActionRole::Add; });

   for (const MenuData& action : actions)
   {
      // Several things to add share a button.
      if (action.role == ActionRole::Add && adds > 1)
      {
         if (adder == nullptr)
         {
            adder = add_button();
            adder->setIcon(icon_of(ActionRole::Add));
            adder->setToolTip(name_of(ActionRole::Add));
            adder->setAccessibleName(name_of(ActionRole::Add));
            adder->setPopupMode(QToolButton::InstantPopup);
            adder->setMenu(new QMenu(adder));
         }

         continue;
      }

      QToolButton* const button = add_button();
      connect(button, &QToolButton::clicked, this, [this, id = action.id] { studio.press(id); });
      known.insert(action.id, button);
   }
}

void ActionList::show_action(QToolButton& button, const MenuData& action)
{
   button.setText(action.label);
   button.setAccessibleName(action.label);
   button.setEnabled(action.enabled);

   if (action.role != ActionRole::None)
   {
      button.setIcon(icon_of(action.role));
      const QString keys = RowList::keys_of(action.role).toString(QKeySequence::NativeText);
      const QString name = keys.isEmpty() ? action.label : i18nc("a command and its keys", "%1 (%2)", action.label, keys);
      button.setToolTip(action.tip.isEmpty() ? name : name + QLatin1Char('\n') + action.tip);
   }
   else
   {
      button.setToolButtonStyle(Qt::ToolButtonTextOnly);
      button.setToolTip(action.tip);
   }
}

void ActionList::show_list(const ElementData& element)
{
   QStringList wanted;

   for (const MenuData& action : element.items)
   {
      wanted.append(action.id);
   }

   if (wanted != structure)
   {
      structure = wanted;
      build(element.items);
   }

   if (adder != nullptr)
   {
      adder->menu()->clear();
   }

   bool can_add = false;

   for (const MenuData& action : element.items)
   {
      if (QToolButton* const button = known.value(action.id); button != nullptr)
      {
         show_action(*button, action);
      }
      else if (adder != nullptr)
      {
         QAction* const entry = adder->menu()->addAction(action.label);
         entry->setEnabled(action.enabled);
         entry->setToolTip(action.tip);
         connect(entry, &QAction::triggered, this, [this, id = action.id] { studio.press(id); });
         can_add = can_add || action.enabled;
      }
   }

   if (adder != nullptr)
   {
      adder->setEnabled(can_add);
   }

   list->set_actions(element.items);
   list->show_rows(element);
}

} // namespace lapis
