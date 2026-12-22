// SPDX-License-Identifier: GPL-3.0-or-later

#include "shellbus.h"

#include "plasmascript.h"

#include <KConfig>
#include <KConfigGroup>

#include <QStandardPaths>

ShellBus::ShellBus(QObject *parent)
    : QObject(parent)
{
    auto *plasma = new PlasmaShellBus(this);
    connect(plasma, &PlasmaShellBus::launcher, this, [this] { Q_EMIT toggle(QStringLiteral("start")); });
    auto *levels = new OsdBus(this);
    connect(levels, &OsdBus::asked, this, &ShellBus::osd);

    // main() holds the names already; the objects come once the QML can answer
    QDBusConnection session = QDBusConnection::sessionBus();
    session.registerObject(QString::fromLatin1(path), this, QDBusConnection::ExportAllSlots);
    session.registerObject(QStringLiteral("/PlasmaShell"), plasma, QDBusConnection::ExportAllSlots);
    session.registerObject(QStringLiteral("/org/kde/osdService"), levels, QDBusConnection::ExportAllSlots);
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
