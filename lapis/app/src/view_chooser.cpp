#include "view_chooser.h"

#include <KColorScheme>
#include <KLocalizedString>
#include <KTitleWidget>

#include <QAbstractButton>
#include <QButtonGroup>
#include <QHBoxLayout>
#include <QIcon>
#include <QKeyEvent>
#include <QLabel>
#include <QPainter>
#include <QPushButton>
#include <QStyleOption>
#include <QVBoxLayout>

#include <span>

namespace lapis
{

namespace
{

/// Size of a card's drawing, and room around and below it, pixels.
constexpr QSizeF DRAWING(260, 160);
constexpr int CARD_MARGIN = 12;
constexpr int TEXT_SPACING = 6;
constexpr int SIDES = 2;

/// Lines of text below a card's name.
constexpr int TEXT_LINES = 3;

/// Corner radius of the cards and of the parts of a drawing, pixels.
constexpr qreal CARD_RADIUS = 5;
constexpr qreal PART_RADIUS = 2;

/// Width of the line around a card, and around the chosen one, pixels.
constexpr qreal LINE = 1;
constexpr qreal CHOSEN_LINE = 2;

/// How strong the colors of the drawings are.
constexpr qreal PANE_STRENGTH = 0.08;
constexpr qreal BAR_STRENGTH = 0.4;
constexpr qreal FRAME_STRENGTH = 0.25;
constexpr qreal HOVER_STRENGTH = 0.06;

/// Room between the two cards and around the welcome page's parts, pixels.
constexpr int CARD_SPACING = 18;
constexpr int PAGE_SPACING = 18;

/// What a part of a drawing stands for.
enum class Ink
{
   Pane,
   Bar,
   Chosen,
};

/// A part of a drawing, in pixels of the drawing.
struct Part
{
   QRectF place;
   Ink ink;
};

/// The Plasma view: a menu bar and a tool bar, a sidebar, a form and a panel.
constexpr Part NATIVE_PARTS[] = {
   {{8, 7, 16, 4}, Ink::Bar},     {{30, 7, 16, 4}, Ink::Bar},     {{52, 7, 16, 4}, Ink::Bar},
   {{74, 7, 16, 4}, Ink::Bar},    {{8, 18, 10, 10}, Ink::Bar},    {{23, 18, 10, 10}, Ink::Bar},
   {{44, 18, 34, 10}, Ink::Bar},  {{0, 35, 64, 125}, Ink::Pane},  {{6, 42, 52, 9}, Ink::Pane},
   {{8, 58, 40, 5}, Ink::Bar},    {{4, 69, 56, 12}, Ink::Chosen}, {{16, 88, 34, 5}, Ink::Bar},
   {{16, 101, 38, 5}, Ink::Bar},  {{8, 116, 36, 5}, Ink::Bar},    {{82, 49, 26, 5}, Ink::Bar},
   {{114, 45, 60, 12}, Ink::Pane}, {{74, 67, 34, 5}, Ink::Bar},   {{114, 63, 60, 12}, Ink::Pane},
   {{86, 85, 22, 5}, Ink::Bar},   {{114, 81, 60, 12}, Ink::Pane}, {{188, 35, 72, 125}, Ink::Pane},
   {{194, 42, 32, 5}, Ink::Bar},  {{194, 56, 60, 44}, Ink::Pane}, {{194, 108, 44, 5}, Ink::Bar},
};

/// The Python editor's: pages and tabs, and panes beside each other.
constexpr Part PYTHON_PARTS[] = {
   {{8, 7, 16, 4}, Ink::Bar},     {{30, 7, 16, 4}, Ink::Bar},      {{52, 7, 16, 4}, Ink::Bar},
   {{8, 20, 36, 11}, Ink::Chosen}, {{48, 20, 36, 11}, Ink::Pane},  {{88, 20, 36, 11}, Ink::Pane},
   {{128, 20, 36, 11}, Ink::Pane}, {{8, 38, 28, 8}, Ink::Pane},    {{40, 38, 28, 8}, Ink::Bar},
   {{72, 38, 28, 8}, Ink::Pane},  {{104, 38, 28, 8}, Ink::Pane},   {{8, 54, 60, 98}, Ink::Pane},
   {{14, 62, 40, 5}, Ink::Bar},   {{14, 75, 32, 5}, Ink::Bar},     {{14, 88, 44, 5}, Ink::Bar},
   {{76, 54, 108, 98}, Ink::Pane}, {{192, 54, 60, 98}, Ink::Pane}, {{198, 62, 34, 5}, Ink::Bar},
   {{198, 75, 46, 5}, Ink::Bar},  {{198, 88, 28, 5}, Ink::Bar},
};

QColor faded(QColor color, qreal strength)
{
   color.setAlphaF(static_cast<float>(strength));
   return color;
}

/// A view to choose: its drawing, its name and a sentence about it.
class ViewCard : public QAbstractButton
{
public:
   ViewCard(const QString& view, const QString& name, const QString& about, std::span<const Part> parts, QWidget* parent)
      : QAbstractButton(parent), view(view), about(about), parts(parts)
   {
      setCheckable(true);
      setText(name);
      setAccessibleDescription(about);
      setFocusPolicy(Qt::StrongFocus);
      setAttribute(Qt::WA_Hover);
      setSizePolicy(QSizePolicy::Fixed, QSizePolicy::Fixed);
   }

