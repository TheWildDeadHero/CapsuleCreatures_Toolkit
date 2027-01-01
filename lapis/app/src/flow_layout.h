/// @file
/// A layout that puts widgets beside each other and wraps them.

#pragma once

#include <QLayout>
#include <QList>

#include <memory>
#include <vector>

namespace lapis
{

/// Puts widgets beside each other, on a new line where there is no more room.
class FlowLayout : public QLayout
{
public:
   /// @param parent  the widget laid out
   explicit FlowLayout(QWidget* parent);

   void addItem(QLayoutItem* item) override;
   int count() const override;
   QLayoutItem* itemAt(int index) const override;
   QLayoutItem* takeAt(int index) override;
   Qt::Orientations expandingDirections() const override;
   bool hasHeightForWidth() const override;
   int heightForWidth(int width) const override;
   QSize minimumSize() const override;
   QSize sizeHint() const override;
   void setGeometry(const QRect& rect) override;

private:
   /// Places the items.
   /// @param rect     where they go
   /// @param is_real  false: only measures
   /// @return the height they need
   int arrange(const QRect& rect, bool is_real) const;

   std::vector<std::unique_ptr<QLayoutItem>> items;
};

} // namespace lapis
