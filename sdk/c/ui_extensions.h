/*
 * ui_extensions.h - NBA 2K14 UI Extensions Plugin SDK (C / C++, ABI v4)
 * =====================================================================
 * MIT License — Copyright (c) 2026 Jiebeh
 *
 * Single-header C/C++ interface for menu_hook_core.asi.
 * No import library required: call uiext_load(&api) at runtime after
 * menu_hook_core.asi is loaded in the process.
 *
 * Minimal example:
 *
 *     #define WIN32_LEAN_AND_MEAN
 *     #include <windows.h>
 *     #include "ui_extensions.h"
 *
 *     static UIExtApi ui;
 *
 *     void init_my_menu(void) {
 *         if (!uiext_load(&ui)) return;
 *         uint32_t cfg = ui.alloc_screen_id("my_mod", "config");
 *         ui.register_hook_menu_ex(
 *             L"MY MOD", 6,
 *             L"Short help-bar description.", 27,
 *             L"MY MOD\n\nPlain-language introduction.", 37,
 *             L"1.0.0", 5,
 *             L"MY MOD - CHANGELOG (v1.0.0)\n\n- Initial release.", 47,
 *             cfg
 *         );
 *     }
 */
#ifndef NBA2K14_UI_EXTENSIONS_H
#define NBA2K14_UI_EXTENSIONS_H

#include <stddef.h>
#include <stdint.h>
#include <stdbool.h>
#include <windows.h>

