// Which app a window belongs to: its desktop entry, found from the class
// labwc reports (the Wayland app id, or the X11 class).
//
// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include <QUrl>
#include <QObject>
#include <QVariantMap>
#include <qqmlregistration.h>

class AppInfo : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON

public:
    explicit AppInfo(QObject *parent = nullptr);

    // { id: "org.kde.dolphin.desktop", name, icon }, empty when no entry fits
    // one of the actions in an app's entry
    Q_INVOKABLE static void runAction(const QString &desktopId, const QString &action);
    Q_INVOKABLE QVariantMap forClass(const QString &windowClass, const QString &initialClass = QString());
    // name and icon of an entry by its desktop id
    Q_INVOKABLE QVariantMap forDesktopId(const QString &desktopId);
    // { address: entry } for a client list
    Q_INVOKABLE QVariantMap forClients(const QVariantList &clients);

    // an entry by its desktop id
    static QVariantMap find(const QString &desktopId);

    // the desktop id for a class
    static QString lookup(const QString &windowClass);

    static void openUrls(const QString &desktopId, const QList<QUrl> &urls);

Q_SIGNALS:
    void changed();
};
