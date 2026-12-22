// The desktop's icons for QML: where each one goes and how they show (the
// Rust core, core/src/icons.rs), and the "New" menu's entries. The files are
// listed, opened and moved by KIO, through the FolderModel the view gives.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include "raye_desktop_core.h"

#include <QAbstractItemModel>
#include <QJsonObject>
#include <QMenu>
#include <QObject>
#include <QUrl>
#include <QVariantList>
#include <QVariantMap>
#include <qqmlregistration.h>

class Desktop : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    // { iconSize, showIcons, autoArrange, sortBy, sortDescending }
    Q_PROPERTY(QVariantMap options READ options NOTIFY optionsChanged)

public:
    explicit Desktop(QObject *parent = nullptr);

    QVariantMap options() const { return m_options; }
    Q_INVOKABLE void setOption(const QString &name, const QVariant &value);

    // the cell of every row of the model: a list of Qt.point(column, row)
    Q_INVOKABLE QVariantList layout(QAbstractItemModel *model, int columns, int rows);
    Q_INVOKABLE void move(QAbstractItemModel *model, const QVariantList &rowsMoved, int byColumns, int byRows, int columns, int rows);
    // files about to be dropped at a cell; those of a name that is there
    // already stay where they are
    Q_INVOKABLE void expect(const QAbstractItemModel *model, const QList<QUrl> &files, int column, int row);
    Q_INVOKABLE void renaming(const QAbstractItemModel *model, const QString &from, const QString &to);
    Q_INVOKABLE void sort();
    Q_INVOKABLE int next(const QVariantList &cells, int from, int x, int y) const;
    // the row of a file, -1 when it is gone
    Q_INVOKABLE static int rowOf(const QAbstractItemModel *model, const QString &name);
    Q_INVOKABLE static QString fileName(const QAbstractItemModel *model, int row);

    // a folder or a program
    Q_INVOKABLE static bool takesDrops(const QAbstractItemModel *model, int row);

    // the "New" menu of a FolderModel: { id, text, icon }
    Q_INVOKABLE static QVariantList newItems(QObject *menu);
    Q_INVOKABLE static void createNew(QObject *menu, const QString &id);
    // the user's terminal, in the Desktop folder
    Q_INVOKABLE static void openTerminal();

Q_SIGNALS:
    void optionsChanged();
    // the icons have to be laid out again
    void changed();

private:
    QJsonValue ask(const QJsonObject &question) const;
    void readOptions();

    RayeIcons *m_icons;
    QVariantMap m_options;
};
