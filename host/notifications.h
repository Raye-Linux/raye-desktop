// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once

#include "raye_desktop_core.h"
#include <QAbstractListModel>
#include <QDateTime>
#include <QIdentityProxyModel>
#include <QQmlEngine>
#include <QVariantMap>
#include <qqmlregistration.h>
#include <atomic>

class Notifications : public QAbstractListModel
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_PROPERTY(int unread READ unread NOTIFY changed)
    Q_PROPERTY(QDateTime until READ until WRITE setUntil NOTIFY changed)
    Q_PROPERTY(QVariantMap toast READ toast NOTIFY changed)

public:
    static Notifications *self();
    static Notifications *create(QQmlEngine *, QJSEngine *);
    static void registerViewAdapters(QQmlEngine &engine);
    int rowCount(const QModelIndex &parent = {}) const override;
    QHash<int, QByteArray> roleNames() const override;
    QVariant data(const QModelIndex &index, int role) const override;
    int unread() const { return m_unread; }
    QDateTime until() const { return m_until; }
    QVariantMap toast() const { return m_toast; }
    void setUntil(const QDateTime &until);
    Q_INVOKABLE uint idAt(int row) const;
    Q_INVOKABLE void markRead();
    Q_INVOKABLE void clearAll();
    Q_INVOKABLE void dismiss(uint id);
    Q_INVOKABLE void invoke(uint id, const QString &action);

Q_SIGNALS:
    void changed();

private:
    Notifications();
    void refresh();
    RayeNotifications *m_server = nullptr;
    std::atomic_bool m_pending = false;
    int m_unread = 0;
    QDateTime m_until;
    QVariantMap m_toast;
    QList<QVariantMap> m_rows;
};

// raye-shell API 2 loads its quick settings from disk. Both views use
// the same history and focus state as the native notification centre.
class FocusSettings : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QDateTime notificationsInhibitedUntil READ until WRITE setUntil RESET reset NOTIFY changed)
    Q_PROPERTY(bool notificationsInhibitedByApplication READ inhibited CONSTANT)
public:
    FocusSettings();
    QDateTime until() const { return Notifications::self()->until(); }
    void setUntil(const QDateTime &value) { Notifications::self()->setUntil(value); }
    void reset() { setUntil({}); }
    bool inhibited() const { return false; }
    Q_INVOKABLE void save() {}
    Q_INVOKABLE void revokeApplicationInhibitions() {}
Q_SIGNALS:
    void changed();
};

class ActionCenterHistory : public QIdentityProxyModel
{
    Q_OBJECT
    Q_PROPERTY(int count READ count NOTIFY changed)
    Q_PROPERTY(bool showExpired MEMBER showExpired)
    Q_PROPERTY(bool showDismissed MEMBER showDismissed)
    Q_PROPERTY(bool showJobs MEMBER showJobs)
    Q_PROPERTY(int groupMode MEMBER groupMode)
    Q_PROPERTY(int sortMode MEMBER sortMode)
public:
    enum Option { GroupDisabled, SortByDate, ClearHistory };
    Q_ENUM(Option)
    ActionCenterHistory();
    int count() const { return rowCount(); }
    Q_INVOKABLE void clear(int) { Notifications::self()->clearAll(); }
Q_SIGNALS:
    void changed();
private:
    bool showExpired = true, showDismissed = true, showJobs = false;
    int groupMode = GroupDisabled, sortMode = SortByDate;
};
