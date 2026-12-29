// The tray icons for QML: the Rust core (core/src/tray.rs) follows them, this
// turns its answers into pictures and passes the clicks on.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include "raye_desktop_core.h"

#include <QJsonArray>
#include <QObject>
#include <QPoint>
#include <QJSEngine>
#include <QQuickItem>
#include <QVariantList>
#include <qqmlregistration.h>

#include <atomic>


class Tray : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    // { key, id, title, tooltip, attention, passive, icon (a name or a picture), hasMenu, menuOnly }
    Q_PROPERTY(QVariantList items READ items NOTIFY itemsChanged)

public:
    // never destroyed: the tray's thread calls it until the program ends
    static Tray *create(QQmlEngine *, QJSEngine *);

    QVariantList items() const { return m_items; }

    // `from` is what was clicked: its window vouches for the program's own
    // window, which the compositor would keep behind otherwise
    Q_INVOKABLE void activate(const QString &key, QQuickItem *from);
    Q_INVOKABLE void secondary(const QString &key, QQuickItem *from);
    // the program opens its own menu there
    Q_INVOKABLE void contextMenu(const QString &key, QQuickItem *from);
    Q_INVOKABLE void scroll(const QString &key, int delta);
    // answered by menuReady; parent 0 is the whole menu
    Q_INVOKABLE void askMenu(const QString &key, int parent = 0);
    Q_INVOKABLE void click(const QString &key, int row);

    static QVariant picture(const QJsonObject &item);

Q_SIGNALS:
    void itemsChanged();
    // rows: { id, text, separator, enabled, toggle, checked, icon, submenu }
    void menuReady(const QString &key, int parent, const QVariantList &rows);

private:
    Tray();
    enum What : uint32_t { Activate, Secondary, Scroll, Menu, Click, ContextMenu };
    void ask(What what, const QString &key, int a = 0, int b = 0, const QString &token = {}) const;
    void refresh();

    RayeTray *m_tray = nullptr;
    std::atomic_bool m_pending = false;
    QJsonArray m_last;
    QVariantList m_items;
    qint64 m_menu = 0;
};
