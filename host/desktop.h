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
#include <QPointer>
#include <QQuickItem>
#include <QQuickWindow>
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
    // the cell a drag of icons started from, for the screen they end on
    Q_PROPERTY(QPoint grabbed MEMBER m_grabbed)

public:
    explicit Desktop(QObject *parent = nullptr);

    QVariantMap options() const { return m_options; }
    Q_INVOKABLE void setOption(const QString &name, const QVariant &value);

    // `screen` is the name of the one asked about, the icons of the others
    // are not in its layout.
    // The cell of every row of the model: a list of Qt.point(column, row),
    // undefined for an icon on another screen
    Q_INVOKABLE QVariantList layout(QAbstractItemModel *model, int columns, int rows, const QString &screen);
    // files of the desktop put elsewhere on it, from this screen or another
    Q_INVOKABLE void move(QAbstractItemModel *model, const QList<QUrl> &files, QPoint by, int columns, int rows, const QString &screen);
    // files about to be dropped at a cell; those of a name that is there
    // already stay where they are
    Q_INVOKABLE void expect(const QAbstractItemModel *model, const QList<QUrl> &files, QPoint cell, const QString &screen);
    // files made or pasted next go to this screen
    Q_INVOKABLE void coming(const QString &screen);
    Q_INVOKABLE void renaming(const QAbstractItemModel *model, const QString &from, const QString &to);
    Q_INVOKABLE void sort();
    Q_INVOKABLE int next(const QVariantList &cells, int from, int x, int y) const;
    // the row of a file, -1 when it is gone
    Q_INVOKABLE static int rowOf(const QAbstractItemModel *model, const QString &name);
    Q_INVOKABLE static int rowOfFile(const QAbstractItemModel *model, const QUrl &file) { return rowOf(model, file.fileName()); }
    Q_INVOKABLE static QString fileName(const QAbstractItemModel *model, int row);

    // a folder or a program
    Q_INVOKABLE static bool takesDrops(const QAbstractItemModel *model, int row);

    // The menu shown next (move, copy or link what was dropped) belongs to
    // the window of this item. Qt would take the window with the keys, on
    // whichever screen, and show no menu when that is another program's.
    Q_INVOKABLE void menuFrom(QQuickItem *item);

    // the "New" menu of a FolderModel: { id, text, icon }
    Q_INVOKABLE static QVariantList newItems(QObject *menu);
    Q_INVOKABLE static void createNew(QObject *menu, const QString &id);
    // the user's terminal, in the Desktop folder
    Q_INVOKABLE static void openTerminal();

Q_SIGNALS:
    void optionsChanged();
    // the icons have to be laid out again
    void changed();
    // the icons of this screen are in use: the others let theirs go
    void used(const QString &screen);

protected:
    bool eventFilter(QObject *object, QEvent *event) override;

private:
    QJsonValue ask(const QJsonObject &question) const;
    void readOptions();

    RayeIcons *m_icons;
    QVariantMap m_options;
    QPoint m_grabbed;
    QPointer<QQuickWindow> m_menuWindow;
};
