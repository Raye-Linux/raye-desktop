// What the rest of the session asks the shell for, over D-Bus:
//   org.raye.Desktop       /Shell               Raye's own programs and keys
//   org.kde.plasmashell    /PlasmaShell         Start, for programs written for Plasma,
//                                               and the wallpaper from Settings
//                          /org/kde/osdService  the volume and brightness displays,
//                                               asked for by the media key and power services
//
// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include <QDBusConnection>
#include <QDBusContext>
#include <QObject>
#include <qqmlregistration.h>

class ShellBus : public QObject
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.raye.Desktop")
    QML_ELEMENT
    QML_SINGLETON

public:
    static constexpr const char *service = "org.raye.Desktop";
    static constexpr const char *path = "/Shell";
    static constexpr const char *plasmaService = "org.kde.plasmashell";

    explicit ShellBus(QObject *parent = nullptr);

public Q_SLOTS:
    void Toggle(const QString &what) { Q_EMIT toggle(what); }

Q_SIGNALS:
    void toggle(const QString &what);
    void osd(const QString &what);
};

class PlasmaShellBus : public QObject, protected QDBusContext
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.kde.PlasmaShell")

public:
    using QObject::QObject;

public Q_SLOTS:
    void activateLauncherMenu() { Q_EMIT launcher(); }
    QString evaluateScript(const QString &script);

Q_SIGNALS:
    void launcher();
};

// The levels are read from the sound server and the power service, not from
// the call, so what shows is what is set.
class OsdBus : public QObject
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.kde.osdService")

public:
    using QObject::QObject;

public Q_SLOTS:
    void volumeChanged(int) { Q_EMIT asked(QStringLiteral("volume")); }
    void volumeChanged(int, int) { Q_EMIT asked(QStringLiteral("volume")); }
    void microphoneVolumeChanged(int) { Q_EMIT asked(QStringLiteral("microphone")); }
    void brightnessChanged(int) { Q_EMIT asked(QStringLiteral("brightness")); }
    void screenBrightnessChanged(int, int, const QString &, const QString &, int) { Q_EMIT asked(QStringLiteral("brightness")); }

Q_SIGNALS:
    void asked(const QString &what);
};
