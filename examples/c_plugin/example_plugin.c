#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include "../../sdk/c/ui_extensions.h"

static UIExtApi g_ui;
static int32_t g_enabled = 1;

static int32_t __cdecl get_enabled(void *ud) { (void)ud; return g_enabled; }
static void    __cdecl set_enabled(void *ud, int32_t v) { (void)ud; g_enabled = v ? 1 : 0; }

void init_example_menu(void) {
    if (!uiext_load(&g_ui)) return;

    uint32_t cfg = g_ui.alloc_screen_id("example_c_mod", "config");

    NativeToggleDesc t = {0};
    t.screen_id   = cfg;
    t.option_id   = g_ui.alloc_option_id();
    t.label_utf16 = (const uint16_t *)L"Enable Example";
    t.label_len   = 14;
    t.getter      = get_enabled;
    t.setter      = set_enabled;
    g_ui.register_toggle(&t);

    g_ui.register_hook_menu_ex(
        (const uint16_t *)L"EXAMPLE C MOD", 13,
        (const uint16_t *)L"Minimal C/C++ plugin built with ui_extensions.h.", 48,
        (const uint16_t *)L"EXAMPLE C MOD\n\nA minimal C plugin using UI Extensions.", 55,
        (const uint16_t *)L"1.0.0", 5,
        (const uint16_t *)L"EXAMPLE C MOD - CHANGELOG (v1.0.0)\n\n- Initial release.", 54,
        cfg
    );
}
