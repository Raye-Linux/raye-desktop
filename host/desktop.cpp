// SPDX-License-Identifier: GPL-3.0-or-later

#include "desktop.h"

#include <KTerminalLauncherJob>

#include <QAction>
#include <QGuiApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QPoint>
#include <QScreen>
#include <QStandardPaths>
#include <QWindow>

using namespace Qt::StringLiterals;

namespace
{
QStringList names(const QAbstractItemModel *model)
{
    QStringList out;
    for (int row = 0; model && row < model->rowCount(); ++row)
        out << Desktop::fileName(model, row);
    return out;
}

// the screen that asks, and all of them, the first one first
QJsonObject screenOf(const QString &name)
{
    // the same order as the taskbars: Qt puts the main screen first
    QJsonArray all;
    for (const QScreen *screen : QGuiApplication::screens())
        all << screen->name();
    return {{u"name"_s, name}, {u"all"_s, all}};
}
}

Desktop::Desktop(QObject *parent)
    : QObject(parent)
{
    const QString config = QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation);
    m_icons = raye_icons_open(qUtf8Printable(config + u"/raye/desktop-icons.json"_s),
                              qUtf8Printable(config + u"/plasma-org.kde.plasma.desktop-appletsrc"_s));
    readOptions();
    // icons of a screen that comes or goes change place
    connect(qGuiApp, &QGuiApplication::screenAdded, this, &Desktop::changed, Qt::QueuedConnection);
    connect(qGuiApp, &QGuiApplication::screenRemoved, this, &Desktop::changed, Qt::QueuedConnection);
    connect(qGuiApp, &QGuiApplication::primaryScreenChanged, this, &Desktop::changed, Qt::QueuedConnection);
}

QJsonValue Desktop::ask(const QJsonObject &question) const
{
    char *text = raye_icons_ask(m_icons, QJsonDocument(question).toJson(QJsonDocument::Compact).constData());
    // the answer may be a list, an object or null: read inside a list
    const QJsonDocument answer = QJsonDocument::fromJson('[' + QByteArray(text) + ']');
    raye_core_free(text);
    return answer.array().at(0);
}

void Desktop::readOptions()
{
    m_options = ask({{u"do"_s, u"options"_s}}).toObject().toVariantMap();
}

void Desktop::setOption(const QString &name, const QVariant &value)
{
    if (!m_options.contains(name) || m_options.value(name) == value)
        return;
    QVariantMap options = m_options;
    options.insert(name, value);
    ask({{u"do"_s, u"set"_s}, {u"options"_s, QJsonObject::fromVariantMap(options)}});
    readOptions();
    Q_EMIT optionsChanged();
    Q_EMIT changed();
}

QVariantList Desktop::layout(QAbstractItemModel *model, int columns, int rows, const QString &screen)
{
    const QJsonArray cells = ask({{u"do"_s, u"layout"_s},
                                  {u"names"_s, QJsonArray::fromStringList(names(model))},
                                  {u"cols"_s, columns},
                                  {u"rows"_s, rows},
                                  {u"screen"_s, screenOf(screen)}})
                                 .toArray();
    QVariantList out;
    out.reserve(cells.size());
    for (const QJsonValue &cell : cells)
        out << (cell.isArray() ? QVariant(QPoint(cell[0].toInt(), cell[1].toInt())) : QVariant());
    return out;
}

void Desktop::move(QAbstractItemModel *model, const QList<QUrl> &files, QPoint by, int columns, int rows, const QString &screen)
{
    QJsonArray moved;
    for (const QUrl &file : files)
        moved << file.fileName();
    ask({{u"do"_s, u"move"_s},
         {u"names"_s, moved},
         {u"all"_s, QJsonArray::fromStringList(names(model))},
         {u"by"_s, QJsonArray{by.x(), by.y()}},
         {u"cols"_s, columns},
         {u"rows"_s, rows},
         {u"screen"_s, screenOf(screen)}});
    Q_EMIT changed();
}

