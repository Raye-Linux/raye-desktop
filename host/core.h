// The one link to the Rust core, shared by every taskbar.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include "raye_desktop_core.h"

#include <QByteArray>
#include <QJsonArray>
#include <QJsonDocument>
#include <QObject>
#include <QRect>
#include <qqmlintegration.h>

#include <atomic>

class QQmlEngine;
class QJSEngine;

class Core : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON

public:
    enum Action : uint32_t { Activate = 0, Minimize = 1, Close = 2 };

    static Core *self();
    static Core *create(QQmlEngine *, QJSEngine *);

    bool isOpen() const { return m_core != nullptr; }
    QJsonDocument windows() const { return take(raye_core_windows(m_core)); }
    // the window that has the keys, empty when none has
    QString front() const { return take(raye_core_front(m_core)).array().at(0).toString(); }
    QJsonDocument rows(const QByteArray &question) const { return take(raye_core_rows(m_core, question.constData())); }
    QJsonDocument move(const QByteArray &question, int from, int to) const
    {
        return take(raye_core_move(m_core, question.constData(), uint32_t(from), uint32_t(to)));
    }
    void act(const QString &window, Action action) const { raye_core_act(m_core, window.toUtf8().constData(), action); }
    void openClipboard(const QByteArray &settings, const QByteArray &history) const
    {
        raye_clipboard_open(m_core, settings.constData(), history.constData());
    }
    // a screen as the core has it
    static QJsonArray rect(const QRect &r) { return {r.x(), r.y(), r.width(), r.height()}; }
    Q_INVOKABLE void toggleDesktop() const { raye_core_toggle_desktop(m_core); }

Q_SIGNALS:
    void changed();
    // The Wayland compositor is gone: this program cannot show windows any more
    void ended();

private:
    Core();
    void tellScreens();
    static QJsonDocument take(char *text);

    // several batches of events before the GUI thread gets to them: one rebuild
    std::atomic_bool m_pending = false;
    RayeCore *m_core = nullptr;
};
