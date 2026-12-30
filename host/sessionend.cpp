// SPDX-License-Identifier: GPL-3.0-or-later

#include "sessionend.h"

#include "appinfo.h"
#include "core.h"

#include <KLocalizedString>

#include <QDBusConnection>
#include <QProcess>

using namespace Qt::StringLiterals;

namespace
{
constexpr int LookEveryMs = 200;

void end(SessionEnd::How how)
{
    if (how == SessionEnd::SignOut)
        QProcess::startDetached(u"labwc"_s, {u"--exit"_s});
    else
        QProcess::startDetached(u"systemctl"_s, {how == SessionEnd::Restart ? u"reboot"_s : u"poweroff"_s});
}

// the shell shows its own notifications: it cannot wait for the answer
void ask(SessionEnd::How how, const QStringList &apps, QObject *parent)
{
    auto *question = new QProcess(parent);
    QObject::connect(question, &QProcess::finished, question, [question, how] {
        if (question->readAllStandardOutput().trimmed() == "anyway")
            end(how);
        question->deleteLater();
    });
    QObject::connect(question, &QProcess::errorOccurred, question, &QObject::deleteLater);
    question->start(u"notify-send"_s,
                    {u"--app-name=Raye"_s, u"--urgency=critical"_s, u"--action=anyway="_s + i18nd("raye_desktop", "End anyway"),
                     i18nd("raye_desktop", "Some apps are still open"), apps.join(u", "_s)});
}
}

SessionEnd::SessionEnd(Windows windows, int patience, QObject *parent)
    : QObject(parent)
    , m_windows(std::move(windows))
    , m_patience(patience)
{
    m_look.setInterval(LookEveryMs);
    connect(&m_look, &QTimer::timeout, this, &SessionEnd::look);
}

void SessionEnd::begin(How how)
{
    m_how = how;
    m_waited = 0;
    m_windows.close();
    m_look.start();
}

void SessionEnd::look()
{
    const QStringList open = m_windows.open();
    if (open.isEmpty()) {
        m_look.stop();
        Q_EMIT finished(m_how);
        return;
    }
    m_waited += LookEveryMs;
    if (m_waited < m_patience)
        return;
    m_look.stop();
    Q_EMIT held(m_how, open);
}

void SessionEnd::serve(QObject *parent)
{
    const auto each = [](auto &&use) {
        const QJsonArray windows = Core::self()->windows().array();
        for (const QJsonValue &w : windows)
            use(w[0].toString(), w[1].toString(), w[2].toString());
    };
    auto *apps = new AppInfo(parent);
    auto *session = new SessionEnd({[each, apps] {
                                        QStringList names;
                                        each([&](const QString &, const QString &app, const QString &resource) {
                                            const QString name = apps->forClass(app, resource).value(u"name"_s).toString();
                                            names << (name.isEmpty() ? app : name);
                                        });
                                        names.removeDuplicates();
                                        return names;
                                    },
                                    [each] { each([](const QString &id, const QString &, const QString &) { Core::self()->act(id, Core::Close); }); }},
                                   10000, parent);
    connect(session, &SessionEnd::finished, session, end);
    connect(session, &SessionEnd::held, session, [session](How how, const QStringList &open) { ask(how, open, session); });
    auto *prompt = new LogoutPrompt(session);
    connect(prompt, &LogoutPrompt::choose, prompt, [] { QProcess::startDetached(u"raye-desktop-shell"_s, {u"--toggle"_s, u"start"_s}); });
    QDBusConnection bus = QDBusConnection::sessionBus();
    bus.registerObject(QString::fromLatin1(path), session, QDBusConnection::ExportAllSlots);
    bus.registerObject(QString::fromLatin1(LogoutPrompt::path), prompt, QDBusConnection::ExportAllSlots);
}