   QSize sizeHint() const override
   {
      const int lines = (TEXT_LINES + 1) * fontMetrics().lineSpacing() + SIDES * TEXT_SPACING;
      return DRAWING.toSize() + QSize(SIDES * CARD_MARGIN, SIDES * CARD_MARGIN + lines);
   }

   const QString view;

protected:
   void paintEvent(QPaintEvent* /*event*/) override
   {
      QPainter painter(this);
      painter.setRenderHint(QPainter::Antialiasing);
      const QPalette& colors = palette();
      const QColor text = colors.color(QPalette::WindowText);
      const QColor chosen = colors.color(QPalette::Active, QPalette::Highlight);

      const qreal line = isChecked() || hasFocus() ? CHOSEN_LINE : LINE;
      const QRectF card = QRectF(rect()).adjusted(line, line, -line, -line);
      painter.setPen(QPen(isChecked() ? chosen : faded(text, hasFocus() ? BAR_STRENGTH : FRAME_STRENGTH), line));
      painter.setBrush(isChecked() || underMouse() ? faded(chosen, HOVER_STRENGTH) : colors.color(QPalette::Base));
      painter.drawRoundedRect(card, CARD_RADIUS, CARD_RADIUS);

      const QRectF drawing(QPointF(CARD_MARGIN, CARD_MARGIN), DRAWING);
      painter.setPen(QPen(faded(text, FRAME_STRENGTH), LINE));
      painter.setBrush(colors.color(QPalette::Base));
      painter.drawRoundedRect(drawing, CARD_RADIUS, CARD_RADIUS);
      painter.setPen(Qt::NoPen);

      for (const Part& part : parts)
      {
         const QColor color = part.ink == Ink::Chosen ? chosen
                                                      : faded(text, part.ink == Ink::Bar ? BAR_STRENGTH : PANE_STRENGTH);
         painter.setBrush(color);
         painter.drawRoundedRect(part.place.translated(drawing.topLeft()), PART_RADIUS, PART_RADIUS);
      }

      QRectF words(CARD_MARGIN, drawing.bottom() + TEXT_SPACING, DRAWING.width(), fontMetrics().lineSpacing());
      QFont heavy = font();
      heavy.setBold(true);
      painter.setFont(heavy);
      painter.setPen(text);
      painter.drawText(words, Qt::AlignCenter | Qt::TextHideMnemonic, this->text());
      painter.setFont(font());
      words.translate(0, words.height() + TEXT_SPACING);
      words.setHeight(TEXT_LINES * fontMetrics().lineSpacing());
      painter.setPen(KColorScheme(QPalette::Active, KColorScheme::View).foreground(KColorScheme::InactiveText).color());
      painter.drawText(words, Qt::AlignHCenter | Qt::AlignTop | Qt::TextWordWrap, about);
   }

private:
   const QString about;
   std::span<const Part> parts;
};

} // namespace

ViewChooser::ViewChooser(const QString& chosen, QWidget* parent) : QWidget(parent), cards(new QButtonGroup(this))
{
   auto* const native = new ViewCard(NATIVE_VIEW, i18n("KDE Plasma"),
                                     i18n("Looks and works like other KDE applications: a sidebar with every page, and "
                                          "panels you can move."),
                                     NATIVE_PARTS, this);
   auto* const python = new ViewCard(PYTHON_VIEW, i18n("Python editor"),
                                     i18n("The layout of the Python editor: pages and tabs, and everything of a page "
                                          "side by side."),
                                     PYTHON_PARTS, this);
   auto* const layout = new QHBoxLayout(this);
   layout->setContentsMargins(0, 0, 0, 0);
   layout->setSpacing(CARD_SPACING);
   layout->addStretch();

   for (ViewCard* const card : {native, python})
   {
      cards->addButton(card);
      card->setChecked(card->view == chosen);
      layout->addWidget(card);
      connect(card, &QAbstractButton::clicked, this, &ViewChooser::changed);
   }

   layout->addStretch();
   setFocusProxy(cards->checkedButton());
}

QString ViewChooser::chosen() const
{
   return static_cast<const ViewCard*>(cards->checkedButton())->view;
}

WelcomePage::WelcomePage(QWidget* parent) : QWidget(parent), chooser(new ViewChooser(NATIVE_VIEW, this))
{
   auto* const title = new KTitleWidget(this);
   title->setText(i18n("Welcome to CapsuleCreatures Studio"));
   title->setLevel(1);
   auto* const about =
      new QLabel(i18n("Choose how the Studio looks and works. You can change this later in the settings."), this);
   auto* const start = new QPushButton(QIcon::fromTheme(QStringLiteral("go-next")), i18n("Start"), this);
   start->setDefault(true);
   start->setAutoDefault(true);

   auto* const layout = new QVBoxLayout(this);
   layout->setSpacing(PAGE_SPACING);
   layout->addStretch();
   layout->addWidget(title, 0, Qt::AlignHCenter);
   layout->addWidget(about, 0, Qt::AlignHCenter);
   layout->addWidget(chooser);
   layout->addWidget(start, 0, Qt::AlignHCenter);
   layout->addStretch();
   connect(start, &QPushButton::clicked, this, [this] { Q_EMIT started(chooser->chosen()); });
   start->setFocus();
}

void WelcomePage::keyPressEvent(QKeyEvent* event)
{
   if (event->key() == Qt::Key_Return || event->key() == Qt::Key_Enter)
   {
      Q_EMIT started(chooser->chosen());
      return;
   }

   QWidget::keyPressEvent(event);
}

} // namespace lapis
