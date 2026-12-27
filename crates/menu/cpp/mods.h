#pragma once
#include <memory>
#include <string>

#include "menu/menu.h"
#include "menu/words.h"

namespace rmenu {
class ModList;
}

class ModPart {
  public:
    explicit ModPart(const std::string &data);  // the data folder: mods/ and mods.txt are in it
    rmenu::Row Link() const;
    rmenu::Page Page(const std::string &id, rmenu::Menu &menu) const;

  private:
    std::shared_ptr<rmenu::ModList> list_;
};
