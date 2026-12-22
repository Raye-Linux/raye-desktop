// SPDX-License-Identifier: GPL-3.0-or-later

#include "shellbus.h"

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