#ifdef __cplusplus
extern "C" {
#endif

#define UIEXT_ABI_VERSION 4u

/* Non-overlapping 32-bit ID namespaces owned by menu_hook_core.asi */
#define UIEXT_NS_MASK             0xF0000000u
#define UIEXT_LOCAL_ID_MASK       0x0FFFFFFFu
#define UIEXT_NS_CORE_INTERNAL    0x88880000u
#define UIEXT_NS_CUSTOM_SCREENS   0x90000000u
#define UIEXT_NS_CUSTOM_OPTIONS   0xA0000000u
#define UIEXT_NS_CHOICE_LABELS    0xB0000000u
#define UIEXT_NS_EPHEMERAL_MODALS 0xC0000000u
#define UIEXT_NS_HOOK_MENUS       0xD0000000u

/* Well-known NBA 2K14 screen IDs */
typedef enum UIExtScreenId {
    UIEXT_SCREEN_PAUSE_SETTINGS   = 0x1EC6B4FCu,
    UIEXT_SCREEN_VIDEO_SETTINGS   = 0x2EC6B4FCu,
    UIEXT_SCREEN_PRESENTATION     = 0x3EC6B4FCu,
    UIEXT_SCREEN_GAMEPLAY_SLIDERS = 0x4EC6B4FCu,
    UIEXT_SCREEN_COACH_SETTINGS   = 0x5EC6B4FCu,
    UIEXT_SCREEN_CONTROLLER       = 0x6EC6B4FCu,
    UIEXT_SCREEN_UIEXT_CONFIG     = 0x88881006u,
    UIEXT_SCREEN_PLAYER_EDITOR    = 0x88883000u
} UIExtScreenId;

/* Well-known stock NBA 2K14 option hashes */
typedef enum UIExtStockOption {
    UIEXT_OPT_GAME_SPEED        = 0x48C0876Bu,
    UIEXT_OPT_QUARTER_LENGTH    = 0x0E0ADDF9u,
    UIEXT_OPT_FATIGUE           = 0xC48CF6F4u,
    UIEXT_OPT_INJURIES          = 0x72405666u,
    UIEXT_OPT_SHOOTING_TYPE     = 0xF90AA235u,
    UIEXT_OPT_FT_SHOOTING_TYPE  = 0x29186D74u,
    UIEXT_OPT_CROWD_DETAIL      = 0x6606DDE5u
} UIExtStockOption;

typedef int32_t (__cdecl *UIExtGetterFn)(void *user_data);
typedef void    (__cdecl *UIExtSetterFn)(void *user_data, int32_t new_val);
typedef void    (__cdecl *UIExtActionFn)(void *user_data);

typedef struct NativeToggleDesc {
    uint32_t       screen_id;
    uint32_t       option_id;    /* pass alloc_option_id() or 0 to auto-allocate */
    const uint16_t *label_utf16;
    size_t         label_len;
    void          *user_data;
    UIExtGetterFn  getter;
    UIExtSetterFn  setter;
} NativeToggleDesc;

typedef struct NativeSliderDesc {
    uint32_t       screen_id;
    uint32_t       option_id;    /* pass alloc_option_id() or 0 to auto-allocate */
    const uint16_t *label_utf16;
    size_t         label_len;
    int32_t        min_val;
    int32_t        max_val;
    int32_t        step;
    void          *user_data;
    UIExtGetterFn  getter;
    UIExtSetterFn  setter;
} NativeSliderDesc;

typedef struct NativeChoiceDesc {
    uint32_t               screen_id;
    uint32_t               option_id; /* pass alloc_option_id() or 0 to auto-allocate */
    const uint16_t        *label_utf16;
    size_t                 label_len;
    size_t                 choice_count;
    const uint16_t *const *choices_utf16;
    void                  *user_data;
    UIExtGetterFn          getter;
    UIExtSetterFn          setter;
} NativeChoiceDesc;

typedef struct NativeHeaderDesc {
    uint32_t        screen_id;
    uint32_t        option_id;   /* pass alloc_option_id() or 0 to auto-allocate */
    const uint16_t *label_utf16;
    size_t          label_len;
} NativeHeaderDesc;

/* Resolved function table for menu_hook_core.asi (ABI v4) */
typedef struct UIExtApi {
    uint32_t (__cdecl *get_version)(void);
    uint32_t (__cdecl *alloc_option_id)(void);
    uint32_t (__cdecl *alloc_screen_id)(const char *plugin_utf8, const char *screen_utf8);

    bool (__cdecl *register_toggle)(const NativeToggleDesc *desc);
    bool (__cdecl *register_slider)(const NativeSliderDesc *desc);
    bool (__cdecl *register_choice)(const NativeChoiceDesc *desc);
    bool (__cdecl *register_header)(const NativeHeaderDesc *desc);
    bool (__cdecl *set_option_visible)(uint32_t option_id, bool visible);
    bool (__cdecl *override_slider_bounds)(uint32_t option_id, int32_t min_val, int32_t max_val, int32_t step);

    bool (__cdecl *show_modal)(const uint16_t *message_utf16, size_t message_len);
    bool (__cdecl *open_config_screen)(
        uint32_t screen_id,
        const uint16_t *title_utf16, size_t title_len,
        void *user_data,
        UIExtActionFn on_confirm,
        UIExtActionFn on_cancel
    );
    bool (__cdecl *open_config_screen_on)(
        uintptr_t screen_host,
        uint32_t screen_id,
        const uint16_t *title_utf16, size_t title_len,
        void *user_data,
        UIExtActionFn on_confirm,
        UIExtActionFn on_cancel
    );

    bool (__cdecl *register_hook_menu)(
        const uint16_t *name_utf16, size_t name_len,
        const uint16_t *desc_utf16, size_t desc_len,
        const uint16_t *about_utf16, size_t about_len,
        uint32_t config_screen_id
    );
    bool (__cdecl *register_hook_menu_ex)(
        const uint16_t *name_utf16, size_t name_len,
        const uint16_t *desc_utf16, size_t desc_len,
        const uint16_t *about_utf16, size_t about_len,
        const uint16_t *version_utf16, size_t version_len,
        const uint16_t *changelog_utf16, size_t changelog_len,
        uint32_t config_screen_id
    );

    bool  (__cdecl *register_pe_category)(uint32_t screen_id, const uint16_t *title_utf16, size_t title_len);
    void *(__cdecl *get_pe_player_ptr)(void);
    bool  (__cdecl *refresh_pe_preview)(void);

    bool  (__cdecl *update_choice_items)(uint32_t option_id, size_t choice_count, const uint16_t *const *choices_utf16);
    bool  (__cdecl *register_screen_open_callback)(uint32_t screen_id, void *user_data, UIExtActionFn callback);
    bool  (__cdecl *register_gooey_menu_item)(
        uint32_t movie_id,
        uint32_t insert_before_label_hash,
        const uint16_t *label_utf16,
        size_t label_len,
        uint32_t target_screen_id
    );
} UIExtApi;

/* Resolves menu_hook_core.asi exports in the current process. Returns true on success. */
static inline bool uiext_load(UIExtApi *out) {
    HMODULE mod;
    if (!out) return false;
    mod = GetModuleHandleW(L"menu_hook_core.asi");
    if (!mod) mod = GetModuleHandleW(L"UIExtensions.asi");
    if (!mod) return false;

    #define UIEXT_RESOLVE(field, sym, type) \
        out->field = (type)GetProcAddress(mod, sym)

    UIEXT_RESOLVE(get_version,            "nba2k14_menu_get_version",            uint32_t (__cdecl *)(void));
    UIEXT_RESOLVE(alloc_option_id,        "nba2k14_menu_alloc_option_id",        uint32_t (__cdecl *)(void));
    UIEXT_RESOLVE(alloc_screen_id,        "nba2k14_menu_alloc_screen_id",        uint32_t (__cdecl *)(const char *, const char *));
    UIEXT_RESOLVE(register_toggle,        "nba2k14_menu_register_toggle",        bool (__cdecl *)(const NativeToggleDesc *));
    UIEXT_RESOLVE(register_slider,        "nba2k14_menu_register_slider",        bool (__cdecl *)(const NativeSliderDesc *));
    UIEXT_RESOLVE(register_choice,        "nba2k14_menu_register_choice",        bool (__cdecl *)(const NativeChoiceDesc *));
    UIEXT_RESOLVE(register_header,        "nba2k14_menu_register_header",        bool (__cdecl *)(const NativeHeaderDesc *));
    UIEXT_RESOLVE(set_option_visible,     "nba2k14_menu_set_option_visible",     bool (__cdecl *)(uint32_t, bool));
    UIEXT_RESOLVE(override_slider_bounds, "nba2k14_menu_override_slider_bounds", bool (__cdecl *)(uint32_t, int32_t, int32_t, int32_t));
    UIEXT_RESOLVE(show_modal,             "nba2k14_menu_show_modal",             bool (__cdecl *)(const uint16_t *, size_t));
    UIEXT_RESOLVE(open_config_screen,     "nba2k14_menu_open_config_screen",     bool (__cdecl *)(uint32_t, const uint16_t *, size_t, void *, UIExtActionFn, UIExtActionFn));
    UIEXT_RESOLVE(open_config_screen_on,  "nba2k14_menu_open_config_screen_on",  bool (__cdecl *)(uintptr_t, uint32_t, const uint16_t *, size_t, void *, UIExtActionFn, UIExtActionFn));
    UIEXT_RESOLVE(register_hook_menu,     "nba2k14_menu_register_hook_menu",     bool (__cdecl *)(const uint16_t *, size_t, const uint16_t *, size_t, const uint16_t *, size_t, uint32_t));
    UIEXT_RESOLVE(register_hook_menu_ex,  "nba2k14_menu_register_hook_menu_ex",  bool (__cdecl *)(const uint16_t *, size_t, const uint16_t *, size_t, const uint16_t *, size_t, const uint16_t *, size_t, const uint16_t *, size_t, uint32_t));
    UIEXT_RESOLVE(register_pe_category,          "nba2k14_menu_register_pe_category",          bool (__cdecl *)(uint32_t, const uint16_t *, size_t));
    UIEXT_RESOLVE(get_pe_player_ptr,             "nba2k14_menu_get_pe_player_ptr",             void *(__cdecl *)(void));
    UIEXT_RESOLVE(refresh_pe_preview,            "nba2k14_menu_refresh_pe_preview",            bool (__cdecl *)(void));
    UIEXT_RESOLVE(update_choice_items,           "nba2k14_menu_update_choice_items",           bool (__cdecl *)(uint32_t, size_t, const uint16_t *const *));
    UIEXT_RESOLVE(register_screen_open_callback, "nba2k14_menu_register_screen_open_callback", bool (__cdecl *)(uint32_t, void *, UIExtActionFn));
    UIEXT_RESOLVE(register_gooey_menu_item,      "nba2k14_menu_register_gooey_menu_item",      bool (__cdecl *)(uint32_t, uint32_t, const uint16_t *, size_t, uint32_t));

    #undef UIEXT_RESOLVE

    return out->get_version != NULL && out->register_toggle != NULL;
}

#ifdef __cplusplus
}
#endif

#endif /* NBA2K14_UI_EXTENSIONS_H */
