// SPDX-License-Identifier: GPL-3.0-or-later
#include "notifications.h"

#include "appinfo.h"

#include <QJsonDocument>
#include <QQmlEngine>
#include <QStandardPaths>

using namespace Qt::StringLiterals;

Notifications *Notifications::self()
{
    // The Rust worker calls back throughout the lifetime of the process.
    static auto *instance = new Notifications;
    return instance;
}

Notifications *Notifications::create(QQmlEngine *, QJSEngine *)
{
    QJSEngine::setObjectOwnership(self(), QJSEngine::CppOwnership);
    return self();
}

Notifications::Notifications()
{
    const auto path = QStandardPaths::writableLocation(QStandardPaths::GenericStateLocation)
        + u"/raye-desktop/notifications.json"_s;
    m_server = raye_notifications_open(path.toUtf8().constData(), [](void *context) {
        auto *model = static_cast<Notifications *>(context);
        if (!model->m_pending.exchange(true))
            QMetaObject::invokeMethod(model, &Notifications::refresh, Qt::QueuedConnection);
    }, this);
}

void Notifications::refresh()
{
    m_pending = false;
    char *text = raye_notifications_snapshot(m_server);
    const auto state = QJsonDocument::fromJson(QByteArray(text)).toVariant().toMap();
    raye_core_free(text);
    beginResetModel();
    m_unread = state.value(u"unread"_s).toInt();
    const qint64 until = state.value(u"until"_s).toLongLong();
    m_until = until > 0 ? QDateTime::fromMSecsSinceEpoch(until) : QDateTime();
    m_rows.clear();
    m_toast.clear();
    const auto entries = state.value(u"entries"_s).toList();
    for (const auto &value : entries) {
        auto row = value.toMap();
        row.insert(u"applicationName"_s, row.value(u"appName"_s));
        // an app often gives only the name of its desktop entry
        const QString entry = row.value(u"desktopEntry"_s).toString();
        const QVariantMap app = entry.isEmpty() ? QVariantMap() : AppInfo::find(entry);
        const QString icon = row.value(u"appIcon"_s).toString();
        row.insert(u"applicationIconName"_s, icon.isEmpty() ? app.value(u"icon"_s).toString() : icon);
        if (row.value(u"appName"_s).toString().isEmpty())
            row.insert(u"applicationName"_s, app.value(u"name"_s));
        row.insert(u"created"_s, QDateTime::fromMSecsSinceEpoch(row.value(u"createdMs"_s).toLongLong()));
        row.insert(u"type"_s, 1);
        const auto actions = row.take(u"actions"_s).toStringList();
        QStringList keys, labels;
        bool hasDefault = false;
        for (qsizetype i = 0; i + 1 < actions.size(); i += 2) {
            if (actions.at(i) == "default"_L1)
                hasDefault = true;
            else {
                keys << actions.at(i);
                labels << actions.at(i + 1);
            }
        }
        row.insert(u"actionNames"_s, keys);
        row.insert(u"actionLabels"_s, labels);
        row.insert(u"hasDefaultAction"_s, hasDefault);
        if (row.value(u"id"_s).toUInt() == state.value(u"toast"_s).toUInt())
            m_toast = row;
        m_rows.append(row);
    }
    endResetModel();
    Q_EMIT changed();
}

int Notifications::rowCount(const QModelIndex &parent) const { return parent.isValid() ? 0 : int(m_rows.size()); }

QHash<int, QByteArray> Notifications::roleNames() const
{
    static const QHash<int, QByteArray> roles = [] {
        QHash<int, QByteArray> names;
        int role = Qt::UserRole;
        for (auto key : {"applicationName", "applicationIconName", "summary", "body", "created", "type",
                         "actionNames", "actionLabels", "hasDefaultAction", "urgency", "desktopEntry",
                         "notifyRcName", "isGroup", "isInGroup", "image"})
            names.insert(++role, key);
        return names;
    }();
    return roles;
}

QVariant Notifications::data(const QModelIndex &index, int role) const
{
    if (!checkIndex(index, CheckIndexOption::IndexIsValid))
        return {};
    return m_rows.at(index.row()).value(QString::fromUtf8(roleNames().value(role)));
}

uint Notifications::idAt(int row) const { return m_rows.value(row).value(u"id"_s).toUInt(); }
void Notifications::markRead() { raye_notifications_ask(m_server, "read", 0, nullptr); }
void Notifications::clearAll() { raye_notifications_ask(m_server, "clear", 0, nullptr); }
void Notifications::dismiss(uint id) { raye_notifications_ask(m_server, "dismiss", id, nullptr); }
void Notifications::invoke(uint id, const QString &action)
{
    raye_notifications_ask(m_server, "invoke", id, action.toUtf8().constData());
}
void Notifications::setUntil(const QDateTime &until)
{
    raye_notifications_ask(m_server, "until", 0, QByteArray::number(until.isValid() ? until.toMSecsSinceEpoch() : 0).constData());
}

FocusSettings::FocusSettings()
{
    connect(Notifications::self(), &Notifications::changed, this, &FocusSettings::changed);
}

ActionCenterHistory::ActionCenterHistory()
{
    setSourceModel(Notifications::self());
    connect(Notifications::self(), &Notifications::changed, this, &ActionCenterHistory::changed);
}

void Notifications::registerViewAdapters(QQmlEngine &engine)
{
    // The installed quick settings views import this module. Where Plasma is
    // installed too there is one on the disk, with a server of its own: ours
    // (compat/notificationmanager) is looked for first.
    engine.addImportPath(u":/raye-compat"_s);
    qmlRegisterType<FocusSettings>("org.kde.notificationmanager", 1, 0, "Settings");
    qmlRegisterType<ActionCenterHistory>("org.kde.notificationmanager", 1, 0, "Notifications");
}
