// SPDX-License-Identifier: GPL-3.0-or-later

#include "taskplaces.h"

#include "wayland-plasma-window-management-client-protocol.h"

#include <QGuiApplication>
#include <QQuickWindow>
#include <qpa/qplatformnativeinterface.h>

#include <algorithm>
#include <cstring>

TaskPlaces::TaskPlaces(QObject *parent)
    : QObject(parent)
{
    const auto *wayland = qGuiApp->nativeInterface<QNativeInterface::QWaylandApplication>();
    if (!wayland)
        return;
    // Qt reads the answers; those nobody listens to are dropped
    static const wl_registry_listener listener{found, [](void *, wl_registry *, uint32_t) {}};
    m_registry = wl_display_get_registry(wayland->display());
    wl_registry_add_listener(m_registry, &listener, this);
}

void TaskPlaces::found(void *self, wl_registry *registry, uint32_t name, const char *interface, uint32_t version)
{
    // windows by uuid: since 12
    if (std::strcmp(interface, org_kde_plasma_window_management_interface.name) != 0 || version < 12)
        return;
    static_cast<TaskPlaces *>(self)->m_windows = static_cast<org_kde_plasma_window_management *>(
        wl_registry_bind(registry, name, &org_kde_plasma_window_management_interface, std::min(version, 16u)));
}

void TaskPlaces::tell(const QStringList &windows, QQuickItem *button) const
{
    if (!m_windows || !button || !button->window() || !button->window()->isExposed())
        return;
    auto *surface = static_cast<wl_surface *>(
        QGuiApplication::platformNativeInterface()->nativeResourceForWindow(QByteArrayLiteral("surface"), button->window()));
    const QRect at = button->mapRectToScene(QRectF(0, 0, button->width(), button->height())).toRect();
    if (!surface || at.isEmpty() || at.x() < 0 || at.y() < 0)
        return;
    for (const QString &id : windows) {
        org_kde_plasma_window *window = org_kde_plasma_window_management_get_window_by_uuid(m_windows, id.toUtf8().constData());
        org_kde_plasma_window_set_minimized_geometry(window, surface, at.x(), at.y(), at.width(), at.height());
        org_kde_plasma_window_destroy(window);
    }
}
