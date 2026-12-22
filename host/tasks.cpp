// SPDX-License-Identifier: GPL-3.0-or-later

#include "tasks.h"

#include "core.h"

#include <KIO/ApplicationLauncherJob>
#include <KService>
#include <KSycoca>

#include <algorithm>

using namespace Qt::StringLiterals;

Tasks::Tasks(QObject *parent)
    : QAbstractListModel(parent)
{
    connect(Core::self(), &Core::changed, this, &Tasks::refresh);
    connect(this, &Tasks::questionChanged, this, &Tasks::refresh);
    // an app installed or removed: its pin comes back or goes
    connect(KSycoca::self(), &KSycoca::databaseChanged, this, &Tasks::refresh);
    refresh();
}

int Tasks::rowCount(const QModelIndex &parent) const
{
    return parent.isValid() ? 0 : int(m_rows.size());
}

QHash<int, QByteArray> Tasks::roleNames() const
{
    return {{Qt::DisplayRole, "display"}, {Qt::DecorationRole, "decoration"}, {AppName, "AppName"},
            {AppId, "AppId"}, {LauncherUrlWithoutIcon, "LauncherUrlWithoutIcon"}, {IsLauncher, "IsLauncher"},
            {IsStartup, "IsStartup"}, {IsActive, "IsActive"}, {IsMinimized, "IsMinimized"},
            {IsDemandingAttention, "IsDemandingAttention"}, {ChildCount, "ChildCount"}};
}

QVariant Tasks::data(const QModelIndex &index, int role) const
{
    if (!checkIndex(index, CheckIndexOption::IndexIsValid))
        return {};
    const QJsonObject &r = m_rows.at(index.row());
    switch (role) {
    case Qt::DisplayRole: return r.value("title"_L1).toString();
    case Qt::DecorationRole: return r.value("icon"_L1).toString();
    case AppName: return r.value("appName"_L1).toString();
    case AppId: return r.value("appId"_L1).toString();
    case LauncherUrlWithoutIcon: {
        const QString id = r.value("desktopId"_L1).toString();
        return id.isEmpty() ? QString() : "applications:"_L1 + id;
    }
    case IsLauncher: return r.value("launcher"_L1).toBool();
    case IsStartup: return false;
    case IsActive: return r.value("active"_L1).toBool();
    case IsMinimized: return r.value("minimized"_L1).toBool();
    case IsDemandingAttention: return r.value("attention"_L1).toBool();
    case ChildCount: {
        const qsizetype n = r.value("windows"_L1).toArray().size();
        return n > 1 ? int(n) : 0;
    }
    }
    return {};
}

void Tasks::setPinned(const QStringList &pinned)
{
    if (m_pinned == pinned)
        return;
    m_pinned = pinned;
    Q_EMIT questionChanged();
}

void Tasks::setGrouped(bool grouped)
{
    if (m_grouped == grouped)
        return;
    m_grouped = grouped;
    Q_EMIT questionChanged();
}

void Tasks::setShowPins(bool show)
{
    if (m_showPins == show)
        return;
    m_showPins = show;
    Q_EMIT questionChanged();
}

void Tasks::setOnlyScreen(const QRect &screen)
{
    if (m_onlyScreen == screen)
        return;
    m_onlyScreen = screen;
    Q_EMIT questionChanged();
}

QByteArray Tasks::question()
{
    QJsonObject apps;
    const auto add = [&apps](const QString &key, const QVariantMap &app) {
        if (!app.isEmpty())
            apps.insert(key, QJsonObject::fromVariantMap(app));
    };
    for (const QString &id : std::as_const(m_pinned))
        add(id, m_apps.forDesktopId(id));
    const QJsonArray open = Core::self()->windows().array();
    for (const QJsonValue &w : open)
        add(w[0].toString(), m_apps.forClass(w[1].toString(), w[2].toString()));
    return QJsonDocument(QJsonObject{{"pinned"_L1, QJsonArray::fromStringList(m_pinned)},
                                     {"grouped"_L1, m_grouped},
                                     {"show_pins"_L1, m_showPins},
                                     {"screen"_L1, m_onlyScreen.isEmpty() ? QJsonValue() : QJsonValue(Core::rect(m_onlyScreen))},
                                     {"apps"_L1, apps}})
        .toJson(QJsonDocument::Compact);
}

void Tasks::refresh()
{
    if (Core::self()->isOpen())
        setRows(Core::self()->rows(question()).array());
}

void Tasks::setRows(const QJsonArray &rows)
{
    QList<QJsonObject> next;
    for (const QJsonValue &r : rows)
        next.append(r.toObject());
    if (next == m_rows)
        return;
    const auto key = [](const QJsonObject &r) { return r.value("key"_L1).toString(); };
    const auto find = [&key](const QList<QJsonObject> &list, const QString &k, qsizetype from) {
        const auto it = std::find_if(list.begin() + from, list.end(), [&](const QJsonObject &r) { return key(r) == k; });
        return it == list.end() ? qsizetype(-1) : qsizetype(it - list.begin());
    };
    for (qsizetype i = m_rows.size() - 1; i >= 0; --i) {
        if (find(next, key(m_rows.at(i)), 0) < 0) {
            beginRemoveRows({}, int(i), int(i));
            m_rows.removeAt(i);
            endRemoveRows();
        }
    }
    for (qsizetype i = 0; i < next.size(); ++i) {
        const qsizetype at = find(m_rows, key(next.at(i)), i);
        if (at < 0) {
            beginInsertRows({}, int(i), int(i));
            m_rows.insert(i, next.at(i));
            endInsertRows();
            continue;
        }
        if (at != i) {
            beginMoveRows({}, int(at), int(at), {}, int(i));
            m_rows.move(at, i);
            endMoveRows();
        }
        if (m_rows.at(i) != next.at(i)) {
            m_rows[i] = next.at(i);
            Q_EMIT dataChanged(index(int(i)), index(int(i)));
        }
    }
    ++m_revision;
    Q_EMIT revisionChanged();
}

