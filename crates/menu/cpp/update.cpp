// A newer version of the program, under Play, and the switch that stops looking for it: recomp-menu's rows over the work of
// Rust's part (src/update.rs).
#include "update.h"

#include <SDL3/SDL.h>

#include "menu/ini.h"
#include "menu/update_rows.h"

extern "C" {
int lo12_update_state(char *version, char *error, size_t size, float *done, bool *writable);
void lo12_update_download();
void lo12_update_install();
}

std::vector<rmenu::Row> UpdateRows(rmenu::Menu &menu) {
    char version[512] = "", error[sizeof version] = "";
    rmenu::UpdateState state;
    state.step = static_cast<rmenu::UpdateState::Step>(lo12_update_state(version, error, sizeof version, &state.done, &state.installable));
    state.version = version, state.error = error;
    const auto page = [] { SDL_OpenURL("https://github.com/adriadam10/lo12-recomp/releases/latest"); };
    return rmenu::UpdateRows(menu, state, {[] { lo12_update_download(); }, [] { lo12_update_install(); }, page, ""});
}

rmenu::Row UpdateSwitch(const std::string &settings) {
    return rmenu::UpdateSwitch(rmenu::Ini(settings).Get("check_updates", "1") != "0",
                               [settings](int on) { rmenu::Ini(settings).Set("check_updates", on ? "1" : "0"); });
}
