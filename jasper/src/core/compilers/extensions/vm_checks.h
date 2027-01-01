/// @file
/// Checks commands of virtual machines against the game's sources and the banks that use them.
#pragma once

#include <string>
#include <vector>

#include "compilers/extensions/vm_manifest.h"
#include "compilers/extensions/vm_usage.h"

namespace jasper::vm_checks
{

struct Problems
{
   std::vector<std::string> errors;
   std::vector<std::string> warnings;   ///< What could be better.
};

Problems of(const std::vector<VmManifest>& manifests, const vm_usage::Uses& uses);

} // namespace jasper::vm_checks
