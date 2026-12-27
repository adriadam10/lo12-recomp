// The launcher as the program calls it (src/lib.rs): recomp-menu's, with this game's name, colours, icon and set-up.
#include <SDL3/SDL.h>

#include <cstdio>
#include <filesystem>
#include <string>
#include <vector>

#include "host/launcher.h"
#include "look.h"
#include "mods.h"
#include "update.h"

namespace fs = std::filesystem;


extern "C" int lo12_launch(const char *manifest, const char *settings, const char *data, const char *game, const char *code, const char *logs,
                           const char *program, bool straight) {
    const std::string kept = data, folder = game, library = code, self = program, file = settings;
    rmenu::Lang lang = GameLanguage(file);
    rmenu::App app;
    app.id = "lo12-recomp";
    app.look = GameLook(lang);
    app.icon = rmenu::AppIcon();
    app.manifest = manifest, app.settings = settings, app.game_folder = game, app.log_folder = logs;
    // The code is made again, from the files already there, when an update changes what it is made from.
    const auto files = [folder] { return fs::exists(folder + "/sys/main.dol"); };
    app.ready = [files, library] { return files() && fs::exists(library); };
    app.kept = files;
    app.prepare = [self, kept, folder](const std::string &copy, bool again) {
        std::vector<std::string> command{self, "--data", kept, "--disc", folder, "--prepare", copy};
        if (again) command.push_back("--again");
        return command;
    };
    app.changed = [&lang, file] { lang = GameLanguage(file); };
    app.language = [&lang] { return lang; };
    app.play_when_ready = straight;
    app.news = UpdateRows;
    const ModPart mods(kept);
    app.more_settings = [file, mods](rmenu::Menu &) { return std::vector<rmenu::Row>{mods.Link(), UpdateSwitch(file)}; };
    app.page = [mods](const std::string &id, rmenu::Menu &menu) { return mods.Page(id, menu); };
    switch (rmenu::Launch(app)) {
    case rmenu::Leave::Play: return 0;
    case rmenu::Leave::Quit: return 1;
    default: std::fprintf(stderr, "[menu] no window: %s\n", SDL_GetError()); return 2;
    }
}
