// SPDX-License-Identifier: GPL-3.0-or-later

#include "views.h"

#include "plasmascript.h"

#include <KConfig>
#include <KConfigGroup>

#include <QDir>
#include <QDirIterator>
#include <QFileInfo>
#include <QHash>
#include <QPluginLoader>
#include <QQuickItem>
#include <QRandomGenerator>
#include <QStandardPaths>
#include <QTimer>

#include <algorithm>
#include <malloc.h>

namespace
{
// Loading the plugin puts its files under qrc:. The library stays loaded.
QUrl builtIn(const QString &applet, const QString &file)
{
    static QHash<QString, bool> loaded;
    if (!loaded.contains(applet)) {
        QPluginLoader plugin(QStringLiteral("plasma/applets/") + applet);
        const bool ok = plugin.load();
        if (!ok)
            qWarning("raye-desktop-shell: no views of %s: %s", qPrintable(applet), qPrintable(plugin.errorString()));
        loaded.insert(applet, ok);
    }
    const QString path = QStringLiteral("/qt/qml/plasma/applet/") + QString(applet).replace(QLatin1Char('.'), QLatin1Char('/'))
        + QLatin1Char('/') + file;
    if (QFile::exists(QLatin1Char(':') + path))
        return QUrl(QStringLiteral("qrc:") + path);
    if (loaded.value(applet))
        qWarning("raye-desktop-shell: %s has no %s", qPrintable(applet), qPrintable(file));
    return {};
}
}

void Views::keepReady(QQuickWindow *window, bool keep) const
{
    window->setPersistentGraphics(keep);
    window->setPersistentSceneGraph(keep);
    if (keep)
        return;
    window->releaseResources();
    // the drawing threads end first; then what they freed goes to the system
    QTimer::singleShot(2000, this, [] { malloc_trim(0); });
}

bool Views::hasFocus(const QWindow *window)
{
    // our menus have no transient parent (compat/plasmacore/Dialog.qml): then
    // it is the window of the item they are declared in
    const auto opener = [](const QWindow *w) -> const QWindow * {
        if (w->transientParent())
            return w->transientParent();
        const QObject *up = w->parent();
        for (up = up ? up : static_cast<const QObject *>(w)->parent(); up; up = up->parent())
            if (const auto *item = qobject_cast<const QQuickItem *>(up))
                return item->window();
        return nullptr;
    };
    for (const QWindow *w = QGuiApplication::focusWindow(); w; w = opener(w))
        if (w == window)
            return true;
    return false;
}

void Views::setLayerCorner(QObject *layer, const QPoint &corner)
{
    layer->setProperty("margins", QVariant::fromValue(QMargins(corner.x(), corner.y(), 0, 0)));
}

void Views::setLayerMargins(QObject *layer, int top, int bottom)
{
    layer->setProperty("margins", QVariant::fromValue(QMargins(0, top, 0, bottom)));
}

Views::Views(QObject *parent)
    : QObject(parent)
{
    // Plasma writes its settings through a new file, so the folder is
    // watched, not the file
    const QString dir = QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation);
    // (our own is in raye/)
    if (!dir.isEmpty()) {
        QDir(dir).mkpath(QStringLiteral("raye"));
        m_watcher.addPaths({dir, dir + QStringLiteral("/raye")});
    }
    QObject::connect(&m_watcher, &QFileSystemWatcher::directoryChanged, this, [this] {
        const QFileInfo info(appletsrc());
        const QDateTime now = info.exists() ? info.lastModified() : QDateTime();
        if (now == m_lastChange)
            return;
        m_lastChange = now;
        ++m_revision;
        Q_EMIT backgroundChanged();
    });
}

QUrl Views::url(const QString &applet, const QString &file) const
{
    const QString relative = applet + QStringLiteral("/contents/ui/") + file;
    const QString forced = qEnvironmentVariable("RAYE_PLASMOIDS_DIR");
    QString path;
    if (!forced.isEmpty()) {
        path = forced + QLatin1Char('/') + relative;
        if (!QFileInfo::exists(path))
            path.clear();
    } else {
        path = QStandardPaths::locate(QStandardPaths::GenericDataLocation, QStringLiteral("plasma/plasmoids/") + relative);
        // a compiled applet (org.raye.clock) keeps its views in its plugin
        if (path.isEmpty())
            return builtIn(applet, file);
    }
    return path.isEmpty() ? QUrl() : QUrl::fromLocalFile(path);
}

QUrl Views::osd(const QString &file) const
{
    const QString forced = qEnvironmentVariable("RAYE_SHELL_OSD_DIR");
    const QString path = forced.isEmpty() ? QStandardPaths::locate(QStandardPaths::GenericDataLocation, QStringLiteral("raye/desktop/views/osd/") + file)
                                          : forced + QLatin1Char('/') + file;
    return !path.isEmpty() && QFileInfo::exists(path) ? QUrl::fromLocalFile(path) : QUrl();
}

QString Views::pickPicture(const QString &dir, const QSize &size)
{
    // the pictures are named WIDTHxHEIGHT.png
    QString best;
    int bestWidth = 0;
    const QStringList files = QDir(dir).entryList({QStringLiteral("*.png"), QStringLiteral("*.jpg"), QStringLiteral("*.jpeg"),
                                                   QStringLiteral("*.webp")},
                                                  QDir::Files);
    for (const QString &f : files) {
        const int w = f.section(QLatin1Char('x'), 0, 0).toInt();
        const bool fits = w >= size.width();
        const bool bestFits = bestWidth >= size.width();
        if (best.isEmpty() || (fits && (!bestFits || w < bestWidth)) || (!fits && !bestFits && w > bestWidth)) {
            best = f;
            bestWidth = w;
        }
    }
    return best.isEmpty() ? QString() : dir + QLatin1Char('/') + best;
}

