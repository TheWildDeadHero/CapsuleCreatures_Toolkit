/// @file
/// What a form keeps of each element it shows.

#pragma once

#include "form_view.h"

#include <QVBoxLayout>

class QLabel;
class QSpacerItem;

namespace lapis
{

/// Whether an element's label stands beside its control.
bool has_side_label(const ElementData& element);

/// What a control is made for: while it is the same, the control is used again.
QString signature_of(const ElementData& element);

/// Whether an element holds others.
bool is_container(ElementKind kind);

/// A column that asks for more height only if something in it is to have it. The space below its last element takes
/// what is left where it got more.
class ColumnLayout : public QVBoxLayout
{
public:
   using QVBoxLayout::QVBoxLayout;

   Qt::Orientations expandingDirections() const override
   {
      return QVBoxLayout::expandingDirections().setFlag(Qt::Vertical, fills);
   }

   bool fills = false;
};

/// An element's control.
struct FormView::Node
{
   QString id;
   ElementKind kind{};
   QString signature;
   QWidget* widget = nullptr;

   /// The label beside the control, if it has one.
   QLabel* label = nullptr;

   /// Whether the label is empty: it only puts the control in line with those that have one.
   bool is_padded = false;

   /// Whether it stands in one of several columns, which have their own widths.
   bool is_in_columns = false;

   /// The widget that holds the elements inside (the control itself, or what it scrolls).
   QWidget* body = nullptr;

   /// The value shown last.
   QString value;

   /// Shows an element's value. The second value tells that the user is typing and the page knows no other text: then
   /// what is typed stays.
   std::function<void(const ElementData&, bool)> update;

   /// The value the control holds now.
   std::function<QString()> read;

   /// The elements inside, in order, and what they were arranged for.
   std::vector<std::unique_ptr<Node>> children;
   QStringList structure;

   /// Whether it is a source text of one line.
   bool is_single = false;

   /// Whether the page is told about Enter in a line, and about Ctrl+Enter in lines.
   bool takes_enter = false;

   /// What a column has below its last element, for the height that none of them takes.
   QSpacerItem* rest = nullptr;

   /// Whether its value is grayed: it is only there by default.
   bool is_default = false;

   /// Whether there is room around the elements inside.
   bool has_margins = false;
};

} // namespace lapis
