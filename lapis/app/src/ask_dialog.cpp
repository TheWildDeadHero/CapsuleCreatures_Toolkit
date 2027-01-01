#include "ask_dialog.h"

#include "form_view.h"

#include <KLocalizedString>

#include <QDialog>
#include <QDialogButtonBox>
#include <QFileDialog>
#include <QFileInfo>
#include <QLineEdit>
#include <QPushButton>
#include <QScreen>
#include <QScrollArea>
#include <QScrollBar>
#include <QVBoxLayout>

#include <algorithm>
#include <memory>

namespace lapis
{

namespace
{

/// Name of the group that holds a question's elements.
const QString ROOT = QStringLiteral("question");

/// Smallest width of a question's elements, pixels.
constexpr int SMALLEST_WIDTH = 420;

/// Most of the screen's height that a question's elements take before they scroll.
constexpr double LARGEST_SHARE = 0.65;

/// Joins the paths of several files; the core's KEY_MARK.
constexpr QChar KEY_MARK(0x1E);

/// Holds a question's elements: as high as they are, but never higher than the screen.
class QuestionArea : public QScrollArea
{
public:
   explicit QuestionArea(FormView& form) : form(form)
   {
      setWidgetResizable(true);
      setFrameShape(QFrame::NoFrame);
      setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
      setWidget(&form);
   }

   QSize sizeHint() const override
   {
      const int width = std::max(form.sizeHint().width(), SMALLEST_WIDTH) + verticalScrollBar()->sizeHint().width();
      const int wrapped = form.layout()->hasHeightForWidth() ? form.layout()->heightForWidth(width) : 0;
      const int height = std::max(form.sizeHint().height(), wrapped);
      return {width, std::min(height, static_cast<int>(screen()->availableGeometry().height() * LARGEST_SHARE))};
   }

private:
   FormView& form;
};

void ask_path(Studio& studio, const QuestionData& question, QWidget* parent)
{
   auto* const dialog = new QFileDialog(parent, question.title);
   dialog->setAttribute(Qt::WA_DeleteOnClose);

   // A question starts at a file or at a folder.
   if (const QFileInfo start(question.start); !question.start.isEmpty())
   {
      dialog->setDirectory(start.isDir() ? start.filePath() : start.path());

      if (!start.isDir())
      {
         dialog->selectFile(start.fileName());
      }
   }

   if (question.kind == QuestionKind::Folder)
   {
      dialog->setFileMode(QFileDialog::Directory);
      dialog->setOption(QFileDialog::ShowDirsOnly);
   }
   else
   {
      dialog->setAcceptMode(question.kind == QuestionKind::SaveFile ? QFileDialog::AcceptSave
                                                                    : QFileDialog::AcceptOpen);
      const QFileDialog::FileMode existing = question.many ? QFileDialog::ExistingFiles : QFileDialog::ExistingFile;
      dialog->setFileMode(question.kind == QuestionKind::SaveFile ? QFileDialog::AnyFile : existing);
      QStringList patterns;

      for (const Line& pattern : question.patterns)
      {
         patterns.append(pattern.text);
      }

      if (!patterns.isEmpty())
      {
         const QString names = patterns.join(QLatin1Char(' '));
         dialog->setNameFilters({i18n("Files of this kind (%1)", names), i18n("All files (*)")});
      }
   }

   QObject::connect(dialog, &QDialog::finished, &studio, [&studio, dialog, id = question.id](int result)
   {
      const bool is_chosen = result == QDialog::Accepted && !dialog->selectedFiles().isEmpty();
      ::rust::Vec<Named> values;

      if (is_chosen)
      {
         values.push_back(Named{QStringLiteral("path"), dialog->selectedFiles().join(KEY_MARK)});
      }

      studio.answer(id, is_chosen ? Reply::Accept : Reply::Cancel, std::move(values));
   });
   dialog->open();
}

void ask_form(Studio& studio, const QuestionData& question, QWidget* parent)
{
   auto* const dialog = new QDialog(parent);
   dialog->setAttribute(Qt::WA_DeleteOnClose);
   dialog->setWindowTitle(question.title);

   auto* const form = new FormView(studio, false, nullptr);
   auto* const area = new QuestionArea(*form);
   ::rust::Vec<ElementData> elements;

   // The question's elements go into one column. Only elements without others inside count one position each.
   int top_count = 0;

   for (size_t at = 0; at < question.elements.size(); top_count++)
   {
      for (int left = 1; left > 0; at++)
      {
         left += question.elements[at].child_count - 1;
      }
   }

   ElementData root{};
   root.id = ROOT;
   root.kind = ElementKind::Column;
   root.enabled = true;
   root.child_count = top_count;
   elements.push_back(root);

   for (const ElementData& element : question.elements)
   {
      elements.push_back(element);
   }

   form->show_form(elements);

   // Some elements follow what is filled in. The form is asked once the control that changed is done.
   QObject::connect(form, &FormView::value_changed, form,
                    [&studio, form, id = question.id] { form->update_values(studio.question_follows(id, form->values())); },
                    Qt::QueuedConnection);

   auto* const buttons = new QDialogButtonBox(dialog);
   const auto finish = [&studio, dialog, form, id = question.id](Reply reply)
   {
      // The dialog closes first: the answer may bring up the next one.
      ::rust::Vec<Named> values = form->values();
      dialog->disconnect(&studio);
      dialog->close();
      studio.answer(id, reply, std::move(values));
   };

   if (question.accept.isEmpty())
   {
      buttons->addButton(QDialogButtonBox::Close);
   }
   else
   {
      QPushButton* const accept = buttons->addButton(question.accept, QDialogButtonBox::AcceptRole);
      accept->setDefault(true);
      buttons->addButton(QDialogButtonBox::Cancel);
      QObject::connect(accept, &QPushButton::clicked, dialog, [finish] { finish(Reply::Accept); });
   }

   if (!question.other.isEmpty())
   {
      QPushButton* const other = buttons->addButton(question.other, QDialogButtonBox::DestructiveRole);
      QObject::connect(other, &QPushButton::clicked, dialog, [finish] { finish(Reply::Other); });
   }

   QObject::connect(buttons, &QDialogButtonBox::rejected, dialog, &QDialog::reject);
   QObject::connect(dialog, &QDialog::rejected, &studio,
                    [&studio, id = question.id] { studio.answer(id, Reply::Cancel, {}); });

   auto* const layout = new QVBoxLayout(dialog);
   layout->addWidget(area);
   layout->addWidget(buttons);

   if (auto* const line = form->findChild<QLineEdit*>(); line != nullptr)
   {
      line->setFocus();
      line->selectAll();
   }

   dialog->open();
}

} // namespace

void ask(Studio& studio, const QuestionData& question, QWidget* parent)
{
   if (question.kind == QuestionKind::Form)
   {
      ask_form(studio, question, parent);
   }
   else
   {
      ask_path(studio, question, parent);
   }
}

} // namespace lapis
