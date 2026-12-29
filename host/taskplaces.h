// Taskbar button geometry hook for minimize animations.
// The wlroots backend currently ignores minimize geometry.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include <QObject>
#include <QQuickItem>
#include <qqmlregistration.h>

class TaskPlaces : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON

public:
    explicit TaskPlaces(QObject *parent = nullptr);

    Q_INVOKABLE void tell(const QStringList &windows, QQuickItem *button) const;
};
