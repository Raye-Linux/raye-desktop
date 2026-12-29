// SPDX-License-Identifier: GPL-3.0-or-later

#include "tray.h"

#include <KWaylandExtras>
#include <kwindowsystem_version.h>
#include <QFuture>
#include <QIcon>
#include <QImage>
#include <QJsonDocument>
#include <QJsonObject>
#include <QQuickItem>
#include <QQuickWindow>
#include <QtEndian>

using namespace Qt::StringLiterals;

namespace
{
QJsonDocument take(char *text)
{
    const QJsonDocument doc = QJsonDocument::fromJson(QByteArray(text));
    raye_core_free(text);
    return doc;
}
}

Tray *Tray::create(QQmlEngine *, QJSEngine *)
{
    static Tray *tray = new Tray;
    QJSEngine::setObjectOwnership(tray, QJSEngine::CppOwnership);
    return tray;
}

Tray::Tray()
{
    m_tray = raye_tray_open(
        [](void *context) {
            auto *self = static_cast<Tray *>(context);
            if (!self->m_pending.exchange(true))
                QMetaObject::invokeMethod(self, &Tray::refresh, Qt::QueuedConnection);
        },
        this);
}

QVariant Tray::picture(const QJsonObject &item)
{
    const QJsonObject p = item["picture"_L1].toObject();
    const int w = p["width"_L1].toInt();
    const int h = p["height"_L1].toInt();
    const QByteArray bytes = QByteArray::fromBase64(p["argb"_L1].toString().toLatin1());
    // the picture only when there is no icon by name, as Plasma does
    if (!item["icon"_L1].toString().isEmpty() || w <= 0 || h <= 0 || bytes.size() != qsizetype(w) * h * 4)
        return item["icon"_L1].toString();
    QImage image(w, h, QImage::Format_ARGB32);
    for (int y = 0; y < h; ++y)
        qFromBigEndian<quint32>(bytes.constData() + qsizetype(y) * w * 4, w, image.scanLine(y));
    return QIcon(QPixmap::fromImage(image));
}

void Tray::refresh()
{
    m_pending = false;
    const QJsonArray items = take(raye_tray_items(m_tray)).array();
    if (items != m_last) {
        m_last = items;
        m_items.clear();
        for (const QJsonValue &i : items) {
            const QJsonObject o = i.toObject();
            QVariantMap item = o.toVariantMap();
            item.remove(u"picture"_s);
            item[u"icon"_s] = picture(o);
            m_items.append(item);
        }
        Q_EMIT itemsChanged();
    }
    const QJsonObject menu = take(raye_tray_menu(m_tray)).object();
    if (menu["serial"_L1].toInteger() != m_menu) {
        m_menu = menu["serial"_L1].toInteger();
        Q_EMIT menuReady(menu["key"_L1].toString(), menu["parent"_L1].toInt(), menu["rows"_L1].toArray().toVariantList());
    }
}

void Tray::ask(What what, const QString &key, int a, int b, const QString &token) const
{
    raye_tray_ask(m_tray, what, key.toUtf8().constData(), a, b, token.toUtf8().constData());
}

void Tray::activate(const QString &key, QQuickItem *from)
{
    const QPoint at = from ? from->mapToGlobal(from->boundingRect().center()).toPoint() : QPoint();
    if (!from || !from->window()) {
        ask(Activate, key, at.x(), at.y());
        return;
    }
#if KWINDOWSYSTEM_VERSION >= QT_VERSION_CHECK(6, 16, 0)
    KWaylandExtras::xdgActivationToken(from->window(), QString()).then(this, [this, key, at](const QString &token) {
        ask(Activate, key, at.x(), at.y(), token);
    });
#else
    ask(Activate, key, at.x(), at.y());
#endif
}

void Tray::secondary(const QString &key, QQuickItem *from)
{
    const QPoint at = from ? from->mapToGlobal(from->boundingRect().center()).toPoint() : QPoint();
    ask(Secondary, key, at.x(), at.y());
}

void Tray::contextMenu(const QString &key, QQuickItem *from)
{
    const QPoint at = from ? from->mapToGlobal(from->boundingRect().center()).toPoint() : QPoint();
    ask(ContextMenu, key, at.x(), at.y());
}

void Tray::scroll(const QString &key, int delta) { ask(Scroll, key, delta); }
void Tray::askMenu(const QString &key, int parent) { ask(Menu, key, parent); }
void Tray::click(const QString &key, int row) { ask(Click, key, row); }
