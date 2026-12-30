// The C side of core/ (Rust): see core/src/lib.rs for what each call does.
// `changed` may be called from any thread; every text returned is freed with
// raye_core_free.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include <cstdint>

extern "C" {
struct RayeApps;
RayeApps *raye_apps_open(const char *config);
char *raye_apps_lookup(const RayeApps *apps, const char *name, bool aliases);
void raye_apps_drop(RayeApps *apps);
struct RayeNotifications;
RayeNotifications *raye_notifications_open(const char *file, void (*changed)(void *), void *context);
char *raye_notifications_snapshot(const RayeNotifications *server);
void raye_notifications_ask(const RayeNotifications *server, const char *what, uint32_t id, const char *value);
struct RayeCore;
RayeCore *raye_core_open(void (*changed)(void *), void *context);
char *raye_core_windows(const RayeCore *core);
char *raye_core_front(const RayeCore *core);
char *raye_core_rows(const RayeCore *core, const char *question);
char *raye_core_move(const RayeCore *core, const char *question, uint32_t from, uint32_t to);
void raye_core_screens(const RayeCore *core, const char *screens);
void raye_core_act(const RayeCore *core, const char *window, uint32_t action);
void raye_core_toggle_desktop(const RayeCore *core);
bool raye_core_alive(const RayeCore *core);
struct RayeTray;
RayeTray *raye_tray_open(void (*changed)(void *), void *context);
char *raye_tray_items(const RayeTray *tray);
char *raye_tray_menu(const RayeTray *tray);
void raye_tray_ask(const RayeTray *tray, uint32_t what, const char *key, int32_t a, int32_t b, const char *token);
struct RayeIcons;
RayeIcons *raye_icons_open(const char *file, const char *plasma);
char *raye_icons_ask(RayeIcons *icons, const char *question);
uint32_t raye_icons_next(const char *cells, uint32_t from, int32_t x, int32_t y);
struct RayeDrives;
RayeDrives *raye_drives_open(void (*changed)(void *), void *context);
void raye_drives_close(RayeDrives *drives);
char *raye_drives_state(const RayeDrives *drives);
void raye_drives_ask(const RayeDrives *drives, uint32_t what, const char *id);
void raye_clipboard_open(const RayeCore *core, const char *settings, const char *history);
void raye_core_free(char *text);
}
