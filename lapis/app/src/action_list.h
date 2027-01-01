/// @file
/// A list with what can be done to it, in the desktop's own view.

#pragma once

#include "studio_bridge/src/lib.cxxqt.h"

#include <QHash>
#include <QStringList>
#include <QWidget>

class QToolButton;

namespace lapis
{

class FlowLayout;
class RowList;

/// Shows an element's rows below a strip of buttons for its actions. The list's context menu and keys do the same.
class ActionList : public QWidget
{
   Q_OBJECT

public:
   /// @param studio  the window's state
   /// @param id      the element's name on its page
   /// @param parent  parent widget
   ActionList(Studio& studio, const QString& id, QWidget* parent);

   /// Shows an element's rows and actions.
   void show_list(const ElementData& element);

   /// The list.
   const RowList& rows() const;

private:
   /// Makes the buttons.
   void build(const ::rust::Vec<MenuData>& actions);

   /// Shows an action's state on its button.
   static void show_action(QToolButton& button, const MenuData& action);

   /// Adds a button to the strip.
   QToolButton* add_button();

   Studio& studio;
   QWidget* const strip;
   FlowLayout* const buttons;
   RowList* const list;
   QStringList structure;

   /// The buttons by the actions' names.
   QHash<QString, QToolButton*> known;

   /// Opens what can be added, where that are several things.
   QToolButton* adder = nullptr;
};

} // namespace lapis
