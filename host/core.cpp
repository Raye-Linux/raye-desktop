// SPDX-License-Identifier: GPL-3.0-or-later

#include "core.h"

#include <QGuiApplication>
#include <QJSEngine>
#include <QScreen>

Core *Core::self()
{
    // lives as long as the program: the core's thread calls back into it
    static Core *core = new Core;
    return core;
}

Core *Core::create(QQmlEngine *, QJSEngine *)
{
    QJSEngine::setObjectOwnership(self(), QJSEngine::CppOwnership);
    return self();
}

Core::Core()
{
    m_core = raye_core_open(
        [](void *context) {
            auto *self = static_cast<Core *>(context);
            if (self->m_pending.exchange(true))
                return;
            QMetaObject::invokeMethod(
                self,
                [self] {
                    self->m_pending = false;
                    if (!raye_core_alive(self->m_core)) {
                        Q_EMIT self->ended();
                        return;
                    }
                    Q_EMIT self->changed();
                },
                Qt::QueuedConnection);
        },
        this);
    const auto follow = [this](QScreen *screen) {
        connect(screen, &QScreen::geometryChanged, this, &Core::tellScreens);
        tellScreens();
    };
    connect(qGuiApp, &QGuiApplication::screenAdded, this, follow);
    // still listed while it goes: read again once it is gone
    connect(qGuiApp, &QGuiApplication::screenRemoved, this, &Core::tellScreens, Qt::QueuedConnection);
    for (QScreen *screen : QGuiApplication::screens())
        follow(screen);
}

void Core::tellScreens()
{
    QJsonArray all;
    for (const QScreen *screen : QGuiApplication::screens())
        all.append(rect(screen->geometry()));
    raye_core_screens(m_core, QJsonDocument(all).toJson(QJsonDocument::Compact).constData());
    Q_EMIT changed();
}

QJsonDocument Core::take(char *text)
{
    const QJsonDocument doc = QJsonDocument::fromJson(QByteArray(text));
    raye_core_free(text);
    return doc;
}
