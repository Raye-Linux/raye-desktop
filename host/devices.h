// The removable drives: the menu of the taskbar's drives button and the
// toasts, with the words and the AutoPlay settings of Raye's own drives
// applet (raye-shell). The work is in the Rust core, on UDisks2.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include "raye_desktop_core.h"

#include <QHash>
#include <QJsonArray>
#include <QJsonObject>
#include <QObject>
#include <QVariantList>
#include <qqmlregistration.h>

#include <atomic>

class Devices : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_PROPERTY(bool hasDevices READ hasDevices NOTIFY changed)
    // [{ kind: "eject" | "open" | "separator", udi, text, detail }]
    Q_PROPERTY(QVariantList rows READ rows NOTIFY changed)

public:
    explicit Devices(QObject *parent = nullptr);
    ~Devices() override;

    bool hasDevices() const { return !m_devices.isEmpty(); }
    QVariantList rows() const { return menuRows(m_devices); }

    // the drives are looked for from here on, not before the desktop is up
    Q_INVOKABLE void start();
    Q_INVOKABLE void eject(const QString &drive);
    Q_INVOKABLE void open(const QString &volume);

    static QVariantList menuRows(const QJsonArray &devices);

Q_SIGNALS:
    void changed();
    // a folder to show in Files
    void opened(const QUrl &folder);

private Q_SLOTS:
    void answered(uint id, const QString &action);
    void closed(uint id);

private:
    void refresh();
    void plugged(const QJsonObject &device);
    void notify(const QString &title, const QString &body, const QStringList &actions = {}, const QString &volume = {});

    RayeDrives *m_drives = nullptr;
    std::atomic_bool m_pending = false;
    bool m_first = true;
    QJsonArray m_devices;
    // toasts waiting for a click: notification id -> volume
    QHash<uint, QString> m_toasts;
};
