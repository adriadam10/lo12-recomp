// The player's mods, which are on and in what order: recomp-menu's list, for the launcher and for the program (src/lib.rs).
#include "mods.h"

#include <filesystem>
#include <memory>

#include "host/launcher.h"
#include "menu/mods.h"

namespace {
// The folder is made here, so that "Open the mods folder" has something to open.
rmenu::ModList Made(const std::string &data) {
    std::error_code error;
    std::filesystem::create_directories(data + "/mods", error);
    return rmenu::ModList(data + "/mods", data + "/mods.txt");
}
}  // namespace

ModPart::ModPart(const std::string &data) : list_(std::make_shared<rmenu::ModList>(Made(data))) {}

rmenu::Row ModPart::Link() const { return rmenu::ModsLink(*list_); }

rmenu::Page ModPart::Page(const std::string &id, rmenu::Menu &menu) const {
    if (!rmenu::IsModsPage(id)) return {};
    return rmenu::ModsPage(id, *list_, menu,
                           {rmenu::T("One folder for each mod, as Riivolution has it on its SD card. The code of a mod is not applied."), {},
                            [list = list_, &menu] {
                                if (!rmenu::OpenFolder(list->Folder())) menu.Say(list->Folder());
                            }});
}

extern "C" void lo12_mods(const char *data, void (*each)(void *, const char *), void *to) {
    for (const std::string &path : Made(data).Paths()) each(to, path.c_str());
}
