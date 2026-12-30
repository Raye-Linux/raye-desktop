// SPDX-License-Identifier: GPL-3.0-or-later

#include <gio/gdesktopappinfo.h>

#include "appinfo.h"
#include "raye_desktop_core.h"

#include <QCoreApplication>
#include <QFileSystemWatcher>
#include <QJsonArray>
#include <QJsonDocument>
#include <QLocale>
#include <QStandardPaths>
#include <QUrl>

using namespace Qt::StringLiterals;

namespace
{
// All taskbars share the same Rust index on the GUI thread.
struct Catalog {
    QFileSystemWatcher watcher;
    RayeApps *apps = nullptr;

    Catalog()
    {
        QObject::connect(&watcher, &QFileSystemWatcher::directoryChanged, &watcher, [this] { reset(); });
        reset();
    }
    ~Catalog() { raye_apps_drop(apps); }

    void reset()
    {
        const QStringList dirs = QStandardPaths::standardLocations(QStandardPaths::ApplicationsLocation);
        for (const QString &dir : dirs) {
            if (!watcher.directories().contains(dir))
                watcher.addPath(dir);
        }
        QStringList locales = QLocale::system().uiLanguages();
        for (QString &locale : locales)
            locale.replace(u'-', u'_');
        const auto config = QJsonDocument(QJsonArray{QJsonArray::fromStringList(dirs), QJsonArray::fromStringList(locales)});
        if (apps)
            raye_apps_drop(apps);
        apps = raye_apps_open(config.toJson(QJsonDocument::Compact).constData());
    }
};

Catalog &catalog()
{
    static Catalog instance;
    return instance;
}

QVariantMap findEntry(const QString &name, bool aliases, QString *path = nullptr)
{
    if (name.isEmpty())
        return {};
    char *text = raye_apps_lookup(catalog().apps, name.toUtf8().constData(), aliases);
    auto result = QJsonDocument::fromJson(QByteArray(text)).toVariant().toMap();
    raye_core_free(text);
    const QString file = result.take(u"path"_s).toString();
    if (path)
        *path = file;
    return result;
}

GDesktopAppInfo *application(const QString &id)
{
    QString path;
    findEntry(id, false, &path);
    return path.isEmpty() ? nullptr : g_desktop_app_info_new_from_filename(path.toUtf8().constData());
}
}

AppInfo::AppInfo(QObject *parent)
    : QObject(parent)
{
    connect(&catalog().watcher, &QFileSystemWatcher::directoryChanged, this, &AppInfo::changed);
}

void AppInfo::runAction(const QString &desktopId, const QString &action)
{
    if (auto *app = application(desktopId)) {
        const auto id = action.toUtf8();
        if (g_strv_contains(g_desktop_app_info_list_actions(app), id.constData()))
            g_desktop_app_info_launch_action(app, id.constData(), nullptr);
        g_object_unref(app);
    }
}

void AppInfo::openUrls(const QString &desktopId, const QList<QUrl> &urls)
{
    if (urls.isEmpty())
        return;
    if (auto *app = application(desktopId)) {
        GList *uris = nullptr;
        for (const auto &url : urls)
            uris = g_list_prepend(uris, g_strdup(url.toEncoded().constData()));
        uris = g_list_reverse(uris);
        g_app_info_launch_uris(G_APP_INFO(app), uris, nullptr, nullptr);
        g_list_free_full(uris, g_free);
        g_object_unref(app);
    }
}

QString AppInfo::lookup(const QString &windowClass)
{
    return findEntry(windowClass, true).value(u"id"_s).toString();
}

QVariantMap AppInfo::find(const QString &desktopId)
{
    return findEntry(desktopId, false);
}

QVariantMap AppInfo::forDesktopId(const QString &desktopId)
{
    return findEntry(desktopId, false);
}

QVariantMap AppInfo::forClass(const QString &windowClass, const QString &initialClass)
{
    const auto entry = findEntry(windowClass, true);
    return entry.isEmpty() ? findEntry(initialClass, true) : entry;
}

QVariantMap AppInfo::forClients(const QVariantList &clients)
{
    QVariantMap out;
    for (const auto &client : clients) {
        const auto window = client.toMap();
        const auto entry = forClass(window.value(u"class"_s).toString(), window.value(u"initialClass"_s).toString());
        if (!entry.isEmpty())
            out.insert(window.value(u"address"_s).toString(), entry);
    }
    return out;
}