void Desktop::expect(const QAbstractItemModel *model, const QList<QUrl> &files, QPoint cell, const QString &screen)
{
    const QStringList here = names(model);
    QJsonArray coming;
    for (const QUrl &file : files) {
        if (!file.fileName().isEmpty() && !here.contains(file.fileName()))
            coming << file.fileName();
    }
    ask({{u"do"_s, u"expect"_s}, {u"names"_s, coming}, {u"at"_s, QJsonArray{cell.x(), cell.y()}}, {u"screen"_s, screenOf(screen)}});
}

void Desktop::coming(const QString &screen)
{
    ask({{u"do"_s, u"coming"_s}, {u"screen"_s, screenOf(screen)}});
}

void Desktop::renaming(const QAbstractItemModel *model, const QString &from, const QString &to)
{
    if (rowOf(model, to) >= 0)
        return;
    ask({{u"do"_s, u"rename"_s}, {u"from"_s, from}, {u"to"_s, to}});
}

void Desktop::sort()
{
    ask({{u"do"_s, u"sort"_s}});
    Q_EMIT changed();
}

int Desktop::next(const QVariantList &cells, int from, int x, int y) const
{
    QJsonArray list;
    for (const QVariant &cell : cells)
        list << (cell.isValid() ? QJsonValue(QJsonArray{cell.toPoint().x(), cell.toPoint().y()}) : QJsonValue());
    return int(raye_icons_next(QJsonDocument(list).toJson(QJsonDocument::Compact).constData(), uint32_t(qMax(0, from)), x, y));
}

int Desktop::rowOf(const QAbstractItemModel *model, const QString &name)
{
    return name.isEmpty() ? -1 : int(names(model).indexOf(name));
}

QString Desktop::fileName(const QAbstractItemModel *model, int row)
{
    if (!model)
        return {};
    static const QByteArray url = QByteArrayLiteral("url");
    return model->data(model->index(row, 0), model->roleNames().key(url)).toUrl().fileName();
}

bool Desktop::takesDrops(const QAbstractItemModel *model, int row)
{
    return model && model->flags(model->index(row, 0)).testFlag(Qt::ItemIsDropEnabled);
}

void Desktop::menuFrom(QQuickItem *item)
{
    m_menuWindow = item ? item->window() : nullptr;
    qApp->installEventFilter(this);
}

bool Desktop::eventFilter(QObject *object, QEvent *event)
{
    if (event->type() == QEvent::Show) {
        if (auto *menu = qobject_cast<QMenu *>(object)) {
            if (menu->windowHandle())
                menu->windowHandle()->setTransientParent(m_menuWindow);
            qApp->removeEventFilter(this);
        }
    }
    return QObject::eventFilter(object, event);
}

QVariantList Desktop::newItems(QObject *menu)
{
    QVariantList out;
    const auto *entries = qobject_cast<QMenu *>(menu);
    if (!entries)
        return out;
    const QList<QAction *> actions = entries->actions();
    for (int i = 0; i < actions.size(); ++i) {
        const QAction *action = actions.at(i);
        // a submenu ("Link to device") does not fit in one row
        if (action->isSeparator() || action->menu() || !action->isVisible() || !action->isEnabled())
            continue;
        out << QVariantMap{{u"id"_s, QString::number(i)}, {u"text"_s, action->text().remove(u'&')}, {u"icon"_s, action->icon().name()}};
    }
    return out;
}

void Desktop::createNew(QObject *menu, const QString &id)
{
    if (const auto *entries = qobject_cast<QMenu *>(menu)) {
        if (QAction *action = entries->actions().value(id.toInt(), nullptr))
            action->trigger();
    }
}

void Desktop::openTerminal()
{
    auto *job = new KTerminalLauncherJob(QString());
    job->setWorkingDirectory(QStandardPaths::writableLocation(QStandardPaths::DesktopLocation));
    job->start();
}
