/// @file
/// The engine's steps an alias of a virtual machine's command runs.
#pragma once

#include <string>

#include "compilers/extensions/vm_manifest.h"

namespace jasper::vm_steps
{

/// Refuses a command with a wrong step.
void check(const VmOp& op, const VmManifest& manifest);

/// A step as a line.
std::string text_of(const json::Object& step);

} // namespace jasper::vm_steps
