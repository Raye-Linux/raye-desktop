// SPDX-License-Identifier: GPL-3.0-or-later

#include "core.h"

Core *Core::self()
{
    // lives as long as the program: the core's thread calls back into it
    static Core *core = new Core;
    return core;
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
}

QJsonDocument Core::take(char *text)
{
    const QJsonDocument doc = QJsonDocument::fromJson(QByteArray(text));
    raye_core_free(text);
    return doc;
}
