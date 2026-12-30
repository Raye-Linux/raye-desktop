// SPDX-License-Identifier: GPL-3.0-or-later

#include "shellbus.h"

#include "plasmascript.h"

#include <KConfig>
#include <KConfigGroup>
#include <KLocalizedString>

#include <QDBusMessage>
#include <QDir>
#include <QFile>
#include <QProcess>
#include <QStandardPaths>

using namespace Qt::StringLiterals;

ShellBus::ShellBus(QObject *parent)
    : QObject(parent)
{
    auto *plasma = new PlasmaShellBus(this);
    connect(plasma, &PlasmaShellBus::launcher, this, [this] { Q_EMIT toggle(QStringLiteral("start")); });
    auto *levels = new OsdBus(this);
    connect(levels, &OsdBus::asked, this, &ShellBus::osd);
    connect(levels, &OsdBus::told, this, &ShellBus::osdOf);

    auto *saver = new ScreenSaverBus(QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation) + u"/raye-desktop"_s, this);
    connect(saver, &ScreenSaverBus::lock, this, [] { QProcess::startDetached(u"raye-desktop-lock"_s, {}); });
    connect(saver, &ScreenSaverBus::awakeChanged, this, [] {
        QProcess::startDetached(u"systemctl"_s, {u"--user"_s, u"--no-block"_s, u"try-restart"_s, u"raye-desktop-idle.service"_s});
    });

    // main() holds the names already; the objects come once the QML can answer
    QDBusConnection session = QDBusConnection::sessionBus();
    session.registerObject(QString::fromLatin1(path), this, QDBusConnection::ExportAllSlots);
    session.registerObject(QStringLiteral("/PlasmaShell"), plasma, QDBusConnection::ExportAllSlots);
    session.registerObject(QStringLiteral("/org/kde/osdService"), levels, QDBusConnection::ExportAllSlots);
    session.registerObject(QStringLiteral("/ScreenSaver"), saver, QDBusConnection::ExportAllSlots);
    session.registerObject(QStringLiteral("/org/freedesktop/ScreenSaver"), saver, QDBusConnection::ExportAllSlots);
}

ScreenSaverBus::ScreenSaverBus(const QString &folder, QObject *parent)
    : QObject(parent)
    , m_folder(folder)
{
    m_callers.setConnection(QDBusConnection::sessionBus());
    m_callers.setWatchMode(QDBusServiceWatcher::WatchForUnregistration);
    connect(&m_callers, &QDBusServiceWatcher::serviceUnregistered, this, &ScreenSaverBus::left);
    update(); // a shell that crashed may have left `awake`
}

bool ScreenSaverBus::GetActive() const { return QFile::exists(m_folder + u"/locked"_s); }

uint ScreenSaverBus::Inhibit(const QString &, const QString &)
{
    const QString caller = calledFromDBus() ? message().service() : QString();
    m_awake.insert(++m_last, caller);
    if (!caller.isEmpty())
        m_callers.addWatchedService(caller);
    update();
    return m_last;
}

void ScreenSaverBus::UnInhibit(uint cookie)
{
    m_awake.remove(cookie);
    update();
}

// an app that ends without a word does not keep the screen on for ever
void ScreenSaverBus::left(const QString &caller)
{
    m_callers.removeWatchedService(caller);
    m_awake.removeIf([&](const auto &one) { return one.value() == caller; });
    update();
}

void ScreenSaverBus::update()
{
    const QString file = m_folder + u"/awake"_s;
    if (m_awake.isEmpty() == !QFile::exists(file))
        return;
    if (m_awake.isEmpty()) {
        QFile::remove(file);
    } else {
        QDir().mkpath(m_folder);
        QFile mark(file);
        if (!mark.open(QIODevice::WriteOnly))
            qWarning("raye-desktop-shell: the screen cannot be kept on: %s", qPrintable(mark.errorString()));
    }
    Q_EMIT awakeChanged();
}

QString PlasmaShellBus::evaluateScript(const QString &script)
{
    KConfig raye(QStringLiteral("rayeshellrc"));
    KConfigGroup bar = raye.group(QStringLiteral("Taskbar"));
    PlasmaScript::Taskbar taskbar;
    taskbar.location = bar.readEntry("Position", taskbar.location);
    if (bar.readEntry("AutoHide", false))
        taskbar.hiding = QStringLiteral("autohide");
    taskbar.height = bar.readEntry("BarHeight", taskbar.height);
    const QString file = PlasmaScript::settingsFile(QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation), true);
    const PlasmaScript::Result result = PlasmaScript::run(script, file, taskbar);
    if (!result.ok) {
        qWarning("raye-desktop-shell: a script did not run: %s", qPrintable(result.output));
        if (calledFromDBus())
            sendErrorReply(QDBusError::Failed, result.output);
    } else if (result.taskbar != taskbar) {
        // the taskbar follows these at once
        if (result.taskbar.location != taskbar.location)
            bar.writeEntry("Position", result.taskbar.location, KConfig::Notify);
        if (result.taskbar.hiding != taskbar.hiding)
            bar.writeEntry("AutoHide", result.taskbar.hiding != QLatin1String("none"), KConfig::Notify);
        if (result.taskbar.height != taskbar.height)
            bar.writeEntry("BarHeight", result.taskbar.height, KConfig::Notify);
        raye.sync();
    }
    return result.output;
}

