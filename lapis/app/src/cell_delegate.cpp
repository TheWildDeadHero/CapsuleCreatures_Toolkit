#include "cell_delegate.h"

#include <QApplication>
#include <QComboBox>
#include <QCompleter>
#include <QLineEdit>
#include <QPainter>
#include <QTextLayout>
#include <QTimer>

namespace lapis
{

void CellDelegate::set_columns(const ::rust::Vec<ColumnData>& wanted)
{
   columns = wanted;
}

CellKind kind_of(const QModelIndex& index)
{
   return static_cast<CellKind>(index.data(KIND_ROLE).toInt());
}

void CellDelegate::paint(QPainter* painter, const QStyleOptionViewItem& option, const QModelIndex& index) const
{
   const QVariant looks = index.data(MARKS_ROLE);

   // On the color of a chosen row only the usual text is read well.
   if (!looks.isValid() || option.state.testFlag(QStyle::State_Selected))
   {
      QStyledItemDelegate::paint(painter, option, index);
      return;
   }

   QStyleOptionViewItem cell = option;
   initStyleOption(&cell, index);
   const QStyle& style = cell.widget != nullptr ? *cell.widget->style() : *QApplication::style();
   const int margin = style.pixelMetric(QStyle::PM_FocusFrameHMargin, &cell, cell.widget) + 1;
   const QRect place =
      style.subElementRect(QStyle::SE_ItemViewItemText, &cell, cell.widget).adjusted(margin, 0, -margin, 0);
   const QString text = cell.fontMetrics.elidedText(cell.text, cell.textElideMode, place.width());
   cell.text.clear();
   style.drawControl(QStyle::CE_ItemViewItem, &cell, painter, cell.widget);

   QTextLayout layout(text, cell.font);
   layout.setFormats(looks.value<QList<QTextLayout::FormatRange>>());
   layout.beginLayout();
   QTextLine line = layout.createLine();
   line.setNumColumns(static_cast<int>(text.size()));
   layout.endLayout();
   painter->save();
   painter->setClipRect(place, Qt::IntersectClip);
   painter->setPen(cell.palette.color(QPalette::Text));
   const auto height = static_cast<int>(line.height());
   const QRect middle = QStyle::alignedRect(Qt::LeftToRight, Qt::AlignVCenter, QSize(place.width(), height), place);
   layout.draw(painter, middle.topLeft());
   painter->restore();
}

QWidget* CellDelegate::createEditor(QWidget* parent, const QStyleOptionViewItem& option,
                                    const QModelIndex& index) const
{
   const CellKind kind = kind_of(index);

   if (kind != CellKind::Choice && kind != CellKind::Suggest)
   {
      return kind == CellKind::Edit ? QStyledItemDelegate::createEditor(parent, option, index) : nullptr;
   }

   auto* const box = new QComboBox(parent);

   if (const QVariant own = index.data(KEYS_ROLE); own.isValid())
   {
      const QStringList keys = own.toStringList();
      const QStringList labels = index.data(LABELS_ROLE).toStringList();

      for (qsizetype i = 0; i < keys.size(); i++)
      {
         box->addItem(labels.value(i), keys[i]);
      }
   }
   else if (const auto column = static_cast<size_t>(index.column()); column < columns.size())
   {
      for (const Named& choice : columns[column].choices)
      {
         box->addItem(choice.text, choice.key);
      }
   }

   if (kind == CellKind::Suggest)
   {
      box->setEditable(true);
      box->setInsertPolicy(QComboBox::NoInsert);
      box->completer()->setCompletionMode(QCompleter::PopupCompletion);
      box->completer()->setFilterMode(Qt::MatchContains);
   }

   // Picking one of the options one is all there is to do.
   auto* const self = const_cast<CellDelegate*>(this);
   connect(box, &QComboBox::activated, self, [self, box]
   {
      Q_EMIT self->commitData(box);
      Q_EMIT self->closeEditor(box);
   });

   // One click opens them; where any text can stand the user may want to type instead.
   if (kind == CellKind::Choice)
   {
      QTimer::singleShot(0, box, &QComboBox::showPopup);
   }

   return box;
}

void CellDelegate::setEditorData(QWidget* editor, const QModelIndex& index) const
{
   if (kind_of(index) == CellKind::Suggest)
   {
      auto* const box = static_cast<QComboBox*>(editor);
      box->setEditText(index.data(Qt::EditRole).toString());
      box->lineEdit()->selectAll();
      return;
   }

   if (kind_of(index) != CellKind::Choice)
   {
      QStyledItemDelegate::setEditorData(editor, index);
      return;
   }

   auto* const box = static_cast<QComboBox*>(editor);
   box->setCurrentIndex(box->findData(index.data(CHOICE_ROLE)));
}

void CellDelegate::setModelData(QWidget* editor, QAbstractItemModel* model, const QModelIndex& index) const
{
   if (kind_of(index) == CellKind::Suggest)
   {
      model->setData(index, static_cast<QComboBox*>(editor)->currentText(), Qt::EditRole);
      return;
   }

   if (kind_of(index) != CellKind::Choice)
   {
      QStyledItemDelegate::setModelData(editor, model, index);
      return;
   }

   const auto* const box = static_cast<QComboBox*>(editor);

   if (box->currentIndex() >= 0 && box->currentData() != index.data(CHOICE_ROLE))
   {
      model->setData(index, box->currentData(), CHOICE_ROLE);
   }
}

} // namespace lapis
