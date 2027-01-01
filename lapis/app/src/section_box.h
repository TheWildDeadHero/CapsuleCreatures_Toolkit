/// @file
/// A header that opens and closes what is under it.

#pragma once

#include <QWidget>

class QToolButton;

namespace lapis
{

/// A section of a form. Other than KCollapsibleGroupBox it takes the height that is left when its content does.
class SectionBox : public QWidget
{
   Q_OBJECT

public:
   /// @param parent  parent widget
   explicit SectionBox(QWidget* parent);

   void set_title(const QString& title);

   /// Opens or closes the section without telling.
   void set_open(bool is_open);

   /// The widget that holds what is in the section.
   QWidget* body() const;

Q_SIGNALS:
   /// The user opened or closed the section.
   void toggled(bool is_open);

private:
   QToolButton* const header;
   QWidget* const content;
};

} // namespace lapis
