#include "role_icons.h"

#include <KLazyLocalizedString>

#include <QAbstractButton>
#include <QIcon>
#include <QToolButton>

#include <algorithm>
#include <array>

namespace lapis
{

namespace
{

/// A role's icon and its name.
struct RoleLook
{
   ActionRole role;
   const char* icon;
   KLazyLocalizedString name;
};

const std::array LOOKS{
   RoleLook{ActionRole::Add, "list-add", kli18n("Add")},
   RoleLook{ActionRole::Duplicate, "edit-duplicate", kli18n("Duplicate")},
   RoleLook{ActionRole::Rename, "edit-rename", kli18n("Rename")},
   RoleLook{ActionRole::Remove, "edit-delete", kli18n("Remove")},
   RoleLook{ActionRole::Up, "arrow-up", kli18n("Move up")},
   RoleLook{ActionRole::Down, "arrow-down", kli18n("Move down")},
   RoleLook{ActionRole::Clear, "edit-clear", kli18n("Clear")},
   RoleLook{ActionRole::Browse, "document-open", kli18n("Choose")},
   RoleLook{ActionRole::Play, "media-playback-start", kli18n("Play")},
   RoleLook{ActionRole::Stop, "media-playback-stop", kli18n("Stop")},
   RoleLook{ActionRole::First, "media-skip-backward", kli18n("First")},
   RoleLook{ActionRole::Previous, "media-seek-backward", kli18n("Previous")},
   RoleLook{ActionRole::Next, "media-seek-forward", kli18n("Next")},
   RoleLook{ActionRole::Paint, "draw-brush", kli18n("Paint")},
   RoleLook{ActionRole::Rectangle, "draw-rectangle", kli18n("Rectangle")},
   RoleLook{ActionRole::Fill, "fill-color", kli18n("Fill")},
   RoleLook{ActionRole::Empty, "edit-select-none", kli18n("Clear")},
   RoleLook{ActionRole::Erase, "draw-eraser", kli18n("Erase")},
   RoleLook{ActionRole::Pick, "color-picker", kli18n("Pick")},
   RoleLook{ActionRole::Area, "select-rectangular", kli18n("Areas")},
   RoleLook{ActionRole::Event, "flag", kli18n("Events")},
   RoleLook{ActionRole::Object, "actor", kli18n("Objects")},
   RoleLook{ActionRole::Override, "exchange-positions", kli18n("Override sets")},
};

const RoleLook* look_of(ActionRole role)
{
   const auto found = std::find_if(LOOKS.begin(), LOOKS.end(), [role](const RoleLook& look) { return look.role == role; });
   return found == LOOKS.end() ? nullptr : &*found;
}

/// Whether everybody knows the tool by its icon.
bool is_painting_tool(ActionRole role)
{
   return role == ActionRole::Paint || role == ActionRole::Rectangle || role == ActionRole::Fill ||
          role == ActionRole::Empty || role == ActionRole::Erase || role == ActionRole::Pick;
}

} // namespace

QIcon icon_of(ActionRole role)
{
   const RoleLook* const look = look_of(role);
   return look == nullptr ? QIcon() : QIcon::fromTheme(QLatin1String(look->icon));
}

QString name_of(ActionRole role)
{
   const RoleLook* const look = look_of(role);
   return look == nullptr ? QString() : look->name.toString();
}

void show_role(QAbstractButton& button, const ElementData& element)
{
   button.setText(element.label);

   if (element.role == ActionRole::None)
   {
      return;
   }

   button.setIcon(icon_of(element.role));
   auto* const tool = qobject_cast<QToolButton*>(&button);
   const bool has_word =
      std::any_of(element.label.begin(), element.label.end(), [](QChar letter) { return letter.isLetterOrNumber(); });

   if (has_word && !is_painting_tool(element.role))
   {
      if (tool != nullptr)
      {
         tool->setToolButtonStyle(Qt::ToolButtonTextBesideIcon);
      }

      return;
   }

   // Without its text, a tool button shows its icon only; hovering and screen readers tell what it is.
   const QString name = has_word ? element.label : name_of(element.role);
   button.setText(tool != nullptr ? name : QString());
   button.setAccessibleName(name);
   button.setToolTip(element.tip.isEmpty() ? name : name + QLatin1String(": ") + element.tip);
}

} // namespace lapis
