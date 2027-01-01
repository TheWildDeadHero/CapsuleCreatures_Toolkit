/// @file
/// The form that declares a flag or variable.
#pragma once

#include <memory>

#include "panels/panel.h"
#include "scripts/script_language.h"
#include "scripts/script_project.h"

namespace jasper
{

/// Makes the form.
/// @param wanted  what it starts with, and what it fills in
std::shared_ptr<Panel> declaration_form(const std::shared_ptr<ScriptProject::Declaration>& wanted,
                                        const ScriptProject& project, const ScriptLanguage& language);

} // namespace jasper