QUrl Views::wallpaper(const QSize &size, const QString &name) const
{
    const QString dir = QStandardPaths::locate(QStandardPaths::GenericDataLocation,
                                               QStringLiteral("wallpapers/") + name + QStringLiteral("/contents/images"),
                                               QStandardPaths::LocateDirectory);
    if (dir.isEmpty())
        return {};
    const QString best = pickPicture(dir, size);
    return best.isEmpty() ? QUrl() : QUrl::fromLocalFile(best);
}

QVariantMap Views::readBackground(const QString &appletsrc, int screen, const QSize &size)
{
    if (!QFileInfo::exists(appletsrc))
        return {};
    // the same choice as Raye Settings: desktops only (form factor 0),
    // this screen's, else the first screen's, else the first one
    KConfig file(appletsrc, KConfig::SimpleConfig);
    const KConfigGroup containments = file.group(QStringLiteral("Containments"));
    QStringList ids = containments.groupList();
    std::sort(ids.begin(), ids.end(), [](const QString &a, const QString &b) { return a.toInt() < b.toInt(); });
    KConfigGroup pick;
    int pickScreen = -2;
    for (const QString &id : std::as_const(ids)) {
        const KConfigGroup g = containments.group(id);
        if (!g.hasKey("wallpaperplugin") || g.readEntry("formfactor", 0) != 0)
            continue;
        const int last = g.readEntry("lastScreen", -1);
        const auto rank = [screen](int s) { return s == screen ? 2 : (s == 0 ? 1 : 0); };
        if (!pick.isValid() || rank(last) > rank(pickScreen)) {
            pick = g;
            pickScreen = last;
        }
    }
    if (!pick.isValid())
        return {};

    const QString plugin = pick.readEntry("wallpaperplugin", QStringLiteral("org.kde.image"));
    const KConfigGroup general = pick.group(QStringLiteral("Wallpaper")).group(plugin).group(QStringLiteral("General"));
    if (plugin == QLatin1String("org.kde.color")) {
        // "R,G,B" (KConfigGui reads colours, ConfigCore does not)
        const QStringList rgb = general.readEntry("Color", QString()).split(QLatin1Char(','));
        const QColor colour = rgb.size() >= 3 ? QColor(rgb[0].trimmed().toInt(), rgb[1].trimmed().toInt(), rgb[2].trimmed().toInt())
                                              : QColor(general.readEntry("Color", QString()).trimmed());
        return colour.isValid() ? QVariantMap{{QStringLiteral("color"), colour}} : QVariantMap();
    }
    const int fillMode = general.readEntry("FillMode", 2);
    if (plugin == QLatin1String("org.kde.slideshow")) {
        const QStringList folders = general.readEntry("SlidePaths", QStringList());
        if (slide(folders, 0, false).isEmpty())
            return {};
        return {{QStringLiteral("slides"), folders},
                {QStringLiteral("seconds"), qMax(10, general.readEntry("SlideInterval", 900))},
                {QStringLiteral("shuffle"), general.readEntry("SlideshowMode", 0) == 0},
                {QStringLiteral("fillMode"), fillMode}};
    }
    // an animation shows its still picture here
    const bool animated = plugin == QLatin1String("org.raye.animated");
    if (!animated && plugin != QLatin1String("org.kde.image"))
        return {};
    const QString image = general.readEntry(animated ? "Still" : "Image");
    if (image.isEmpty())
        return {};
    const QString path = QUrl::fromUserInput(image, {}, QUrl::AssumeLocalFile).toLocalFile();
    const QFileInfo info(path);
    if (info.isDir()) {
        const QString best = pickPicture(QDir(path).filePath(QStringLiteral("contents/images")), size);
        return best.isEmpty() ? QVariantMap() : QVariantMap{{QStringLiteral("source"), QUrl::fromLocalFile(best)}, {QStringLiteral("fillMode"), fillMode}};
    }
    if (!info.isFile())
        return {};
    return {{QStringLiteral("source"), QUrl::fromLocalFile(info.absoluteFilePath())}, {QStringLiteral("fillMode"), fillMode}};
}

QUrl Views::slide(const QStringList &folders, qint64 step, bool shuffle)
{
    constexpr int most = 5000;
    QStringList files;
    for (const QString &folder : folders) {
        QDirIterator it(QUrl::fromUserInput(folder, {}, QUrl::AssumeLocalFile).toLocalFile(),
                        {QStringLiteral("*.png"), QStringLiteral("*.jpg"), QStringLiteral("*.jpeg"), QStringLiteral("*.webp"),
                         QStringLiteral("*.avif"), QStringLiteral("*.jxl"), QStringLiteral("*.bmp")},
                        QDir::Files | QDir::Readable, QDirIterator::Subdirectories);
        while (it.hasNext() && files.size() < most)
            files << it.next();
    }
    if (files.isEmpty())
        return {};
    files.sort();
    const qint64 at = shuffle ? QRandomGenerator(quint32(step)).bounded(int(files.size())) : step % files.size();
    return QUrl::fromLocalFile(files.at(at));
}

QString Views::appletsrc()
{
    return PlasmaScript::settingsFile(QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation));
}

QVariantMap Views::background(int screen, const QSize &size, int) const
{
    return readBackground(appletsrc(), screen, size);
}
