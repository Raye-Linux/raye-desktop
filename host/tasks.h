// The buttons of one taskbar: the model and the controller TaskBar.qml (from
// the installed Raye taskbar) works with. The rows come from the Rust core.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include "appinfo.h"

#include <QAbstractListModel>
#include <QJsonArray>
#include <QJsonObject>
#include <QRect>
#include <QStringList>
#include <QUrl>
#include <QVariantList>
#include <qqmlregistration.h>

class Tasks : public QAbstractListModel
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QStringList pinned READ pinned WRITE setPinned NOTIFY questionChanged)
    Q_PROPERTY(bool grouped READ grouped WRITE setGrouped NOTIFY questionChanged)
    Q_PROPERTY(bool showPins READ showPins WRITE setShowPins NOTIFY questionChanged)
    // only the windows of this screen; empty: of every screen
    Q_PROPERTY(QRect onlyScreen READ onlyScreen WRITE setOnlyScreen NOTIFY questionChanged)
    Q_PROPERTY(int count READ rowCount NOTIFY revisionChanged)
    // goes up with every change, for bindings on the functions below
    Q_PROPERTY(int revision READ revision NOTIFY revisionChanged)

public:
    // the names TaskBar.qml reads, those of Plasma's tasks model
    enum Role {
        AppName = Qt::UserRole + 1, AppId, LauncherUrlWithoutIcon, IsLauncher, IsStartup, IsActive,
        IsMinimized, IsDemandingAttention, ChildCount
    };

    explicit Tasks(QObject *parent = nullptr);

    int rowCount(const QModelIndex &parent = {}) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

    QStringList pinned() const { return m_pinned; }
    void setPinned(const QStringList &pinned);
    bool grouped() const { return m_grouped; }
    void setGrouped(bool grouped);
    bool showPins() const { return m_showPins; }
    void setShowPins(bool show);
    QRect onlyScreen() const { return m_onlyScreen; }
    void setOnlyScreen(const QRect &screen);
    int revision() const { return m_revision; }

    // new rows in place of the old ones, moving and changing as few as possible
    void setRows(const QJsonArray &rows);

    Q_INVOKABLE QVariantMap counts() const;
    Q_INVOKABLE void activate(int row);
    Q_INVOKABLE void minimize(int row);
    Q_INVOKABLE void cycle(int row);
    Q_INVOKABLE void close(int row);
    Q_INVOKABLE void activateWindow(int row, int child);
    Q_INVOKABLE void closeWindow(int row, int child);
    Q_INVOKABLE QString desktopId(int row) const;
    Q_INVOKABLE QVariantList windowsOf(int row) const;
    // { app, windows: [{ id, pid, child }] }, to find a button again after it
    // moved; nothing past the last row
    Q_INVOKABLE QVariant taskAt(int row) const;
    // { appId, appName, pids }: whose sound it is
    Q_INVOKABLE QVariantMap task(int row) const;
    Q_INVOKABLE void openUrls(int row, const QList<QUrl> &urls);
    Q_INVOKABLE bool isPinned(int row) const;
    Q_INVOKABLE void togglePin(int row);
    Q_INVOKABLE void move(int from, int to);

Q_SIGNALS:
    void questionChanged();
    void revisionChanged();
    // the user changed the pins here: the settings are to follow
    void pinsWanted(const QStringList &pins);

private:
    QJsonObject row(int i) const;
    QJsonArray windows(int i) const { return row(i).value(QLatin1String("windows")).toArray(); }
    QString windowId(int row, int child) const;
    QByteArray question();
    void refresh();

    AppInfo m_apps;
    QList<QJsonObject> m_rows;
    QStringList m_pinned;
    bool m_grouped = true;
    bool m_showPins = true;
    QRect m_onlyScreen;
    int m_revision = 0;
};
