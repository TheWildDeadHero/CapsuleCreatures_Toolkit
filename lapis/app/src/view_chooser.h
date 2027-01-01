/// @file
/// The choice between the views of the Studio.

#pragma once

#include <QWidget>

class QAbstractButton;
class QButtonGroup;

namespace lapis
{

/// The names of the views in the settings and in the core.
inline const QString NATIVE_VIEW = QStringLiteral("native");
inline const QString PYTHON_VIEW = QStringLiteral("python");

/// Two cards with a drawing of each view; one is chosen.
class ViewChooser : public QWidget
{
   Q_OBJECT

public:
   /// @param chosen  the view that is chosen at first
   /// @param parent  parent widget
   ViewChooser(const QString& chosen, QWidget* parent);

   /// The name of the chosen view.
   QString chosen() const;

Q_SIGNALS:
   /// The user chose the other view.
   void changed();

private:
   QButtonGroup* const cards;
};

/// What stands in the window before a view was chosen for the first time.
class WelcomePage : public QWidget
{
   Q_OBJECT

public:
   explicit WelcomePage(QWidget* parent);

Q_SIGNALS:
   /// The user starts with a view.
   void started(const QString& view);

protected:
   void keyPressEvent(QKeyEvent* event) override;

private:
   ViewChooser* const chooser;
};

} // namespace lapis
