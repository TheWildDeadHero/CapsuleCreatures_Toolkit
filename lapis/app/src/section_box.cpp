#include "section_box.h"

#include <QStyle>
#include <QToolButton>
#include <QVBoxLayout>

namespace lapis
{

namespace
{

/// Parts of a small icon that what is in the box stands further right: one of them.
constexpr int ICON_PARTS = 2;

} // namespace

SectionBox::SectionBox(QWidget* parent) : QWidget(parent), header(new QToolButton(this)), content(new QWidget(this))
{
   header->setAutoRaise(true);
   header->setToolButtonStyle(Qt::ToolButtonTextBesideIcon);
   setFocusProxy(header);

   auto* const indented = new QHBoxLayout;
   indented->addSpacing(style()->pixelMetric(QStyle::PM_SmallIconSize, nullptr, this) / ICON_PARTS);
   indented->addWidget(content);

   auto* const layout = new QVBoxLayout(this);
   layout->setContentsMargins(0, 0, 0, 0);
   layout->setSpacing(0);
   layout->addWidget(header, 0, Qt::AlignLeft);
   layout->addLayout(indented);

   connect(header, &QToolButton::clicked, this, [this]
   {
      set_open(!content->isVisibleTo(this));
      Q_EMIT toggled(content->isVisibleTo(this));
   });
   set_open(false);
}

void SectionBox::set_title(const QString& title)
{
   header->setText(QString(title).replace(QLatin1Char('&'), QLatin1String("&&")));
}

void SectionBox::set_open(bool is_open)
{
   header->setIcon(QIcon::fromTheme(is_open ? QStringLiteral("arrow-down") : QStringLiteral("arrow-right")));
   content->setVisible(is_open);
}

QWidget* SectionBox::body() const
{
   return content;
}

} // namespace lapis
