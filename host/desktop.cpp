// SPDX-License-Identifier: GPL-3.0-or-later

#include "desktop.h"

#include <KTerminalLauncherJob>

#include <QAction>
#include <QJsonArray>
#include <QJsonDocument>
#include <QPoint>
#include <QStandardPaths>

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
}

Desktop::Desktop(QObject *parent)
    : QObject(parent)
{
    const QString config = QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation);
    m_icons = raye_icons_open(qUtf8Printable(config + u"/raye/desktop-icons.json"_s),
                              qUtf8Printable(config + u"/plasma-org.kde.plasma.desktop-appletsrc"_s));
    readOptions();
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

QVariantList Desktop::layout(QAbstractItemModel *model, int columns, int rows)
{
    const QJsonArray cells = ask({{u"do"_s, u"layout"_s},
                                  {u"names"_s, QJsonArray::fromStringList(names(model))},
                                  {u"cols"_s, columns},
                                  {u"rows"_s, rows}})
                                 .toArray();
    QVariantList out;
    out.reserve(cells.size());
    for (const QJsonValue &cell : cells)
        out << QPoint(cell[0].toInt(), cell[1].toInt());
    return out;
}

void Desktop::move(QAbstractItemModel *model, const QVariantList &rowsMoved, int byColumns, int byRows, int columns, int rows)
{
    QJsonArray moved;
    for (const QVariant &row : rowsMoved)
        moved << fileName(model, row.toInt());
    ask({{u"do"_s, u"move"_s},
         {u"names"_s, moved},
         {u"all"_s, QJsonArray::fromStringList(names(model))},
         {u"by"_s, QJsonArray{byColumns, byRows}},
         {u"cols"_s, columns},
         {u"rows"_s, rows}});
    Q_EMIT changed();
}

void Desktop::expect(const QAbstractItemModel *model, const QList<QUrl> &files, int column, int row)
{
    const QStringList here = names(model);
    QJsonArray coming;
    for (const QUrl &file : files) {
        if (!file.fileName().isEmpty() && !here.contains(file.fileName()))
            coming << file.fileName();
    }
    ask({{u"do"_s, u"expect"_s}, {u"names"_s, coming}, {u"at"_s, QJsonArray{column, row}}});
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
        list << QJsonArray{cell.toPoint().x(), cell.toPoint().y()};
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
