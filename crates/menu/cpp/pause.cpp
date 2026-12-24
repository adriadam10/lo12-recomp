// The pause menu as the program calls it (src/pause.rs): recomp-menu's screens over the held game. There is no window and no
// renderer here: each frame gives the triangles, which the game's own renderer draws, and the picture of the text's letters.
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <memory>
#include <string>
#include <vector>

#include "imgui.h"
#include "look.h"
#include "menu/ini.h"
#include "menu/settings_page.h"

namespace {
struct Command {
    float clip[4];
    uint32_t first, count;  // indices
};

struct Pause {
    Pause(const char *manifest_file, const char *settings) : ini(settings), menu(GameLook(GameLanguage(settings)), rmenu::Menu::Mode::Paused) {
        std::string error;
        if (!rmenu::LoadManifest(manifest_file, &manifest, &error)) std::fprintf(stderr, "[menu] %s\n", error.c_str());
        atlas = std::make_unique<ImFontAtlas>();
        context = ImGui::CreateContext(atlas.get());
        ImGui::SetCurrentContext(context);
        ImGui::GetIO().IniFilename = nullptr, ImGui::GetIO().LogFilename = nullptr;
        ImGui::GetIO().BackendFlags |= ImGuiBackendFlags_RendererHasVtxOffset;
        ui.theme = rmenu::MakeTheme(menu.look.colours);
        menu.on_back = [this] { open = false; };
        menu.pages = [this](const std::string &id) { return Build(id); };
    }
    ~Pause() {
        ImGui::SetCurrentContext(context);
        kit::FreeFonts(fonts);
        ImGui::DestroyContext(context);
    }

    rmenu::Page Build(const std::string &id) {
        using rmenu::T;
        if (id == "settings") return rmenu::SettingsPage(manifest, ini, [this] { changed = true, rmenu::SetLang(GameLanguage(ini.Path())); });
        rmenu::Page p;
        p.rows = {rmenu::Action("play", T("Resume"), [this] { open = false; }), rmenu::Link("settings", T("Settings")),
                  rmenu::Apart(rmenu::Action("quit", T("Quit"), [this] {
                      menu.Ask({T("Are you sure?"), T("What the game has not saved is lost."), T("Quit"), "", true, [this] { quit = true; }});
                  }))};
        return p;
    }

    bool Fonts(float scale) {
        for (float most = 1.5f; most > 0.3f; most /= 1.5f) {
            atlas->Clear();
            kit::FreeFonts(fonts);
            kit::FontSpec spec;
            spec.scale = scale, spec.max_bake_scale = most, spec.atlas = atlas.get();
            fonts = kit::BuildFonts(spec);
            if (fonts && atlas->Build() && atlas->TexWidth <= 8192 && atlas->TexHeight <= 8192) {
                ui.SetFonts(fonts);
                font_scale = scale, new_font = true;
                return true;
            }
        }
        return false;
    }

    rmenu::Manifest manifest;
    rmenu::Ini ini;
    rmenu::Menu menu;
    std::unique_ptr<ImFontAtlas> atlas;
    ImGuiContext *context = nullptr;
    kit::Ui ui;
    kit::FontSet *fonts = nullptr;
    float font_scale = 0;
    bool open = false, changed = false, quit = false, new_font = false;
    std::vector<ImDrawVert> vertices;
    std::vector<uint32_t> indices;
    std::vector<Command> commands;
};
}  // namespace

extern "C" {
struct lo12_input {
    uint64_t now_ms;
    uint32_t held, pressed;  // bits, as kit::Pad: up, down, left, right, accept, back
    float x, y, wheel;
    bool pad, pointer, down, went_down, went_up;
};
struct lo12_drawing {
    const ImDrawVert *vertices;
    const uint32_t *indices;
    const Command *commands;
    const unsigned char *font;  // one byte a pixel; null: the same as before
    uint32_t vertex_count, index_count, command_count, font_width, font_height;
    bool open, changed, quit;
};

void *lo12_pause_new(const char *manifest, const char *settings) { return new Pause(manifest, settings); }
void lo12_pause_free(void *p) { delete static_cast<Pause *>(p); }
void lo12_pause_open(void *p, bool open) {
    auto *pause = static_cast<Pause *>(p);
    if (open && !pause->open) pause->ini.Load(), pause->menu.Home();
    pause->open = open;
}

// Draws a frame `width` by `height` pixels. What `out` points at stays until the next call.
bool lo12_pause_frame(void *p, const lo12_input *in, float width, float height, lo12_drawing *out) {
    auto *pause = static_cast<Pause *>(p);
    ImGui::SetCurrentContext(pause->context);
    const float scale = kit::FitStage(width, height, pause->ui.theme.m).scale;
    if (std::fabs(scale - pause->font_scale) > 0.005f * pause->font_scale && !pause->Fonts(scale)) return false;
    ImGuiIO &io = ImGui::GetIO();
    io.DisplaySize = ImVec2(width, height), io.DeltaTime = 1 / 60.0f;
    ImGui::NewFrame();
    kit::Input input;
    input.now_ms = in->now_ms, input.held = in->held, input.pressed = in->pressed;
    input.from_keyboard = !in->pad, input.pad_present = in->pad;
    input.pointer_valid = in->pointer, input.pointer_x = in->x, input.pointer_y = in->y, input.wheel = in->wheel;
    input.pointer_down = in->down, input.pointer_pressed = in->went_down, input.pointer_released = in->went_up;
    pause->ui.BeginFrame(ImGui::GetBackgroundDrawList(), width, height, input);
    pause->menu.Draw(pause->ui);
    pause->ui.EndFrame();
    ImGui::Render();

    pause->vertices.clear(), pause->indices.clear(), pause->commands.clear();
    const ImDrawData *data = ImGui::GetDrawData();
    for (int n = 0; n < data->CmdListsCount; n++) {
        const ImDrawList *list = data->CmdLists[n];
        const uint32_t base = static_cast<uint32_t>(pause->vertices.size());
        pause->vertices.insert(pause->vertices.end(), list->VtxBuffer.begin(), list->VtxBuffer.end());
        for (const ImDrawCmd &c : list->CmdBuffer) {
            if (c.UserCallback || !c.ElemCount) continue;
            pause->commands.push_back({{c.ClipRect.x, c.ClipRect.y, c.ClipRect.z, c.ClipRect.w}, static_cast<uint32_t>(pause->indices.size()), c.ElemCount});
            for (unsigned i = 0; i < c.ElemCount; i++) pause->indices.push_back(base + c.VtxOffset + list->IdxBuffer[static_cast<int>(c.IdxOffset + i)]);
        }
    }
    *out = {pause->vertices.data(), pause->indices.data(), pause->commands.data(), nullptr, static_cast<uint32_t>(pause->vertices.size()),
            static_cast<uint32_t>(pause->indices.size()), static_cast<uint32_t>(pause->commands.size()), 0, 0, pause->open, pause->changed, pause->quit};
    if (pause->new_font) {
        unsigned char *pixels = nullptr;
        int w = 0, h = 0;
        pause->atlas->GetTexDataAsAlpha8(&pixels, &w, &h);
        out->font = pixels, out->font_width = static_cast<uint32_t>(w), out->font_height = static_cast<uint32_t>(h);
    }
    pause->new_font = pause->changed = pause->quit = false;
    return true;
}
}  // extern "C"
