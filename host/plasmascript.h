// The part of Plasma's desktop scripting that Raye Settings and
// plasma-apply-wallpaperimage use, for a session without plasmashell: the
// desktops' wallpaper and the taskbar applets' settings. It works on Plasma's
// own file, so a choice made in one session is there in the other.
//
// A script changes something only when it ran to its end. The panel's edge,
// hiding and height are Raye's own taskbar settings, handed back to the caller.
// Whatever would add or remove a panel or an applet stops the script.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include <QString>

namespace PlasmaScript
{
// the panel as Raye's settings have it
struct Taskbar {
    QString location = QStringLiteral("bottom");
    QString hiding = QStringLiteral("none"); // or autohide
    int height = 48;
    bool operator==(const Taskbar &) const = default;
};
struct Result {
    bool ok = false;
    QString output; // what the script printed, or why it stopped
    Taskbar taskbar; // as the script leaves it
};

// `appletsrc` is Plasma's file
Result run(const QString &script, const QString &appletsrc, const Taskbar &taskbar, int milliseconds = 5000);

// Plasma's file when it holds a desktop, else one of our own: a file made
// here under Plasma's name would leave its first sign-in without a taskbar.
// Empty when there is none and `make` is false.
QString settingsFile(const QString &configFolder, bool make = false);
}
