/// @file
/// Edits the cells of a table.

#pragma once

#include "studio_bridge/src/lib.cxxqt.h"

#include <QStyledItemDelegate>

namespace lapis
{

/// Where a cell that is picked from options keeps the option's key; its text is what the user reads.
constexpr int CHOICE_ROLE = Qt::UserRole + 1;

/// Where a cell keeps how it is changed, as a CellKind.
constexpr int KIND_ROLE = Qt::UserRole + 3;

/// Where a cell whose options are its own keeps them: their keys, and what the user reads.
constexpr int KEYS_ROLE = Qt::UserRole + 4;
constexpr int LABELS_ROLE = Qt::UserRole + 5;

/// Where a cell keeps the looks of its text's parts, if it has any.
constexpr int MARKS_ROLE = Qt::UserRole + 6;

/// How a cell is changed.
CellKind kind_of(const QModelIndex& index);

/// Makes the editor that a column's cells ask for: a line of text, or a combo box with the options. A
/// text with looks of its own is drawn with them.
class CellDelegate : public QStyledItemDelegate
{
public:
   using QStyledItemDelegate::QStyledItemDelegate;

   /// Takes the columns of the element shown.
   void set_columns(const ::rust::Vec<ColumnData>& wanted);

   void paint(QPainter* painter, const QStyleOptionViewItem& option, const QModelIndex& index) const override;
   QWidget* createEditor(QWidget* parent, const QStyleOptionViewItem& option, const QModelIndex& index) const override;
   void setEditorData(QWidget* editor, const QModelIndex& index) const override;
   void setModelData(QWidget* editor, QAbstractItemModel* model, const QModelIndex& index) const override;

private:
   ::rust::Vec<ColumnData> columns;
};

} // namespace lapis
