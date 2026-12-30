// What the rest of the session asks the shell for, over D-Bus:
//   org.raye.Desktop       /Shell               Raye's own programs and keys
//   org.kde.plasmashell    /PlasmaShell         Start, for programs written for Plasma,
//                                               and the wallpaper from Settings
//                          /org/kde/osdService  the volume and brightness displays,
//                                               asked for by the media key and power services
//   org.freedesktop.ScreenSaver                 lock, and keep the screen on
//
// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include <QDBusConnection>
#include <QDBusContext>
#include <QDBusServiceWatcher>
#include <QHash>
#include <QObject>
#include <QRect>
#include <QVariant>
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
    void ActivateTask(int index) { Q_EMIT activateTask(index); }
    void Osd(const QString &what) { Q_EMIT osd(what); }

Q_SIGNALS:
    void toggle(const QString &what);
    void activateTask(int index);
    void osd(const QString &what);
    // a display with its own words: `value` is a percentage or a text, `screen`
    // the one it is about (empty: the one with the focus)
    void osdOf(const QString &icon, const QVariant &value, const QRect &screen);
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

// org.freedesktop.ScreenSaver: Start's Lock, and the apps that keep the screen
// on. The lock itself is not in this process (raye-desktop-lock).
class ScreenSaverBus : public QObject, protected QDBusContext
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.freedesktop.ScreenSaver")

public:
    static constexpr const char *service = "org.freedesktop.ScreenSaver";

    // `folder` is where raye-desktop-lock looks for `awake` and keeps `locked`
    explicit ScreenSaverBus(const QString &folder, QObject *parent = nullptr);

public Q_SLOTS:
    void Lock() { Q_EMIT lock(); }
    bool GetActive() const;
    uint Inhibit(const QString &app, const QString &reason);
    void UnInhibit(uint cookie);

Q_SIGNALS:
    void lock();
    // no app keeps the screen on any more: the waiting starts again
    void rested();

private:
    void left(const QString &caller);
    void update();

    QString m_folder;
    QDBusServiceWatcher m_callers;
    QHash<uint, QString> m_awake; // cookie -> who asked
    uint m_last = 0;
};

// The levels of the sound are read from the sound server, not from the call,
// so what shows is what is set. The arguments are those of Plasma's service:
// a call with others is refused, and nothing shows.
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
    void mediaPlayerVolumeChanged(int percent, const QString &player, const QString &icon);
    void brightnessChanged(int percent);
    void screenBrightnessChanged(int percent, const QString &id, const QString &label, int priority, const QRect &screen);
    void keyboardBrightnessChanged(int percent);
    void kbdLayoutChanged(const QString &layout);
    void virtualDesktopChanged(const QString &name);
    void touchpadEnabledChanged(bool on);
    void wifiEnabledChanged(bool on);
    void bluetoothEnabledChanged(bool on);
    void wwanEnabledChanged(bool on);
    void virtualKeyboardEnabledChanged(bool on);
    void powerManagementInhibitedChanged(bool on);
    void powerProfileChanged(const QString &profile);
    void showText(const QString &icon, const QString &text);

Q_SIGNALS:
    void asked(const QString &what);
    void told(const QString &icon, const QVariant &value, const QRect &screen = {});
};
