// A newer version of the program, under Play, and the switch that stops looking for it. The work is Rust's (src/update.rs).
#include "update.h"

#include <SDL3/SDL.h>

#include "menu/ini.h"

using rmenu::T;

extern "C" {
int lo12_update_state(char *version, char *error, size_t size, float *done, bool *writable);
void lo12_update_download();
void lo12_update_install();
}

namespace {
enum Step { kNone, kAvailable, kDownloading, kReady, kFailed };
}

std::vector<rmenu::Row> UpdateRows(rmenu::Menu &menu) {
    char version[512] = "", error[sizeof version] = "";
    float done = 0;
    bool writable = false;
    const int step = lo12_update_state(version, error, sizeof version, &done, &writable);
    if (step == kNone) return {};
    // (An action that does nothing, not what cannot be chosen: it keeps the player on it, to install it next.)
    if (step == kDownloading) return {rmenu::Action("update", T("Downloading {}", version) + ": " + std::to_string(static_cast<int>(done * 100)) + " %", [] {})};
    rmenu::Row row;
    if (step == kReady) {
        const std::string install = T("Install {}", version);
        row = rmenu::Action("update", install, [&menu, install] {
            menu.Ask({install, T("The program restarts, and may take some minutes to get the game ready again. Your saves stay as they are."), install, "", false,
                      [] { lo12_update_install(); }});
        });
    } else if (!writable) {
        row = rmenu::Action("update", T("{} is out: get it from GitHub", version),
                            [] { SDL_OpenURL("https://github.com/adriadam10/lo12-recomp/releases/latest"); },
                            T("This folder cannot be written to, so it cannot update itself."));
    } else {
        row = rmenu::Action("update", T("Update to {}", version), [] { lo12_update_download(); }, step == kFailed ? T("It did not work: {}", error) : "");
    }
    row.news = true;
    return {row};
}

rmenu::Row UpdateSwitch(const std::string &settings) {
    return rmenu::Toggle("check_updates", T("Check for new versions"), rmenu::Ini(settings).Get("check_updates", "1") != "0",
                         [settings](int on) { rmenu::Ini(settings).Set("check_updates", on ? "1" : "0"); },
                         T("At each start, it asks GitHub for the latest version. Nothing else is sent."));
}
