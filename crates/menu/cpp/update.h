#pragma once
#include <string>
#include <vector>

#include "menu/menu.h"
#include "menu/words.h"

std::vector<rmenu::Row> UpdateRows(rmenu::Menu &menu);
rmenu::Row UpdateSwitch(const std::string &settings);  // in the settings file
