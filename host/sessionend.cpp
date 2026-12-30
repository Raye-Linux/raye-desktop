// SPDX-License-Identifier: GPL-3.0-or-later

#include "sessionend.h"

#include "appinfo.h"
#include "core.h"

#include <KLocalizedString>

#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCall>

using namespace Qt::StringLiterals;

namespace
{
constexpr int LookEveryMs = 200;

void tell(const QString &title, const QString &text)
{
    QProcess::startDetached(u"notify-send"_s, {u"--app-name=Raye"_s, u"--urgency=critical"_s, title, text});
}

void end(SessionEnd::How how, QObject *parent)
{
    if (how == SessionEnd::SignOut) {
        QProcess::startDetached(u"labwc"_s, {u"--exit"_s});
        return;
    }
    // another account at work, or an update, can refuse it
    auto *power = new QProcess(parent);
    const auto refused = [power] {
        tell(i18nd("raye_desktop", "The PC could not be shut down or restarted"), QString::fromLocal8Bit(power->readAllStandardError()).trimmed());
        power->deleteLater();
    };
    QObject::connect(power, &QProcess::finished, power, [power, refused](int code, QProcess::ExitStatus status) {
        if (code != 0 || status != QProcess::NormalExit)
            refused();
        else
            power->deleteLater();
    });
    QObject::connect(power, &QProcess::errorOccurred, power, [refused](QProcess::ProcessError error) {
        if (error == QProcess::FailedToStart)
            refused();
    });
    power->start(u"systemctl"_s, {how == SessionEnd::Restart ? u"reboot"_s : u"poweroff"_s});
}
}

StillOpen::StillOpen(int patience, QObject *parent)
    : QObject(parent)
{
    m_patience.setSingleShot(true);
    m_patience.setInterval(patience);
    connect(&m_patience, &QTimer::timeout, this, &StillOpen::drop);
}

// notify-send waits for the answer: this shell shows the notification itself
// and must not wait
void StillOpen::ask(SessionEnd::How how, const QStringList &apps)
{
    drop();
    auto *question = new QProcess(this);
    m_question = question;
    connect(question, &QProcess::readyReadStandardOutput, this, [this, question] { m_said += question->readAllStandardOutput(); });
    connect(question, &QProcess::finished, this, [this, how] {
        const bool yes = m_said.split('\n').contains("anyway");
        drop();
        if (yes)
            Q_EMIT anyway(how);
    });
    question->start(u"notify-send"_s,
                    {u"--print-id"_s, u"--app-name=Raye"_s, u"--urgency=critical"_s, u"--action=anyway="_s + i18nd("raye_desktop", "End anyway"),
                     i18nd("raye_desktop", "Some apps are still open"), apps.join(u", "_s)});
    m_patience.start();
}

void StillOpen::drop()
{
    m_patience.stop();
    const uint number = m_said.split('\n').first().toUInt();
    m_said.clear();
    if (!m_question)
        return;
    QProcess *question = m_question;
    m_question.clear();
    question->disconnect(this);
    if (question->state() != QProcess::NotRunning) {
        if (number > 0) {
            QDBusMessage close = QDBusMessage::createMethodCall(u"org.freedesktop.Notifications"_s, u"/org/freedesktop/Notifications"_s,
                                                                u"org.freedesktop.Notifications"_s, u"CloseNotification"_s);
            close << number;
            QDBusConnection::sessionBus().asyncCall(close);
        }
        connect(question, &QProcess::finished, question, &QObject::deleteLater);
        question->kill();
    } else {
        question->deleteLater();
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
    Q_EMIT began();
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
    auto *still = new StillOpen(60000, session);
    connect(session, &SessionEnd::began, still, &StillOpen::drop);
    connect(session, &SessionEnd::held, still, &StillOpen::ask);
    connect(session, &SessionEnd::finished, session, [session](How how) { end(how, session); });
    connect(still, &StillOpen::anyway, session, [session](How how) { end(how, session); });
    auto *prompt = new LogoutPrompt(session);
    connect(prompt, &LogoutPrompt::choose, prompt, [] { QProcess::startDetached(u"raye-desktop-shell"_s, {u"--toggle"_s, u"start"_s}); });
    QDBusConnection bus = QDBusConnection::sessionBus();
    bus.registerObject(QString::fromLatin1(path), session, QDBusConnection::ExportAllSlots);
    bus.registerObject(QString::fromLatin1(LogoutPrompt::path), prompt, QDBusConnection::ExportAllSlots);
}
