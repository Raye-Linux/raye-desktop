// org.kde.Shutdown for this session: Start's Sign out, Shut down and Restart,
// and the restart after an update. Plasma's own program waits for KWin to close
// the windows and gives up without it, and its question screen quits when
// somebody else has that name: org.kde.LogoutPrompt is ours too.
//
// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include <QObject>
#include <QPointer>
#include <QProcess>
#include <QStringList>
#include <QTimer>

#include <functional>

class SessionEnd : public QObject
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.kde.Shutdown")

public:
    static constexpr const char *service = "org.kde.Shutdown";
    static constexpr const char *path = "/Shutdown";

    enum How { SignOut, ShutDown, Restart };
    Q_ENUM(How)

    // what is open, by a name for people, and how to ask all of it to close
    struct Windows {
        std::function<QStringList()> open;
        std::function<void()> close;
    };
    // `patience`: how long the apps get, in milliseconds
    explicit SessionEnd(Windows windows, int patience = 10000, QObject *parent = nullptr);

    // the one of the running shell, on the session bus
    static void serve(QObject *parent);

public Q_SLOTS:
    void logout() { begin(SignOut); }
    void logoutAndShutdown() { begin(ShutDown); }
    void logoutAndReboot() { begin(Restart); }
    void saveSession() { } // labwc has no windows to restore

Q_SIGNALS:
    void began();
    // every window is closed
    void finished(SessionEnd::How how);
    // these are still open, perhaps with something to save: nothing ends
    void held(SessionEnd::How how, const QStringList &apps);

private:
    void begin(How how);
    void look();

    Windows m_windows;
    QTimer m_look;
    int m_patience;
    int m_waited = 0;
    How m_how = SignOut;
};

// The notification that names the apps still open, with "End anyway". Only the
// last one counts, and only for a minute: an old button must not end a session
// somebody works in again.
class StillOpen : public QObject
{
    Q_OBJECT

public:
    explicit StillOpen(int patience = 60000, QObject *parent = nullptr);

    void ask(SessionEnd::How how, const QStringList &apps);
    void drop();

Q_SIGNALS:
    void anyway(SessionEnd::How how);

private:
    QPointer<QProcess> m_question;
    QByteArray m_said; // the number of the notification, then the button
    QTimer m_patience;
};

// Start's menu was the question already: these begin at once.
class LogoutPrompt : public QObject
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.kde.LogoutPrompt")

public:
    static constexpr const char *service = "org.kde.LogoutPrompt";
    static constexpr const char *path = "/LogoutPrompt";

    explicit LogoutPrompt(SessionEnd *session)
        : QObject(session)
        , m_session(session)
    {
    }

public Q_SLOTS:
    void promptLogout() { m_session->logout(); }
    void promptShutDown() { m_session->logoutAndShutdown(); }
    void promptReboot() { m_session->logoutAndReboot(); }
    void promptAll() { Q_EMIT choose(); }

Q_SIGNALS:
    // nothing chosen yet: Start has the choices
    void choose();

private:
    SessionEnd *m_session;
};
