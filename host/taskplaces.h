// Tells KWin where a window's taskbar button is, so that minimizing goes into
// it. Said over Qt's own connection: the place is on the taskbar's surface.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include <QObject>
#include <QQuickItem>
#include <qqmlregistration.h>

struct org_kde_plasma_window_management;
struct wl_registry;

class TaskPlaces : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON

public:
    explicit TaskPlaces(QObject *parent = nullptr);

    // windows by their KWin ids; button is on a taskbar that is shown
    Q_INVOKABLE void tell(const QStringList &windows, QQuickItem *button) const;

private:
    static void found(void *self, wl_registry *registry, uint32_t name, const char *interface, uint32_t version);

    wl_registry *m_registry = nullptr;
    org_kde_plasma_window_management *m_windows = nullptr;
};
