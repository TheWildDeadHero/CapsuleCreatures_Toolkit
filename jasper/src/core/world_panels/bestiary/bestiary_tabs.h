/// @file
/// The tabs of the Bestiary tab.
#pragma once

#include <memory>
#include <vector>

#include "world_panels/bestiary/bestiary_tab.h"

namespace jasper::bestiary_tabs
{

/// One of each, in their order.
std::vector<std::unique_ptr<BestiaryTab>> all(BestiaryPanel& panel);

std::unique_ptr<BestiaryTab> entries(BestiaryPanel& panel);
std::unique_ptr<BestiaryTab> dexes(BestiaryPanel& panel);
std::unique_ptr<BestiaryTab> parameters(BestiaryPanel& panel);
std::unique_ptr<BestiaryTab> areas(BestiaryPanel& panel);
std::unique_ptr<BestiaryTab> habitat(BestiaryPanel& panel);
std::unique_ptr<BestiaryTab> reveal(BestiaryPanel& panel);
std::unique_ptr<BestiaryTab> held_items(BestiaryPanel& panel);
std::unique_ptr<BestiaryTab> research(BestiaryPanel& panel);

} // namespace jasper::bestiary_tabs