// The words are Plasma's own, for its translations.
namespace
{
QString words(const char *context, const char *text) { return ki18ndc("plasmashell", context, text).toString(); }
}

void OsdBus::mediaPlayerVolumeChanged(int percent, const QString &player, const QString &icon)
{
    if (percent > 0)
        Q_EMIT told(icon, percent);
    else
        Q_EMIT told(icon, ki18ndc("plasmashell", "OSD informing that some media app is muted, eg. Amarok Muted", "%1 Muted").subs(player).toString());
}

void OsdBus::brightnessChanged(int percent) { Q_EMIT told(u"video-display-brightness"_s, percent); }

void OsdBus::screenBrightnessChanged(int percent, const QString &, const QString &, int, const QRect &screen)
{
    Q_EMIT told(u"video-display-brightness"_s, percent, screen);
}

void OsdBus::keyboardBrightnessChanged(int percent) { Q_EMIT told(u"input-keyboard-brightness"_s, percent); }
void OsdBus::kbdLayoutChanged(const QString &layout) { Q_EMIT told(u"keyboard-layout"_s, layout); }
void OsdBus::virtualDesktopChanged(const QString &name) { Q_EMIT told(u"preferences-system-windows-effect-fadedesktop"_s, name); }
void OsdBus::showText(const QString &icon, const QString &text) { Q_EMIT told(icon, text); }

void OsdBus::touchpadEnabledChanged(bool on)
{
    Q_EMIT told(on ? u"input-touchpad-on"_s : u"input-touchpad-off"_s,
                on ? words("touchpad was enabled, keep short", "Touchpad On") : words("touchpad was disabled, keep short", "Touchpad Off"));
}

void OsdBus::wifiEnabledChanged(bool on)
{
    Q_EMIT told(on ? u"network-wireless-on"_s : u"network-wireless-off"_s,
                on ? words("wireless lan was enabled, keep short", "Wifi On") : words("wireless lan was disabled, keep short", "Wifi Off"));
}

void OsdBus::bluetoothEnabledChanged(bool on)
{
    Q_EMIT told(on ? u"preferences-system-bluetooth"_s : u"preferences-system-bluetooth-inactive"_s,
                on ? words("Bluetooth was enabled, keep short", "Bluetooth On") : words("Bluetooth was disabled, keep short", "Bluetooth Off"));
}

void OsdBus::wwanEnabledChanged(bool on)
{
    Q_EMIT told(on ? u"network-mobile-on"_s : u"network-mobile-off"_s,
                on ? words("mobile internet was enabled, keep short", "Mobile Internet On")
                   : words("mobile internet was disabled, keep short", "Mobile Internet Off"));
}

void OsdBus::virtualKeyboardEnabledChanged(bool on)
{
    Q_EMIT told(on ? u"input-keyboard-virtual-on"_s : u"input-keyboard-virtual-off"_s,
                on ? words("on screen keyboard was enabled because physical keyboard got unplugged, keep short", "On-Screen Keyboard Activated")
                   : words("on screen keyboard was disabled because physical keyboard was plugged in, keep short", "On-Screen Keyboard Deactivated"));
}

void OsdBus::powerManagementInhibitedChanged(bool on)
{
    Q_EMIT told(on ? u"video-card-inactive"_s : u"sleep"_s,
                on ? words("power management was inhibited, keep short", "Sleep and Screen Locking Blocked")
                   : words("power management was uninhibited, keep short", "Sleep and Screen Locking Unblocked"));
}

void OsdBus::powerProfileChanged(const QString &profile)
{
    if (profile == "power-saver"_L1)
        Q_EMIT told(u"battery-profile-powersave"_s, words("Power profile was changed to power save mode, keep short", "Power Save Mode"));
    else if (profile == "balanced"_L1)
        Q_EMIT told(u"speedometer"_s, words("Power profile was changed to balanced mode, keep short", "Balanced Power Mode"));
    else if (profile == "performance"_L1)
        Q_EMIT told(u"battery-profile-performance"_s, words("Power profile was changed to performance mode, keep short", "Performance Mode"));
}
