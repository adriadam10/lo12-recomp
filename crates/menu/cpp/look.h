// This game's name, colours and drawings for the menu, and the language its words are in.
#pragma once

#include "menu/menu.h"
#include "menu/words.h"

rmenu::Lang GameLanguage(const std::string &settings);  // as the settings file says, else the system's
rmenu::Look GameLook(rmenu::Lang lang);                 // it adds the game's words too, in that language
