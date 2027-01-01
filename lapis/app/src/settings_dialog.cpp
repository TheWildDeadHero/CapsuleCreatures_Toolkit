#include "settings_dialog.h"

#include "view_chooser.h"

#include <KLocalizedString>
#include <KPageDialog>
#include <KPageWidgetItem>

#include <QDialogButtonBox>
#include <QIcon>
#include <QPushButton>

namespace lapis
{

void configure(const QString& view, QWidget* parent, const std::function<void(const QString&)>& chosen)
{
   auto* const dialog = new KPageDialog(parent);
   dialog->setAttribute(Qt::WA_DeleteOnClose);
   dialog->setWindowTitle(i18nc("@title:window", "Configure"));
   dialog->setModal(true);
   dialog->setFaceType(KPageDialog::Plain);
   dialog->setStandardButtons(QDialogButtonBox::Ok | QDialogButtonBox::Apply | QDialogButtonBox::Cancel);

   auto* const views = new ViewChooser(view, dialog);
   auto* const page = new KPageWidgetItem(views, i18n("View"));
   page->setHeader(i18n("How the Studio looks and works"));
   page->setIcon(QIcon::fromTheme(QStringLiteral("view-sidetree")));
   dialog->addPage(page);

   QPushButton* const apply = dialog->button(QDialogButtonBox::Apply);
   apply->setEnabled(false);
   QObject::connect(views, &ViewChooser::changed, dialog, [apply] { apply->setEnabled(true); });
   QObject::connect(apply, &QPushButton::clicked, dialog, [apply, views, chosen]
   {
      apply->setEnabled(false);
      chosen(views->chosen());
   });
   QObject::connect(dialog, &QDialog::accepted, dialog, [views, chosen] { chosen(views->chosen()); });
   dialog->show();
}

} // namespace lapis
