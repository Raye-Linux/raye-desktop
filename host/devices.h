// The removable drives: Raye's own drives applet (raye-shell), which mounts,
// ejects and says so, run here without a Plasma desktop round it.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include <QObject>
#include <qqmlregistration.h>

class Devices : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    // hasDevices, rows, eject(udi), open(udi); null when it is not installed
    Q_PROPERTY(QObject *drives READ drives CONSTANT)

public:
    using QObject::QObject;
    QObject *drives();

private:
    QObject *m_drives = nullptr;
};
