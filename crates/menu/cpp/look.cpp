#include "look.h"

#include <SDL3/SDL.h>

#include "menu/ini.h"
#include "words.h"

rmenu::Lang GameLanguage(const std::string &settings) {
    using rmenu::Lang;
    const std::string chosen = rmenu::Ini(settings).Get("language", "0");  // the console's numbers
    if (chosen == "1") return Lang::En;
    if (chosen == "2") return Lang::De;
    if (chosen == "3") return Lang::Fr;
    if (chosen == "4") return Lang::Es;
    if (chosen == "5") return Lang::It;
    int count = 0;
    SDL_Locale **locales = SDL_GetPreferredLocales(&count);
    const rmenu::Lang lang = locales && count > 0 ? rmenu::LangFromCode(locales[0]->language) : rmenu::Lang::En;
    SDL_free(locales);
    return lang;
}

// The first language the player's system prefers ("es"), empty if it does not say: Windows has no LANG.
extern "C" void lo12_system_language(char *code, size_t size) {
    int count = 0;
    SDL_Locale **locales = SDL_GetPreferredLocales(&count);
    SDL_strlcpy(code, locales && count > 0 ? locales[0]->language : "", size);
    SDL_free(locales);
}

rmenu::Look GameLook(rmenu::Lang lang) {
    AddGameWords();
    rmenu::SetLang(lang);
    rmenu::Look l;
    l.title = "Mario & Sonic at the London 2012 Olympic Games", l.subtitle = rmenu::T("Recompiled for PC");
    l.version = "lo12-recomp " LO12_VERSION;
    l.colours = {0xFF0B1430, 0xFF1A2C5E, 0xFF22366E, 0xFF38508F, 0xFFF5F7FF, 0xFFAEBBDD, 0xFFF2B632, 0xFF13224A};
    l.backdrop = [](kit::Ui &u) {  // the lanes of a running track, across the corner
        for (int lane = 0; lane < 5; lane++) u.Disc(u.W() + 40, u.H() + 60, 620 - lane * 90, lane % 2 ? 0xFF1A2C5E : 0xFF20356C);
    };
    return l;
}