QJsonObject Tasks::row(int i) const
{
    return i >= 0 && i < m_rows.size() ? m_rows.at(i) : QJsonObject();
}

QString Tasks::windowId(int row, int child) const
{
    return windows(row).at(std::max(0, child))["id"_L1].toString();
}

QVariantMap Tasks::counts() const
{
    QStringList apps;
    qsizetype ungrouped = 0;
    for (const QJsonObject &r : m_rows) {
        const QString id = r.value("appId"_L1).toString();
        if (!apps.contains(id))
            apps.append(id);
        ungrouped += std::max<qsizetype>(1, r.value("windows"_L1).toArray().size());
    }
    return {{u"grouped"_s, apps.size()}, {u"ungrouped"_s, ungrouped}};
}

void Tasks::activate(int row) { activateWindow(row, 0); }
void Tasks::activateWindow(int row, int child) { Core::self()->act(windowId(row, child), Core::Activate); }
void Tasks::closeWindow(int row, int child) { Core::self()->act(windowId(row, child), Core::Close); }

// a click on the app in use puts it away; on a minimized one, back up
void Tasks::minimize(int i)
{
    if (row(i).value("minimized"_L1).toBool()) {
        activate(i);
        return;
    }
    const QJsonArray all = windows(i);
    for (const QJsonValue &w : all)
        Core::self()->act(w["id"_L1].toString(), Core::Minimize);
}

void Tasks::cycle(int i)
{
    const QJsonArray all = windows(i);
    if (all.isEmpty())
        return;
    qsizetype active = -1;
    for (qsizetype w = 0; w < all.size(); ++w) {
        if (all.at(w)["active"_L1].toBool())
            active = w;
    }
    activateWindow(i, int((active + 1) % all.size()));
}

void Tasks::close(int i)
{
    const QJsonArray all = windows(i);
    for (const QJsonValue &w : all)
        Core::self()->act(w["id"_L1].toString(), Core::Close);
}

QString Tasks::desktopId(int i) const { return row(i).value("desktopId"_L1).toString(); }
QVariant Tasks::taskAt(int i) const
{
    if (i < 0 || i >= m_rows.size())
        return {};
    const QJsonArray all = windows(i);
    QVariantList list;
    for (qsizetype w = 0; w < all.size(); ++w) {
        list.append(QVariantMap{{u"id"_s, all.at(w)["id"_L1].toString()},
                                {u"pid"_s, all.at(w)["pid"_L1].toInteger()},
                                {u"child"_s, all.size() > 1 ? int(w) : -1}});
    }
    const QString app = desktopId(i);
    return QVariantMap{{u"app"_s, app.isEmpty() ? row(i).value("appId"_L1).toString() : app}, {u"windows"_s, list}};
}

QVariantMap Tasks::task(int i) const
{
    QVariantList pids;
    const QJsonArray all = windows(i);
    for (const QJsonValue &w : all) {
        const qint64 pid = w["pid"_L1].toInteger();
        if (pid > 0 && !pids.contains(pid))
            pids.append(pid);
    }
    return {{u"appId"_s, row(i).value("appId"_L1).toString()}, {u"appName"_s, row(i).value("appName"_L1).toString()}, {u"pids"_s, pids}};
}

void Tasks::openUrls(int i, const QList<QUrl> &urls)
{
    const KService::Ptr app = KService::serviceByStorageId(desktopId(i));
    if (!app || urls.isEmpty())
        return;
    auto *job = new KIO::ApplicationLauncherJob(app);
    job->setUrls(urls);
    job->start();
}

bool Tasks::isPinned(int i) const { return row(i).value("pinned"_L1).toBool(); }

QVariantList Tasks::windowsOf(int i) const
{
    const QJsonArray all = windows(i);
    QVariantList out;
    for (qsizetype w = 0; w < all.size(); ++w) {
        out.append(QVariantMap{{u"title"_s, all.at(w)["title"_L1].toString()},
                               {u"icon"_s, row(i).value("icon"_L1).toString()},
                               {u"winId"_s, all.at(w)["id"_L1].toString()},
                               {u"active"_s, all.at(w)["active"_L1].toBool()},
                               {u"child"_s, all.size() > 1 ? int(w) : -1}});
    }
    return out;
}

void Tasks::togglePin(int i)
{
    const QString id = desktopId(i);
    if (id.isEmpty())
        return;
    QStringList pins = m_pinned;
    if (!pins.removeOne(id))
        pins.append(id);
    Q_EMIT pinsWanted(pins);
}

void Tasks::move(int from, int to)
{
    if (from < 0 || to < 0 || !Core::self()->isOpen())
        return;
    const QStringList pins = Core::self()->move(question(), from, to).toVariant().toStringList();
    if (pins != m_pinned)
        Q_EMIT pinsWanted(pins);
    // the taskbars of the other screens too
    Q_EMIT Core::self()->changed();
}
